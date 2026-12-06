"""Tempo modes from how people really read: per-clip tempo tags, mode -> tag, and the speaker-embedding blend.

No time stretch is involved. A voice learns its reader's own slower and faster reading:

- Dataset prep: every clip gets a tag (`slow`, `normal`, `fast`). Clips cut from the tempo blocks of the
  recording script carry the block's tag (the splitter writes them to `tempo.csv`); every other clip is
  tagged from its own speaking rate (characters per second of speech) against the reader's median.
- Training: the speaker embedding of a clip is `centroid + offset[tag]` with `offset[normal] = 0` and two
  learned vectors for `slow` and `fast` (see lora_train.py), so the tag becomes a control.
- Generation: the narration mode picks the tag (unhurried -> slow, thoughtful -> normal, standard -> fast),
  the matching reference clip and, on the app side, the pause set of the mode. `tempo_fine` (-10..10, in
  percent; minus = slower) slides the offset part of the way towards the neighbouring tag.
"""

from __future__ import annotations

from pathlib import Path
from statistics import median
from typing import Any

import numpy as np

MODES = ("unhurried", "thoughtful", "standard")
DEFAULT_MODE = "thoughtful"
TAGS = ("slow", "normal", "fast")
MODE_TAG = {"unhurried": "slow", "thoughtful": "normal", "standard": "fast"}
FINE_RANGE = (-10, 10)
# Auto tags: a clip this much slower / faster than the reader's median rate is slow / fast.
AUTO_SLOW = 0.93
AUTO_FAST = 1.07
# Tempo blocks of the script must differ at least this much (median rate) to count as different tempos.
MIN_STEP = 0.08
# A learned tempo offset needs this many clips of the tag.
MIN_TAG_CLIPS = 12
TEMPO_FILE = "tempo.csv"
_SILENCE_DB = 35.0
_HOP = 0.01


def normalize_mode(value: Any) -> str:
    mode = str(value or DEFAULT_MODE).strip().lower()
    if mode not in MODES:
        raise ValueError(f"tempo must be one of {', '.join(MODES)}, got {value!r}")
    return mode


def clamp_fine(value: Any) -> int:
    try:
        fine = round(float(value or 0))
    except TypeError, ValueError:
        fine = 0
    return max(FINE_RANGE[0], min(FINE_RANGE[1], fine))


def speech_seconds(wav: np.ndarray, sr: int) -> float:
    """Length from the first to the last voiced 10 ms frame (leading and trailing silence and padding cut)."""
    if wav.ndim > 1:
        wav = wav.mean(axis=1)
    hop = max(1, int(sr * _HOP))
    n = len(wav) // hop
    if n == 0:
        return 0.0
    frames = wav[: n * hop].reshape(n, hop).astype(np.float64)
    db = 20 * np.log10(np.sqrt((frames**2).mean(axis=1)) + 1e-9)
    voiced = np.flatnonzero(db > db.max() - _SILENCE_DB)
    if voiced.size == 0:
        return 0.0
    return float((voiced[-1] - voiced[0] + 1) * hop / sr)


def spoken_chars(text: str) -> int:
    """Characters with spaces between words (the Russian studios' unit), punctuation and stress marks left out."""
    words = ["".join(ch for ch in word if ch.isalnum()) for word in str(text).split()]
    words = [w for w in words if w]
    return sum(len(w) for w in words) + max(0, len(words) - 1)


def clip_rate(text: str, seconds: float) -> float | None:
    """Characters per second of speech, None for clips too short to judge."""
    if seconds < 1.0:
        return None
    chars = spoken_chars(text)
    return chars / seconds if chars >= 10 else None


def read_tags(dataset_dir: Path) -> dict[str, str]:
    """`tempo.csv` (`clip.wav|slow`) -> {clip stem: tag}; {} when absent. Unknown tags are ignored."""
    path = Path(dataset_dir) / TEMPO_FILE
    if not path.is_file():
        return {}
    tags: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "|" not in line:
            continue
        name, tag = (part.strip() for part in line.split("|", 1))
        if tag in TAGS:
            tags[Path(name).stem] = tag
    return tags


def write_tags(dataset_dir: Path, tags: dict[str, str]) -> Path:
    path = Path(dataset_dir) / TEMPO_FILE
    lines = ["# clip|tempo tag (slow, normal, fast): written by split_recording.py from the script's tempo blocks"]
    lines += [f"{name}|{tag}" for name, tag in sorted(tags.items())]
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


def auto_tag(rate: float | None, reference: float) -> str:
    if rate is None or reference <= 0:
        return "normal"
    if rate < reference * AUTO_SLOW:
        return "slow"
    if rate > reference * AUTO_FAST:
        return "fast"
    return "normal"


def tag_rows(rows: list[dict[str, Any]], script_tags: dict[str, str]) -> None:
    """Set row["tempo"] (and keep row["rate"]): script tags win, the rest are tagged against the median rate."""
    rates = [row["rate"] for row in rows if row.get("rate")]
    reference = median(rates) if rates else 0.0
    for row in rows:
        stem = Path(row["audio"]).stem
        row["tempo"] = script_tags.get(stem) or auto_tag(row.get("rate"), reference)
        row["tempo_source"] = "script" if stem in script_tags else "auto"


def measure(text: str, seconds: float) -> dict[str, float | None]:
    """{"rate": chars per second, "wps": words per second} of one clip's speech."""
    rate = clip_rate(text, seconds)
    words = len([w for w in str(text).split() if any(ch.isalnum() for ch in w)])
    return {"rate": rate, "wps": words / seconds if rate else None}


def report(rows: list[dict[str, Any]]) -> dict[str, Any]:
    """Counts and median rates per tag, whether tempo offsets can be learned, and what to re-read."""
    out: dict[str, Any] = {"tags": {}, "warnings": [], "enabled": False, "reread": [], "steps_pct": {}}
    for tag in TAGS:
        picked = [row for row in rows if row.get("tempo") == tag]
        rates = [row["rate"] for row in picked if row.get("rate")]
        entry: dict[str, Any] = {
            "clips": len(picked),
            "script_clips": sum(r.get("tempo_source") == "script" for r in picked),
        }
        if rates:
            cps = median(rates)
            entry["chars_per_s"] = round(cps, 2)
            entry["speech_cpm"] = round(cps * 60)
            wps = [row["wps"] for row in picked if row.get("wps")]
            if wps:
                entry["speech_wpm"] = round(median(wps) * 60)
        out["tags"][tag] = entry
    slow, normal, fast = (out["tags"][t] for t in TAGS)
    out["enabled"] = slow["clips"] >= MIN_TAG_CLIPS and fast["clips"] >= MIN_TAG_CLIPS and normal["clips"] >= 1
    if not out["enabled"]:
        out["warnings"].append(
            f"too few slow or fast clips ({slow['clips']} slow, {fast['clips']} fast; {MIN_TAG_CLIPS} each needed): "
            "the voice keeps one tempo and only the pauses change between modes"
        )
    has_script = any(t["script_clips"] for t in out["tags"].values())
    if has_script:
        n_cps, s_cps, f_cps = normal.get("chars_per_s"), slow.get("chars_per_s"), fast.get("chars_per_s")
        if s_cps and n_cps:
            out["steps_pct"]["unhurried"] = round(100 * (1 - s_cps / n_cps))
        if f_cps and n_cps:
            out["steps_pct"]["brisk"] = round(100 * (f_cps / n_cps - 1))
        if s_cps and n_cps and s_cps > n_cps * (1 - MIN_STEP):
            out["reread"].append("unhurried")
            out["warnings"].append(
                f"the unhurried block is only {100 * (1 - s_cps / n_cps):.0f}% slower than the thoughtful one "
                f"(at least {100 * MIN_STEP:.0f}% needed): read the unhurried block again, slower, with longer breaths"
            )
        if f_cps and n_cps and f_cps < n_cps * (1 + MIN_STEP):
            out["reread"].append("brisk")
            out["warnings"].append(
                f"the brisk block is only {100 * (f_cps / n_cps - 1):.0f}% faster than the thoughtful one "
                f"(at least {100 * MIN_STEP:.0f}% needed): read the brisk block again, livelier, like a news anchor"
            )
    return out


def blend(offsets: dict[str, np.ndarray], tag: str, fine: int) -> np.ndarray | None:
    """Offset for `tag` moved `fine` percent (+-10 = half way) towards the neighbouring tag; linear past the ends."""
    if not offsets:
        return None
    zero = np.zeros_like(next(iter(offsets.values())))
    points = [offsets.get("slow", zero), zero, offsets.get("fast", zero)]
    x = TAGS.index(tag) + clamp_fine(fine) / 20.0
    i = min(max(int(np.floor(x)), 0), 1)
    t = x - i
    return points[i] + t * (points[i + 1] - points[i])
