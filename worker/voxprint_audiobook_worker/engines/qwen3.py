"""`qwen3` engine: Qwen3-TTS 1.7B Base (or the Russian-tuned checkpoint) with LoRA voices merged from MDL blobs.

Ported from the verified CPU reference (worker_reference_cputest.py).

Model files are never copied: the engine symlinks the shared MDL blob store
(`<home>/models/blobs/<sha256>`) into a temporary tree and passes the tree's
model root to `Qwen3TTSModel.from_pretrained`.

Voice switching: merging a LoRA adapter into the talker is one-way
(`merge_and_unload`), so the engine keeps the base model with the *last*
voice merged in. When a request names a different voice, the base model is
reloaded from_pretrained and the new voice is merged into the fresh copy.
Reloading the ~4 GB base is slow, so back-to-back requests with the same
voice reuse the merged model.

Nothing heavy is imported at module import time: torch, qwen_tts, peft and
safetensors load lazily inside the methods, so the server and the mock
engine run on boxes without the `qwen3` extra.
"""

from __future__ import annotations

import io
import json
import logging
import os
import shutil
import threading
import zipfile
from pathlib import Path
from typing import Any

import soundfile as sf

from .. import tempo
from ..errors import CancelledError, WorkerError
from ..mdl_bridge import blobs_dir, build_file_tree, load_descriptor, resolve_home, resolve_mdl_json
from . import ProgressFn

logger = logging.getLogger(__name__)

BASE_MODEL_ID = "qwen3-tts-1.7b-base"
_PRESET_KEYS = ("temperature", "top_p", "top_k", "repetition_penalty", "max_new_tokens")
_LORA_CONFIG_KEYS = ("r", "lora_alpha", "lora_dropout", "target_modules", "bias")
_LANGUAGES = {"ru": "Russian", "en": "English"}


class Qwen3Engine:
    """Qwen3-TTS base model plus one merged LoRA voice at a time."""

    name = "qwen3"

    def __init__(self) -> None:
        self._model: Any = None  # qwen_tts.Qwen3TTSModel
        self._prompt: Any = None
        self._voice_key: str | None = None
        self._device: str | None = None
        self._tree: Path | None = None
        self._model_id: str | None = None
        # Tempo: speaker centroid, learned offsets and per-tag reference clips of the merged voice.
        self._center: Any = None
        self._offsets: dict[str, Any] = {}
        self._refs: dict[str, tuple[Any, int, str]] = {}
        self._prompts: dict[tuple[str, int], Any] = {}

    def synthesize(
        self,
        *,
        text: str,
        voice: dict[str, Any],
        preset: dict[str, Any],
        out: Path,
        language: str,
        params: dict[str, Any],
        cancel: threading.Event,
        progress: ProgressFn,
    ) -> dict[str, Any]:
        device = _resolve_device(str(params.get("device") or "auto"))
        descriptor_path = resolve_mdl_json(params)
        home = resolve_home(params)
        # The narration model: the Russian-tuned checkpoint when the app asks for it
        # (`tts_model_id`), else the voice's own base model. Voice LoRAs are trained
        # on the base and merge into either one (same architecture).
        base_id = str(params.get("tts_model_id") or voice.get("base_model_id") or BASE_MODEL_ID)
        voice_key = str(voice.get("model_id") or voice.get("id") or "")
        if not voice_key:
            raise WorkerError(1, "synthesize: voice needs an id or model_id")
        if self._model is None or self._device != device or self._model_id != base_id:
            self._load_base(descriptor_path, home, base_id, device, progress)
        if self._voice_key != voice_key:
            if self._voice_key is not None:
                logger.info("voice changed %s -> %s: reloading base model", self._voice_key, voice_key)
                self._load_base(descriptor_path, home, base_id, device, progress)
            self._apply_voice(descriptor_path, home, voice_key, progress, str(voice.get("package") or ""))
            self._voice_key = voice_key
        if cancel.is_set():
            raise CancelledError
        mode = tempo.normalize_mode(params.get("tempo"))
        fine = tempo.clamp_fine(params.get("tempo_fine"))
        prompt, tag = self._prompt_for(mode, fine)
        kwargs = {key: preset[key] for key in _PRESET_KEYS if preset.get(key) is not None}
        seed = _apply_seed(params.get("seed"))
        progress("generate", 0.5, "generating speech")
        wavs, sample_rate = self._model.generate_voice_clone(
            text=text,
            language=_LANGUAGES.get(language, "Auto"),
            voice_clone_prompt=prompt,
            **kwargs,
        )
        if cancel.is_set():
            raise CancelledError
        out.parent.mkdir(parents=True, exist_ok=True)
        sf.write(str(out), wavs[0], sample_rate, subtype="PCM_16")
        progress("write", 1.0, "wrote WAV")
        return {
            "out": str(out),
            "engine": self.name,
            "device": device,
            "sample_rate": int(sample_rate),
            "duration_s": round(len(wavs[0]) / sample_rate, 3),
            "seed": seed,
            "tempo": mode,
            "tempo_tag": tag,
            "tempo_learned": bool(self._offsets),
        }

    def _prompt_for(self, mode: str, fine: int) -> tuple[Any, str]:
        """Voice-clone prompt for a mode: the tag's reference clip and centroid + blended tempo offset."""
        tag = tempo.MODE_TAG[mode]
        if not self._offsets:
            return self._prompt, tag  # a single-tempo voice: the modes differ only in the app's pauses
        key = (tag, fine)
        if key not in self._prompts:
            import torch

            wav, sr, text = self._refs.get(tag) or self._refs["normal"]
            prompt = self._model.create_voice_clone_prompt(ref_audio=(wav, sr), ref_text=text)
            offset = tempo.blend(self._offsets, tag, fine)
            for item in prompt:
                embedding = item.ref_spk_embedding
                vec = self._center.float() + torch.from_numpy(offset).float().reshape(self._center.shape)
                item.ref_spk_embedding = vec.to(embedding.dtype).reshape(embedding.shape).to(embedding.device)
            self._prompts[key] = prompt
        return self._prompts[key], tag

    def unload(self) -> None:
        self._model = None
        self._prompt = None
        self._voice_key = None
        self._device = None
        self._model_id = None
        self._center = None
        self._offsets = {}
        self._refs = {}
        self._prompts = {}
        if self._tree is not None:
            shutil.rmtree(self._tree, ignore_errors=True)
            self._tree = None

    def _load_base(
        self,
        descriptor_path: Path,
        home: Path,
        base_id: str,
        device: str,
        progress: ProgressFn,
    ) -> None:
        import torch  # lazy: the qwen3 extra may not be installed
        from qwen_tts import Qwen3TTSModel

        self.unload()  # drops the previous model and symlink tree (also the model id)
        progress("load_model", 0.0, f"linking {base_id} blobs")
        torch.set_num_threads(os.cpu_count() or 1)
        tree, model_root = build_file_tree(load_descriptor(descriptor_path), home, base_id)
        self._tree = tree
        dtype = torch.bfloat16 if device == "cuda" else torch.float32
        progress("load_model", 0.1, f"loading base model on {device}")
        self._model = Qwen3TTSModel.from_pretrained(
            str(model_root),
            device_map="cuda" if device == "cuda" else None,
            dtype=dtype,
            attn_implementation="sdpa",
        )
        self._device = device
        self._model_id = base_id

    def _apply_voice(
        self, descriptor_path: Path, home: Path, voice_key: str, progress: ProgressFn, package: str = ""
    ) -> None:
        from peft import LoraConfig, get_peft_model, set_peft_model_state_dict
        from peft.tuners.lora import LoraLayer
        from safetensors.torch import load as safetensors_load

        progress("apply_voice", 0.3, f"merging voice {voice_key}")
        if package:
            blob = Path(package).expanduser()
            if not blob.is_file():
                raise WorkerError(2, f"voice package not found: {blob}")
        else:
            blob = _voice_blob(load_descriptor(descriptor_path), home, voice_key)
        with zipfile.ZipFile(blob) as archive:
            names = archive.namelist()

            def read_member(suffix: str) -> bytes:
                return archive.read(next(name for name in names if name.endswith(suffix)))

            adapter_config = json.loads(read_member("adapter_config.json"))
            voice_meta = json.loads(read_member("voice.json"))
            training_meta = json.loads(read_member("training_meta.json"))
            lora_config = LoraConfig(
                **{key: adapter_config[key] for key in _LORA_CONFIG_KEYS},
                inference_mode=True,
            )
            peft_model = get_peft_model(self._model.model.talker, lora_config)
            state = safetensors_load(read_member("adapter_model.safetensors"))
            load_result = set_peft_model_state_dict(peft_model, state)
            missing = [key for key in load_result.missing_keys if "lora" in key.lower()]
            if missing:
                raise WorkerError(
                    2, f"voice {voice_key}: {len(missing)} LoRA keys missing from adapter_model.safetensors"
                )
            scale = float(voice_meta.get("adapter_scale", 1.0))
            for module in peft_model.modules():
                if isinstance(module, LoraLayer):
                    module.set_scale("default", scale)
            self._model.model.talker = peft_model.merge_and_unload()
            ref_wav, ref_sr = sf.read(io.BytesIO(read_member("ref_sample.wav")), dtype="float32")
            self._prompt = self._model.create_voice_clone_prompt(
                ref_audio=(ref_wav, ref_sr), ref_text=training_meta["ref_sample_text"]
            )
            centroid = safetensors_load(read_member("speaker_centroid.safetensors"))
            center = next(iter(centroid.values()))
            for item in self._prompt:
                embedding = item.ref_spk_embedding
                item.ref_spk_embedding = center.to(embedding.dtype).reshape(embedding.shape)
            self._center = center
            self._refs = {"normal": (ref_wav, ref_sr, training_meta["ref_sample_text"])}
            self._offsets = {}
            self._prompts = {}
            tempo_meta = training_meta.get("tempo") or {}
            offsets_name = tempo_meta.get("offsets_file")
            if tempo_meta.get("enabled") and offsets_name and any(n.endswith(offsets_name) for n in names):
                loaded = safetensors_load(read_member(offsets_name))
                self._offsets = {tag: vec.float().numpy() for tag, vec in loaded.items() if tag in ("slow", "fast")}
                for tag, ref in (tempo_meta.get("refs") or {}).items():
                    if any(n.endswith(ref["audio"]) for n in names):
                        wav, sr = sf.read(io.BytesIO(read_member(ref["audio"])), dtype="float32")
                        self._refs[tag] = (wav, sr, ref["text"])


def _apply_seed(value: Any) -> int | None:
    """Seed torch's generators so a take repeats for the same seed; None = leave random."""
    if value is None:
        return None
    import torch  # lazy: the qwen3 extra may not be installed

    seed = int(value)
    torch.manual_seed(seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(seed)
    return seed


def _resolve_device(requested: str) -> str:
    if requested not in ("auto", "cpu", "cuda"):
        raise WorkerError(1, f"device must be auto, cpu or cuda, got {requested!r}")
    import torch  # lazy: only reached when the qwen3 engine is selected

    if requested == "auto":
        return "cuda" if torch.cuda.is_available() else "cpu"
    if requested == "cuda" and not torch.cuda.is_available():
        raise WorkerError(2, "device=cuda requested but torch.cuda is not available")
    return requested


def _voice_blob(descriptor: dict[str, Any], home: Path, voice_key: str) -> Path:
    """Blob path of the voice zip, accepting a model id (`voice-seremet`) or short id (`seremet`)."""
    models = {model["id"]: model for model in descriptor.get("models", [])}
    model = models.get(voice_key) or models.get(f"voice-{voice_key}")
    if model is None or not model.get("files"):
        raise WorkerError(2, f"voice model {voice_key!r} not found in the MDL descriptor")
    blob = blobs_dir(home) / model["files"][0]["sha256"]
    if not blob.is_file():
        raise WorkerError(2, f"voice blob missing from the MDL store: {blob}; download {model['id']} first")
    return blob
