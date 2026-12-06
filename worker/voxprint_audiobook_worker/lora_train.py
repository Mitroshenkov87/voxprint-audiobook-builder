"""`train`: real LoRA training of a Qwen3-TTS 1.7B Base voice on CUDA.

Recipe (same as the voxprint-voices-ru voices): peft LoRA on the talker's
q/k/v/o projections (r 32, alpha 128, dropout 0.05), lr 2e-6, batch 1 with
gradient accumulation 8, 2 epochs, teacher forcing; loss = CE(first codec
group, with an end-of-speech step) + 0.3 x the sub-talker loss. The speaker
embedding is the centroid of the cleanest clips.

Tempo tags (tempo.py): every clip is tagged slow / normal / fast (the
recording script's tempo blocks via tempo.csv, else its own speaking rate
against the reader's median). When the dataset has enough slow and fast
clips, two offset vectors are learned with the LoRA and added to the speaker
embedding of slow and fast clips, so the narration mode can ask for the
reader's own slower or faster reading. Saved as tempo_offsets.safetensors
with one reference clip per tag (ref_slow.wav, ref_fast.wav).

Ported from this repo's own earlier Python app (core/lora_trainer.py and
core/teacher_forcing.py at commit fab69d0, Apache-2.0).

Output folder (`output_dir`): adapter_model.safetensors, adapter_config.json,
ref_sample.wav, training_meta.json, speaker_centroid.safetensors, voice.json
and `<voice_id>.zip` with the same files (the package the qwen3 engine loads);
plus tempo_offsets.safetensors, ref_slow.wav and ref_fast.wav for a multi-tempo voice.
"""

from __future__ import annotations

import json
import math
import random
import shutil
import threading
import time
import zipfile
from pathlib import Path
from typing import Any

import numpy as np
import soundfile as sf

from . import tempo
from .engines import ProgressFn
from .errors import CancelledError, WorkerError
from .mdl_bridge import build_file_tree, load_descriptor, resolve_home, resolve_mdl_json
from .training import _validate, dataset_rows, tempo_analysis, use_tempo_tags

TRAIN_SR = 24000
TARGET_MODULES = ["q_proj", "k_proj", "v_proj", "o_proj"]
SUB_TALKER_WEIGHT = 0.3
MAX_CLIP_SECONDS = 20.0
CENTROID_MAX_CLIPS = 64
TEMPO_OFFSETS_FILE = "tempo_offsets.safetensors"
# Learning rate of the two tempo offset vectors (the LoRA itself learns at `lr`, ~2e-6).
TEMPO_LR = 1e-3
PACKAGE_FILES = (
    "adapter_model.safetensors",
    "adapter_config.json",
    "ref_sample.wav",
    "training_meta.json",
    "speaker_centroid.safetensors",
    "voice.json",
)


def train_lora(params: dict[str, Any], cancel: threading.Event, progress: ProgressFn) -> dict[str, Any]:
    values = _validate(params)
    out_raw = params.get("output_dir")
    if not out_raw:
        raise WorkerError(1, "train: params.output_dir is required")
    output_dir = Path(str(out_raw)).expanduser()
    voice_id = _voice_id(values["voice_name"])
    rows = _rows(values["dataset_dir"])
    tags_on = use_tempo_tags(params)
    tempo_info = tempo_analysis(values["dataset_dir"], rows, script_tags=tags_on)
    use_tempo = bool(tempo_info["enabled"]) and tags_on
    tempo_lr = float(params.get("tempo_lr") or TEMPO_LR)
    try:
        import torch
    except ImportError:
        raise WorkerError(
            2, "train: PyTorch is missing from the worker env; set it up with scripts/worker-env.sh"
        ) from None
    if not torch.cuda.is_available() and str(params.get("device") or "cuda") != "cpu":
        raise WorkerError(2, "train: CUDA is not available (training needs an NVIDIA GPU; device=cpu forces CPU)")
    device = "cuda" if torch.cuda.is_available() and str(params.get("device") or "cuda") != "cpu" else "cpu"
    language = qwen_language(params.get("language")) or detect_language(rows)
    started = time.time()

    progress("load_model", 0.0, "loading base model")
    tree, model_root = build_file_tree(
        load_descriptor(resolve_mdl_json(params)), resolve_home(params), values["base_model_id"]
    )
    try:
        from qwen_tts import Qwen3TTSModel

        dtype = torch.bfloat16 if device == "cuda" else torch.float32
        q = Qwen3TTSModel.from_pretrained(
            str(model_root), device_map=device if device == "cuda" else None, dtype=dtype, attn_implementation="sdpa"
        )
        hf = q.model
        hf.to(device)
        if device == "cuda":
            torch.cuda.reset_peak_memory_stats()
        centroid, centroid_clips = _centroid(hf, rows, device, dtype)
        spk = torch.from_numpy(centroid).to(device=device, dtype=dtype).unsqueeze(0)
        samples = _prepare(q, hf, rows, spk, device, cancel, progress)
        # the main reference clip sets the voice's own (normal) tempo: a typical normal-tag clip when tagged
        ref = (_pick_tag_ref(rows, "normal") if use_tempo else None) or _pick_ref(rows)
        result = _train(
            hf, samples, values, language, device, output_dir, cancel, progress, tempo_lr if use_tempo else None
        )
        meta = {
            "model_name": "Qwen/Qwen3-TTS-12Hz-1.7B-Base",
            "epochs": values["epochs"],
            "lr": values["lr"],
            "lora_r": values["rank"],
            "lora_alpha": values["alpha"],
            "gradient_accumulation_steps": values["grad_accum"],
            "batch_size": values["batch_size"],
            "num_samples": len(samples),
            "final_loss": result["epoch_losses"][-1],
            "best_loss": min(result["epoch_losses"]),
            "epoch_losses": result["epoch_losses"],
            "optimizer_steps": result["optimizer_steps"],
            "training_time_seconds": round(time.time() - started, 1),
            "language": language,
            "ref_sample_audio": "ref_sample.wav",
            "ref_sample_text": ref["text"],
            "speaker_embedding": {"source": "centroid", "clips": centroid_clips},
            "peak_vram_gb": round(torch.cuda.max_memory_allocated() / 1e9, 2) if device == "cuda" else None,
            "tempo": _tempo_meta(tempo_info, use_tempo, result.get("tempo_offsets"), centroid, tempo_lr),
        }
        shutil.copy2(ref["audio"], output_dir / "ref_sample.wav")
        files = list(PACKAGE_FILES)
        if use_tempo and result.get("tempo_offsets"):
            from safetensors.numpy import save_file as save_np

            save_np(
                {tag: vec.astype(np.float32) for tag, vec in result["tempo_offsets"].items()},
                str(output_dir / TEMPO_OFFSETS_FILE),
            )
            files.append(TEMPO_OFFSETS_FILE)
            refs = {}
            for tag in ("slow", "fast"):
                tag_ref = _pick_tag_ref(rows, tag)
                if tag_ref is not None:
                    name = f"ref_{tag}.wav"
                    shutil.copy2(tag_ref["audio"], output_dir / name)
                    files.append(name)
                    refs[tag] = {"audio": name, "text": tag_ref["text"]}
            meta["tempo"]["refs"] = refs
        (output_dir / "training_meta.json").write_text(json.dumps(meta, indent=2, ensure_ascii=False), "utf-8")
        from safetensors.numpy import save_file

        save_file({"speaker_embedding": centroid.astype(np.float32)}, str(output_dir / "speaker_centroid.safetensors"))
        voice = _voice_json(voice_id, values, params, meta)
        (output_dir / "voice.json").write_text(json.dumps(voice, indent=2, ensure_ascii=False), "utf-8")
        package = output_dir / f"{voice_id}.zip"
        with zipfile.ZipFile(package, "w", zipfile.ZIP_DEFLATED) as archive:
            for name in files:
                archive.write(output_dir / name, f"{voice_id}/{name}")
        progress("save", 1.0, f"saved voice package {package.name}")
        return {
            "message": f"trained {voice_id}: {len(samples)} clips, {values['epochs']} epochs, "
            f"loss {meta['final_loss']:.3f}",
            "started": True,
            "dry_run": False,
            "voice_id": voice_id,
            "output_dir": str(output_dir),
            "package": str(package),
            "meta": meta,
        }
    finally:
        shutil.rmtree(tree, ignore_errors=True)
        if device == "cuda":
            torch.cuda.empty_cache()


def _voice_id(name: str) -> str:
    slug = "".join(ch if ch.isalnum() else "-" for ch in name.strip().lower()).strip("-")
    if not slug:
        raise WorkerError(1, "train: voice_name must contain letters or digits")
    return slug


def _rows(dataset_dir: Path) -> list[dict[str, Any]]:
    rows = dataset_rows(dataset_dir)
    if not rows:
        raise WorkerError(2, f"train: no clips with transcripts in {dataset_dir}")
    return rows


_QWEN_LANG = {"ru": "russian", "en": "english"}


def qwen_language(value: Any) -> str:
    """`ru` / `en` / `russian` / `english` -> the Qwen3 language id; empty when unknown."""
    v = str(value or "").strip().lower()
    return _QWEN_LANG.get(v, v if v in _QWEN_LANG.values() else "")


def language_code(value: Any) -> str:
    """The voice language as the app stores it: `ru` or `en` (Russian when unknown)."""
    v = qwen_language(value)
    return next((code for code, name in _QWEN_LANG.items() if name == v), "ru")


def detect_language(rows: list[dict[str, Any]]) -> str:
    """`russian` when most letters of the transcripts are Cyrillic, else `english`.

    The training prefill carries a language id, so an English recording must not be trained as Russian.
    """
    letters = cyrillic = 0
    for row in rows:
        for char in str(row["text"]):
            if char.isalpha():
                letters += 1
                cyrillic += "\u0400" <= char <= "\u04ff"
    return "russian" if letters and cyrillic * 2 >= letters else "english"


def _load(path: str):
    import librosa

    wav, sr = sf.read(path, dtype="float32", always_2d=False)
    if wav.ndim > 1:
        wav = wav.mean(axis=1)
    if sr != TRAIN_SR:
        wav = librosa.resample(wav, orig_sr=sr, target_sr=TRAIN_SR)
    return wav.astype(np.float32)


def _embedding(hf: Any, wav: np.ndarray, device: str, dtype: Any) -> np.ndarray:
    import torch
    from qwen_tts.core.models.modeling_qwen3_tts import mel_spectrogram

    with torch.no_grad():
        mel = mel_spectrogram(
            torch.from_numpy(wav).unsqueeze(0),
            n_fft=1024,
            num_mels=128,
            sampling_rate=TRAIN_SR,
            hop_size=256,
            win_size=1024,
            fmin=0,
            fmax=12000,
        ).transpose(1, 2)
        emb = hf.speaker_encoder(mel.to(device).to(dtype))
    return emb[0].float().cpu().numpy()


def _centroid(hf: Any, rows: list[dict[str, Any]], device: str, dtype: Any) -> tuple[np.ndarray, int]:
    """Unit-normalised mean direction of the clean 3-15 s clips, rescaled to the median norm."""
    scored = []
    for row in rows:
        wav = _load(row["audio"])
        secs = len(wav) / TRAIN_SR
        peak = float(np.abs(wav).max()) if len(wav) else 0.0
        rms = float(np.sqrt(np.mean(wav**2))) if len(wav) else 0.0
        if 3.0 <= secs <= 15.0 and peak < 0.999 and rms > 0.01:
            scored.append((rms / (peak + 1e-9), wav))
    scored.sort(key=lambda item: -item[0])
    picked = [wav for _, wav in scored[:CENTROID_MAX_CLIPS]] or [_load(rows[0]["audio"])]
    embs = np.stack([_embedding(hf, wav, device, dtype) for wav in picked]).astype(np.float64)
    norms = np.linalg.norm(embs, axis=1)
    direction = (embs / norms[:, None]).mean(axis=0)
    direction /= np.linalg.norm(direction) or 1.0
    return (direction * float(np.median(norms))).astype(np.float32), len(picked)


def _prepare(q: Any, hf: Any, rows, spk, device, cancel, progress) -> list[dict[str, Any]]:
    import torch

    samples = []
    for i, row in enumerate(rows):
        if cancel.is_set():
            raise CancelledError
        wav = _load(row["audio"])
        if len(wav) / TRAIN_SR > MAX_CLIP_SECONDS:
            continue
        with torch.no_grad():
            codes = hf.speech_tokenizer.encode(wav, sr=TRAIN_SR).audio_codes[0]
        text = f"<|im_start|>assistant\n{row['text']}<|im_end|>\n<|im_start|>assistant\n"
        ids = q.processor(text=text, return_tensors="pt", padding=True)["input_ids"]
        if ids.dim() == 1:
            ids = ids.unsqueeze(0)
        samples.append(
            {
                "codec_ids": codes.to(device),
                "spk_embedding": spk,
                "text_ids": ids.to(device),
                "tempo": row.get("tempo", "normal"),
            }
        )
        if i % 10 == 0:
            progress("prepare", 0.05 * (i + 1) / len(rows), f"encoding clips {i + 1}/{len(rows)}")
    if not samples:
        raise WorkerError(2, "train: every clip is longer than the limit")
    return samples


def _pick_ref(rows: list[dict[str, Any]]) -> dict[str, Any]:
    """Reference clip: the first clip of 6-12 s (else the first clip)."""
    for row in rows:
        secs = sf.info(row["audio"]).duration
        if 6.0 <= secs <= 12.0:
            return row
    return rows[0]


def _pick_tag_ref(rows: list[dict[str, Any]], tag: str) -> dict[str, Any] | None:
    """Reference clip of a tempo tag: the 6-12 s clip of that tag whose rate is nearest the tag's median."""
    picked = [
        r for r in rows if r.get("tempo") == tag and r.get("rate") and 6.0 <= sf.info(r["audio"]).duration <= 12.0
    ]
    if not picked:
        return None
    mid = float(np.median([r["rate"] for r in picked]))
    return min(picked, key=lambda r: abs(r["rate"] - mid))


def _tempo_meta(info, enabled, offsets, centroid, tempo_lr) -> dict[str, Any]:
    meta: dict[str, Any] = {
        "enabled": bool(enabled and offsets),
        "tags": info["tags"],
        "warnings": info["warnings"],
        "centroid_norm": round(float(np.linalg.norm(centroid)), 3),
    }
    if enabled and offsets:
        meta["offsets_file"] = TEMPO_OFFSETS_FILE
        meta["offset_norms"] = {tag: round(float(np.linalg.norm(vec)), 4) for tag, vec in offsets.items()}
        meta["tempo_lr"] = tempo_lr
    return meta


def _spk_for(sample, tempo_delta):
    """The clip's speaker embedding plus the learned offset of its tempo tag (normal = no offset)."""
    spk = sample["spk_embedding"]
    tag = sample.get("tempo", "normal")
    if tempo_delta is None or tag == "normal":
        return spk
    row = tempo_delta[0] if tag == "slow" else tempo_delta[1]
    return (spk.float() + row.view_as(spk)).to(spk.dtype)


def _teacher_forcing(sample, hf, talker, device, language):
    import torch

    config = hf.config
    tc = config.talker_config
    codec = sample["codec_ids"]
    text_ids = sample["text_ids"]
    T = codec.shape[0]
    tid = text_ids.dtype
    special = torch.tensor(
        [[config.tts_bos_token_id, config.tts_eos_token_id, config.tts_pad_token_id]], device=device, dtype=tid
    )
    tts_bos, tts_eos, tts_pad = talker.text_projection(talker.get_text_embeddings()(special)).chunk(3, dim=1)
    role = talker.text_projection(talker.get_text_embeddings()(text_ids[:, :3]))
    lang_id = tc.codec_language_id.get(language) if tc.codec_language_id else None
    prefill = (
        [[tc.codec_think_id, tc.codec_think_bos_id, lang_id, tc.codec_think_eos_id]]
        if lang_id is not None
        else [[tc.codec_nothink_id, tc.codec_think_bos_id, tc.codec_think_eos_id]]
    )
    emb = talker.get_input_embeddings()
    prefix = emb(torch.tensor(prefill, device=device, dtype=tid))
    suffix = emb(torch.tensor([[tc.codec_pad_id, tc.codec_bos_id]], device=device, dtype=tid))
    codec_embed = torch.cat([prefix, sample["spk_embedding"].view(1, 1, -1).to(prefix.dtype), suffix], dim=1)
    n = codec_embed.shape[1]
    tts_prefix = torch.cat([tts_pad.expand(-1, n - 2, -1), tts_bos], dim=1)
    parts = [torch.cat([role, tts_prefix + codec_embed[:, :-1]], dim=1)]
    content = text_ids[:, 3:-5]
    content_embed = talker.text_projection(talker.get_text_embeddings()(content))
    pad_ids = torch.full((1, content.shape[1] + 1), tc.codec_pad_id, device=device, dtype=tid)
    parts.append(torch.cat([content_embed, tts_eos], dim=1) + emb(pad_ids))
    parts.append(tts_pad + emb(torch.tensor([[tc.codec_bos_id]], device=device, dtype=tid)))
    prefill_embeds = torch.cat(parts, dim=1)
    plen = prefill_embeds.shape[1]
    groups = [emb(codec[:, :1])]
    for g in range(1, tc.num_code_groups):
        groups.append(talker.code_predictor.get_input_embeddings()[g - 1](codec[:, g : g + 1]))
    audio = (torch.cat(groups, dim=1).sum(dim=1) + tts_pad.squeeze(0)).unsqueeze(0)
    eos = tts_pad.squeeze(0) + emb(torch.tensor([[tc.codec_eos_token_id]], device=device, dtype=tid)).squeeze(0)
    full = torch.cat([prefill_embeds, audio, eos.unsqueeze(0).to(audio.dtype)], dim=1)
    labels = torch.full((1, plen + T + 1), -100, device=device, dtype=torch.long)
    labels[0, plen : plen + T] = codec[:, 0]
    labels[0, plen + T] = tc.codec_eos_token_id
    return full, labels, codec, plen


def _loss(sample, hf, talker, device, language, tempo_delta=None):
    import torch.nn.functional as F

    if tempo_delta is not None:
        sample = {**sample, "spk_embedding": _spk_for(sample, tempo_delta)}
    full, labels, codec, plen = _teacher_forcing(sample, hf, talker, device, language)
    T = codec.shape[0]
    hidden = talker.model(inputs_embeds=full, use_cache=False).last_hidden_state
    logits = talker.codec_head(hidden)
    talker_loss = F.cross_entropy(
        logits[:, :-1, :].reshape(-1, logits.size(-1)).float(), labels[:, 1:].reshape(-1), ignore_index=-100
    )
    _, sub_loss = talker.forward_sub_talker_finetune(codec, hidden[0, plen - 1 : plen + T - 1, :])
    return talker_loss + SUB_TALKER_WEIGHT * sub_loss


def _train(hf, samples, values, language, device, output_dir: Path, cancel, progress, tempo_lr=None) -> dict[str, Any]:
    import torch
    from peft import LoraConfig, get_peft_model

    for p in hf.parameters():
        p.requires_grad_(False)
    config = LoraConfig(
        r=values["rank"], lora_alpha=values["alpha"], target_modules=TARGET_MODULES, lora_dropout=0.05, bias="none"
    )
    peft_talker = get_peft_model(hf.talker, config)
    hf.talker = peft_talker
    talker = peft_talker.base_model.model
    params = [p for p in peft_talker.parameters() if p.requires_grad]
    for p in params:
        p.data = p.data.float()
    groups = [{"params": params, "lr": values["lr"], "weight_decay": 0.01}]
    tempo_delta = None
    if tempo_lr is not None:
        dim = samples[0]["spk_embedding"].numel()
        tempo_delta = torch.nn.Parameter(torch.zeros(2, dim, device=device, dtype=torch.float32))
        groups.append({"params": [tempo_delta], "lr": tempo_lr, "weight_decay": 0.0})
    opt = torch.optim.AdamW(groups)
    accum = values["grad_accum"] * values["batch_size"]
    n = len(samples)
    total_opt = values["epochs"] * math.ceil(n / accum)
    warm = max(1, round(total_opt * 0.1))

    def factor(step: int) -> float:
        if step < warm:
            return (step + 1) / warm
        frac = min(1.0, (step - warm) / max(1, total_opt - warm - 1))
        return 0.1 + 0.9 * 0.5 * (1 + math.cos(math.pi * frac))

    sched = torch.optim.lr_scheduler.LambdaLR(opt, factor)
    rnd = random.Random(1234)
    peft_talker.train()
    epoch_losses: list[float] = []
    done = 0
    steps = 0
    for epoch in range(1, values["epochs"] + 1):
        order = samples[:]
        rnd.shuffle(order)
        opt.zero_grad(set_to_none=True)
        acc = 0.0
        for k, sample in enumerate(order, start=1):
            if cancel.is_set():
                raise CancelledError
            with torch.autocast(device_type="cuda", dtype=torch.bfloat16, enabled=device == "cuda"):
                loss = _loss(sample, hf, talker, device, language, tempo_delta)
            (loss / accum).backward()
            acc += float(loss.detach())
            done += 1
            if k % accum == 0 or k == n:
                torch.nn.utils.clip_grad_norm_(params, max_norm=1.0)
                opt.step()
                sched.step()
                opt.zero_grad(set_to_none=True)
                steps += 1
            if k % 8 == 0 or k == n:
                vram = f", VRAM {torch.cuda.memory_allocated() / 1e9:.1f} GB" if device == "cuda" else ""
                progress(
                    "train",
                    0.05 + 0.9 * done / (n * values["epochs"]),
                    f"epoch {epoch}/{values['epochs']} clip {k}/{n} loss {acc / k:.3f}{vram}",
                )
        epoch_losses.append(round(acc / n, 4))
    output_dir.mkdir(parents=True, exist_ok=True)
    peft_talker.save_pretrained(str(output_dir), safe_serialization=True)
    (output_dir / "README.md").unlink(missing_ok=True)  # PEFT's empty model-card template
    result: dict[str, Any] = {"epoch_losses": epoch_losses, "optimizer_steps": steps}
    if tempo_delta is not None:
        offsets = tempo_delta.detach().float().cpu().numpy()
        result["tempo_offsets"] = {"slow": offsets[0], "fast": offsets[1]}
    return result


def _voice_json(voice_id: str, values, params, meta) -> dict[str, Any]:
    return {
        "schema": 3,
        "id": voice_id,
        "name": values["voice_name"],
        "language": language_code(params.get("voice_language") or params.get("language") or meta.get("language")),
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "epochs": values["epochs"],
        "base_model": meta["model_name"],
        "license": str(params.get("license") or ""),
        "speaker": str(params.get("speaker") or ""),
        "project_url": str(params.get("source_url") or ""),
        "gender": str(params.get("gender") or ""),
        "adapter_scale": values["adapter_scale"],
        "tempo_modes": list(tempo.MODES) if meta.get("tempo", {}).get("enabled") else [],
        "prepared_by": "Voxprint",
    }
