"""`train_dry_run`: validate a training config and report the plan. Never trains."""

from __future__ import annotations

import math
from pathlib import Path
from typing import Any

import soundfile as sf

from . import tempo
from .errors import WorkerError

BASE_MODEL_ID = "qwen3-tts-1.7b-base"
_CLIP_SUFFIXES = (".wav", ".flac")
_INT_KEYS = ("rank", "epochs", "batch_size", "grad_accum")
_RANGES: dict[str, tuple[float, float]] = {
    "rank": (1, 512),
    "alpha": (1, 1024),
    "lr": (1e-6, 0.1),
    "epochs": (1, 200),
    "batch_size": (1, 64),
    "grad_accum": (1, 64),
    "adapter_scale": (0.0, 2.0),
}


def train_dry_run(config: dict[str, Any]) -> dict[str, Any]:
    """Validate the config and compute the plan; `"started"` is always false."""
    if not isinstance(config, dict):
        raise WorkerError(2, "train_dry_run: params must be the training config object")
    values = _validate(config)
    clips, transcripts = _scan_dataset(values["dataset_dir"])
    minutes = _total_minutes(clips)
    per_epoch = math.ceil(len(clips) / (values["batch_size"] * values["grad_accum"]))
    steps = per_epoch * values["epochs"]
    tempo_info = tempo_analysis(
        values["dataset_dir"], dataset_rows(values["dataset_dir"]), script_tags=use_tempo_tags(config)
    )
    return {
        "ok": True,
        "code": 0,
        "message": f"dry-run ok: {len(clips)} clips, {minutes:.1f} min, {steps} steps; training not started",
        "dry_run": True,
        "started": False,
        "voice_name": values["voice_name"],
        "base_model_id": values["base_model_id"],
        "clips": len(clips),
        "transcripts": transcripts,
        "minutes": round(minutes, 2),
        "steps": steps,
        "needed_models": [BASE_MODEL_ID],
        "vram_estimate_gb": _vram_estimate_gb(values),
        "tempo": tempo_info,
    }


def dataset_rows(dataset_dir: Path) -> list[dict[str, Any]]:
    """[{"audio", "text"}] for every clip with a transcript (.txt beside it, else metadata.csv)."""
    metadata = _read_metadata(dataset_dir / "metadata.csv")
    rows = []
    for clip in sorted(p for p in dataset_dir.iterdir() if p.suffix.lower() in _CLIP_SUFFIXES):
        txt = clip.with_suffix(".txt")
        text = txt.read_text("utf-8").strip() if txt.is_file() else metadata.get(clip.name) or metadata.get(clip.stem)
        if text:
            rows.append({"audio": str(clip), "text": text})
    return rows


def use_tempo_tags(params: dict[str, Any]) -> bool:
    """Tempo tags are learned unless the caller says `tempo_tags: false` (the app does while tempo modes are off)."""
    return params.get("tempo_tags", True) is not False


def tempo_analysis(dataset_dir: Path, rows: list[dict[str, Any]], script_tags: bool = True) -> dict[str, Any]:
    """Measure every clip's speaking rate, tag it (tempo.csv from the script's tempo blocks first) and report.

    With `script_tags` false tempo.csv is not read at all (the clips are tagged by their own rate only).
    Sets row["rate"], row["wps"], row["tempo"] and row["tempo_source"] in place.
    """
    for row in rows:
        try:
            wav, sr = sf.read(row["audio"], dtype="float32", always_2d=False)
        except Exception as exc:
            raise WorkerError(2, f"training config: cannot read {Path(row['audio']).name}: {exc}") from exc
        row.update(tempo.measure(row["text"], tempo.speech_seconds(wav, sr)))
    tempo.tag_rows(rows, tempo.read_tags(dataset_dir) if script_tags else {})
    return tempo.report(rows)


def _validate(config: dict[str, Any]) -> dict[str, Any]:
    raw_dir = config.get("dataset_dir")
    if not raw_dir:
        raise WorkerError(2, "training config: dataset_dir is required")
    dataset_dir = Path(str(raw_dir)).expanduser()
    if not dataset_dir.is_dir():
        raise WorkerError(2, f"training config: dataset_dir does not exist: {dataset_dir}")
    voice_name = str(config.get("voice_name") or "").strip()
    if not voice_name:
        raise WorkerError(2, "training config: voice_name is required")
    values: dict[str, Any] = {
        "dataset_dir": dataset_dir,
        "voice_name": voice_name,
        "base_model_id": str(config.get("base_model_id") or BASE_MODEL_ID),
    }
    for key, (low, high) in _RANGES.items():
        if key not in config or config[key] is None:
            raise WorkerError(2, f"training config: {key} is required")
        try:
            value = float(config[key])
        except TypeError, ValueError:
            raise WorkerError(2, f"training config: {key} must be a number, got {config[key]!r}") from None
        if not low <= value <= high:
            raise WorkerError(2, f"training config: {key} must be in [{low}, {high}], got {value}")
        values[key] = int(value) if key in _INT_KEYS else value
    return values


def _scan_dataset(dataset_dir: Path) -> tuple[list[Path], dict[str, int]]:
    clips = sorted(path for path in dataset_dir.iterdir() if path.is_file() and path.suffix.lower() in _CLIP_SUFFIXES)
    if not clips:
        raise WorkerError(2, f"training config: no .wav/.flac clips in {dataset_dir}")
    metadata = _read_metadata(dataset_dir / "metadata.csv")
    via_txt = via_metadata = 0
    missing: list[str] = []
    for clip in clips:
        if clip.with_suffix(".txt").is_file():
            via_txt += 1
        elif clip.name in metadata or clip.stem in metadata:
            via_metadata += 1
        else:
            missing.append(clip.name)
    if missing:
        shown = ", ".join(missing[:5])
        raise WorkerError(
            2, f"training config: {len(missing)} clips have no transcript (.txt or metadata.csv): {shown}"
        )
    return clips, {"txt": via_txt, "metadata_csv": via_metadata}


def _read_metadata(path: Path) -> dict[str, str]:
    """Parse a `file|text` metadata.csv; returns {} when absent."""
    if not path.is_file():
        return {}
    rows: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "|" not in line:
            continue
        name, text = line.split("|", 1)
        rows[name.strip()] = text.strip()
    return rows


def _total_minutes(clips: list[Path]) -> float:
    seconds = 0.0
    for clip in clips:
        try:
            info = sf.info(str(clip))
        except Exception as exc:
            raise WorkerError(2, f"training config: cannot read {clip.name}: {exc}") from exc
        seconds += info.frames / info.samplerate
    return seconds / 60.0


def _vram_estimate_gb(values: dict[str, Any]) -> float:
    """Rough VRAM heuristic (documented in README), not a measurement:

    3.4 GB bf16 base weights (1.7B params) + 1.2 GB speech tokenizer and
    CUDA context + 0.25 GB activations per accumulated batch step
    (24 kHz clips, ~10 s) + 0.012 GB per LoRA rank (adapter, grads, Adam).
    """
    gb = 3.4 + 1.2 + 0.25 * values["batch_size"] * values["grad_accum"] + 0.012 * values["rank"]
    return round(gb, 1)
