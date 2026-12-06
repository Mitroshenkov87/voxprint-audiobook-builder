"""Turn a reading-script recording (one long file or several) into training clips, with a plain check.

Worker op `prepare_recording`:

    params: {"inputs": [audio paths, in reading order], "script_text": the reading script (or "script": its path),
             "out": dataset folder to write, "language": "ru" | "en"}
    result: {"dataset": out, "clips": n, "minutes": m, "report": {...}}

No speech recognition is used. The reading script has one sentence per line, so the recording is a series
of speech runs separated by pauses. The runs are matched to the script lines by dynamic programming:
a line may take one or more runs (commas make short pauses inside a line), a stray run (a cough, a retake
start) may be skipped, and a line that was not read may be skipped, each at a cost. The expected length of
a line comes from its number of spoken characters and the reader's own speed, so the match follows the
reader. The optional blocks (bad day, swearing, terms) are found automatically: every subset is tried and
the cheapest match wins.

The report carries codes and numbers only; the app turns them into sentences in the interface language.
"""

from __future__ import annotations

import itertools
import re
import shutil
import subprocess
import threading
import wave
from collections.abc import Callable
from pathlib import Path
from typing import Any

import numpy as np

from .errors import CancelledError, WorkerError

SR = 24000
HOP = 240  # 10 ms
PAD = 0.15
MAX_CLIP = 20.0
MAX_RUNS_PER_LINE = 8
LINE_WEIGHT = 4.0  # cost of a line = weight * ln(length / expected)^2
RUN_SKIP_BASE = 0.3  # cost of skipping a speech run: base + per second of the run
RUN_SKIP_PER_S = 0.4
LINE_SKIP = 3.0  # cost of a script line that was not found
TEMPO_FACTOR = {"slow": 1.25, "normal": 1.0, "fast": 0.8, None: 1.0}
GAP_BETWEEN_FILES = 1.0
AUDIO_EXT = {".wav", ".flac", ".mp3", ".ogg", ".m4a", ".aac", ".opus", ".wma", ".aiff", ".aif"}

BLOCK_RE = re.compile(r"^===\s*(?:БЛОК|BLOCK)\s+(\d+)", re.I)
TEMPO_WORDS = {"slow": ("НЕСПЕШНО", "UNHURRIED"), "normal": ("ВДУМЧИВО", "THOUGHTFUL"), "fast": ("БОДРО", "BRISK")}
TARGET_RE = re.compile(r"\[\s*≈\s*(\d+(?:[.,]\d+)?)\s*(?:с|s)\s*\]")
HINT_RE = re.compile(r"^\s*\[.*\]\s*$")
STRESS = "\u0301"
MIN_STEP = 0.08

ProgressFn = Callable[[str, float | None, str], None]


# ---- the reading script ----


def block_kind(header: str) -> tuple[str, str | None]:
    """A block header -> (kind, tempo tag): kind is main, optional or statement; tag is slow/normal/fast or None."""
    up = header.upper()
    if "ЗАЯВЛЕНИЕ" in up or "STATEMENT" in up:
        return "statement", None
    tag = None
    if "ТЕМП" in up or "TEMPO" in up:
        tag = next((t for t, words in TEMPO_WORDS.items() if any(w in up for w in words)), None)
    return ("optional" if "НЕОБЯЗАТЕЛЬНО" in up or "OPTIONAL" in up else "main"), tag


def script_entries(text: str) -> list[dict[str, Any]]:
    """Script text -> [{"block", "index", "text", "kind", "tempo"}]; the voice-owner statement is left out."""
    out: list[dict[str, Any]] = []
    cur, n, kind, tag = 0, 0, "main", None
    for raw in text.splitlines():
        line = raw.strip()
        m = BLOCK_RE.match(line)
        if m:
            cur, n = int(m.group(1)), 0
            kind, tag = block_kind(line)
            continue
        if not line or line.startswith("===") or HINT_RE.match(line) or cur == 0 or kind == "statement":
            continue
        clean = re.sub(r"\s*\[[^\]]*\]", "", line).replace(STRESS, "").strip()
        if clean:
            n += 1
            out.append({"block": cur, "index": n, "text": clean, "kind": kind, "tempo": tag})
    return out


def spoken_chars(text: str) -> int:
    words = ["".join(ch for ch in w if ch.isalnum()) for w in text.split()]
    words = [w for w in words if w]
    return sum(len(w) for w in words) + max(0, len(words) - 1)


# ---- audio ----


def load_audio(path: Path) -> tuple[np.ndarray, int]:
    """Mono float32 at 24 kHz and the file's own sample rate. soundfile first, ffmpeg as the fallback."""
    try:
        import soundfile as sf

        y, sr = sf.read(str(path), dtype="float32", always_2d=True)
        y = y.mean(axis=1)
    except Exception:
        ffmpeg = shutil.which("ffmpeg")
        if ffmpeg is None:
            raise WorkerError(2, f"cannot read {path.name}: save it as WAV or FLAC and choose it again") from None
        probe = subprocess.run(
            [ffmpeg, "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"],
            capture_output=True,
        )
        if probe.returncode != 0 or not probe.stdout:
            raise WorkerError(2, f"cannot read {path.name}: save it as WAV or FLAC and choose it again") from None
        return np.frombuffer(probe.stdout, dtype=np.float32).copy(), SR
    if sr != SR:
        from math import gcd

        from scipy.signal import resample_poly

        g = gcd(int(sr), SR)
        y = resample_poly(y, SR // g, int(sr) // g).astype(np.float32)
    return y, int(sr)


def frame_db(y: np.ndarray) -> np.ndarray:
    n = len(y) // HOP
    if n == 0:
        return np.zeros(0)
    frames = y[: n * HOP].reshape(n, HOP)
    return 20 * np.log10(np.sqrt((frames**2).mean(1)) + 1e-9)


def speech_runs(db: np.ndarray, min_gap: float = 0.2) -> list[tuple[int, int]]:
    """Speech runs [(start, end)] in samples; silences shorter than min_gap seconds are bridged."""
    if len(db) == 0:
        return []
    floor, top = np.percentile(db, 5), np.percentile(db, 95)
    thr = max(floor + 8.0, top - 35.0)
    active = db > thr
    edges = np.flatnonzero(np.diff(np.concatenate([[0], active.astype(np.int8), [0]])))
    runs = [[int(a), int(b)] for a, b in zip(edges[::2], edges[1::2])]
    merged: list[list[int]] = []
    for r in runs:
        if merged and (r[0] - merged[-1][1]) * HOP / SR < min_gap:
            merged[-1][1] = r[1]
        else:
            merged.append(r)
    return [(a * HOP, b * HOP) for a, b in merged if (b - a) * HOP / SR >= 0.12]


def quality(y: np.ndarray, db: np.ndarray, source_rates: list[int]) -> dict[str, Any]:
    """Level, noise and clipping numbers plus issue codes (warn / bad)."""
    q: dict[str, Any] = {}
    if len(db) == 0:
        return {"issues": [{"code": "empty", "level": "bad"}]}
    floor, top = float(np.percentile(db, 5)), float(np.percentile(db, 95))
    q["noise_db"] = round(floor, 1)
    q["speech_db"] = round(top, 1)
    q["snr_db"] = round(top - floor, 1)
    q["peak_db"] = round(float(20 * np.log10(np.max(np.abs(y)) + 1e-9)), 1)
    q["clipped_pct"] = round(float(np.mean(np.abs(y) >= 0.999) * 100), 3)
    q["source_rate"] = min(source_rates) if source_rates else SR
    issues = []
    if q["snr_db"] < 20:
        issues.append({"code": "noisy", "level": "bad", "value": q["snr_db"]})
    elif q["snr_db"] < 30:
        issues.append({"code": "noisy", "level": "warn", "value": q["snr_db"]})
    if q["speech_db"] < -40:
        issues.append({"code": "quiet", "level": "bad", "value": q["speech_db"]})
    elif q["speech_db"] < -32:
        issues.append({"code": "quiet", "level": "warn", "value": q["speech_db"]})
    if q["clipped_pct"] > 0.1:
        issues.append({"code": "clipping", "level": "warn", "value": q["clipped_pct"]})
    if q["source_rate"] < 22050:
        issues.append({"code": "low_rate", "level": "warn", "value": q["source_rate"]})
    q["issues"] = issues
    return q


# ---- matching runs to lines ----


def align(runs: list[tuple[int, int]], entries: list[dict[str, Any]], rate: float) -> tuple[float, list[Any]]:
    """Match speech runs to script lines. -> (cost, [(start, end) or None per line]).

    D[j][i]: cheapest match of the first j lines to the first i runs. A line takes k = 1..8 runs; runs can
    be skipped (cost by length), lines can be skipped (fixed cost).
    """
    R, L = len(runs), len(entries)
    starts = np.array([a for a, _ in runs], dtype=np.float64) / SR
    ends = np.array([b for _, b in runs], dtype=np.float64) / SR
    skip = RUN_SKIP_BASE + RUN_SKIP_PER_S * (ends - starts)
    S = np.concatenate([[0.0], np.cumsum(skip)])  # S[i] = cost of skipping runs 0..i-1
    expected = np.array([max(0.4, spoken_chars(e["text"]) / rate * TEMPO_FACTOR.get(e["tempo"], 1.0)) for e in entries])
    D = S.copy()  # j = 0: every run before the first line skipped
    idx = np.arange(R + 1)
    K = np.zeros((L + 1, R + 1), dtype=np.int16)  # runs taken by line j ending at run i; 0 = line skipped
    A = np.zeros((L + 1, R + 1), dtype=np.int32)  # where the stray-run chain after line j starts
    for j in range(1, L + 1):
        cur = D + LINE_SKIP
        kbest = np.zeros(R + 1, dtype=np.int16)
        for k in range(1, min(MAX_RUNS_PER_LINE, R) + 1):
            i = idx[k:]
            dur = ends[i - 1] - starts[i - k]
            cost = D[i - k] + LINE_WEIGHT * np.log(dur / expected[j - 1]) ** 2
            better = cost < cur[i]
            cur[i[better]] = cost[better]
            kbest[i[better]] = k
        # stray runs after the line: D[i] = min over i' <= i of cur[i'] + S[i] - S[i']
        base = cur - S
        cm = np.minimum.accumulate(base)
        A[j] = np.maximum.accumulate(np.where(base <= cm, idx, 0))
        K[j] = kbest
        D = cm + S
    total = D + (S[-1] - S)  # trailing runs skipped
    i = int(np.argmin(total))
    cost = float(total[i])
    spans: list[Any] = [None] * L
    for j in range(L, 0, -1):
        i = int(A[j][i])
        c = int(K[j][i])
        if c > 0:
            spans[j - 1] = (runs[i - c][0], runs[i - 1][1])
            i -= c
    return cost, spans


def _blocks_choice(entries: list[dict[str, Any]]) -> list[list[int]]:
    """Every subset of the optional blocks (in script order), the main blocks always in."""
    optional = sorted({e["block"] for e in entries if e["kind"] == "optional"})
    out = []
    for n in range(len(optional) + 1):
        out.extend(list(c) for c in itertools.combinations(optional, n))
    return out


def tempo_report(entries: list[dict[str, Any]], spans: list[Any]) -> dict[str, Any]:
    rates: dict[str, list[float]] = {}
    for e, span in zip(entries, spans):
        if e["tempo"] and span:
            d = (span[1] - span[0]) / SR
            if d > 0.5:
                rates.setdefault(e["tempo"], []).append(spoken_chars(e["text"]) / d)
    med = {t: float(np.median(v)) for t, v in rates.items()}
    out: dict[str, Any] = {"rates": {t: round(v, 2) for t, v in med.items()}, "reread": [], "steps_pct": {}}
    if "normal" in med:
        if "slow" in med:
            step = 1 - med["slow"] / med["normal"]
            out["steps_pct"]["unhurried"] = round(100 * step)
            if step < MIN_STEP:
                out["reread"].append("unhurried")
        if "fast" in med:
            step = med["fast"] / med["normal"] - 1
            out["steps_pct"]["brisk"] = round(100 * step)
            if step < MIN_STEP:
                out["reread"].append("brisk")
    out["complete"] = len(med) == 3
    return out


def write_wav(path: Path, y: np.ndarray) -> None:
    pcm = (np.clip(y, -1, 1) * 32767).astype("<i2").tobytes()
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm)


def prepare(params: dict[str, Any], cancel: threading.Event, progress: ProgressFn) -> dict[str, Any]:
    inputs = [Path(str(p)) for p in (params.get("inputs") or [])]
    if not inputs:
        raise WorkerError(1, "prepare_recording: params.inputs is required")
    script_text = str(params.get("script_text") or "")
    if not script_text:
        script = Path(str(params.get("script") or ""))
        if not script.is_file():
            raise WorkerError(1, f"prepare_recording: reading script not found: {script}")
        script_text = script.read_text(encoding="utf-8")
    out = Path(str(params.get("out") or ""))
    if not str(out):
        raise WorkerError(1, "prepare_recording: params.out is required")
    for p in inputs:
        if not p.is_file():
            raise WorkerError(1, f"recording not found: {p}")

    progress("read", 0.0, "reading the recording")
    parts, rates = [], []
    for n, p in enumerate(inputs):
        if cancel.is_set():
            raise CancelledError
        y, sr = load_audio(p)
        parts.append(y)
        rates.append(sr)
        if n + 1 < len(inputs):
            parts.append(np.zeros(int(GAP_BETWEEN_FILES * SR), dtype=np.float32))
        progress("read", (n + 1) / len(inputs) * 0.3, f"read {p.name}")
    y = np.concatenate(parts) if parts else np.zeros(0, dtype=np.float32)
    db = frame_db(y)
    report: dict[str, Any] = {"quality": quality(y, db, rates), "minutes_total": round(len(y) / SR / 60, 1)}
    runs = speech_runs(db)
    speech_s = sum((b - a) for a, b in runs) / SR
    report["speech_minutes"] = round(speech_s / 60, 1)
    issues = report["quality"]["issues"]
    if speech_s < 15 * 60:
        level = "bad" if speech_s < 5 * 60 else "warn"
        issues.append({"code": "short", "level": level, "value": round(speech_s / 60, 1)})
    if speech_s < 60:
        return {"dataset": str(out), "clips": 0, "minutes": 0.0, "report": report, "message": "recording too short"}

    all_entries = script_entries(script_text)
    main = [e for e in all_entries if e["kind"] == "main"]
    progress("match", 0.35, "matching the recording to the script")
    chars = sum(spoken_chars(e["text"]) for e in main)
    best = None
    choices = _blocks_choice(all_entries)
    for n, opt in enumerate(choices):
        if cancel.is_set():
            raise CancelledError
        entries = [e for e in all_entries if e["kind"] == "main" or e["block"] in opt]
        rate = (chars + sum(spoken_chars(e["text"]) for e in entries if e["kind"] == "optional")) / max(1.0, speech_s)
        cost, spans = align(runs, entries, rate)
        # second pass with the reader's speed measured on the matched lines
        got = [
            (spoken_chars(e["text"]) / TEMPO_FACTOR.get(e["tempo"], 1.0), (s[1] - s[0]) / SR)
            for e, s in zip(entries, spans)
            if s
        ]
        if got:
            rate = float(np.median([c / d for c, d in got if d > 0]))
            cost, spans = align(runs, entries, rate)
        if best is None or cost < best[0]:
            best = (cost, spans, entries, opt, rate)
        progress("match", 0.35 + 0.45 * (n + 1) / len(choices), "matching the recording to the script")
    assert best is not None
    cost, spans, entries, opt, rate = best
    found = [s is not None for s in spans]
    missing: dict[int, int] = {}
    for e, ok in zip(entries, found):
        if not ok:
            missing[e["block"]] = missing.get(e["block"], 0) + 1
    report["lines"] = len(entries)
    report["lines_found"] = int(sum(found))
    report["missing_by_block"] = {str(b): n for b, n in sorted(missing.items())}
    report["optional_blocks"] = opt
    report["match_cost_per_line"] = round(cost / max(1, len(entries)), 3)
    report["chars_per_second"] = round(rate, 2)
    if report["lines_found"] < 0.5 * len(entries) or report["match_cost_per_line"] > 1.2:
        issues.append({"code": "not_script", "level": "bad"})
    elif missing:
        issues.append({"code": "missing_lines", "level": "warn", "value": sum(missing.values())})
    report["tempo"] = tempo_report(entries, spans)
    if not report["tempo"]["complete"]:
        issues.append({"code": "tempo_blocks_missing", "level": "warn"})
    for block in report["tempo"]["reread"]:
        issues.append(
            {"code": "tempo_reread", "level": "warn", "block": block, "value": report["tempo"]["steps_pct"].get(block)}
        )

    if any(i["level"] == "bad" for i in issues) and not params.get("force"):
        return {
            "dataset": str(out),
            "clips": 0,
            "minutes": 0.0,
            "report": report,
            "message": "the recording needs another take",
        }

    progress("write", 0.85, "writing clips")
    if out.exists():
        for f in list(out.glob("b??-??.wav")) + list(out.glob("b??-??.txt")):
            f.unlink()
    out.mkdir(parents=True, exist_ok=True)
    tags, total, long_clips = [], 0.0, 0
    for e, span in zip(entries, spans):
        if span is None:
            continue
        s0, e0 = max(0, span[0] - int(PAD * SR)), min(len(y), span[1] + int(PAD * SR))
        name = f"b{e['block']:02d}-{e['index']:02d}"
        write_wav(out / f"{name}.wav", y[s0:e0])
        (out / f"{name}.txt").write_text(e["text"] + "\n", encoding="utf-8")
        d = (e0 - s0) / SR
        total += d
        long_clips += d > MAX_CLIP
        if e["tempo"]:
            tags.append(f"{name}.wav|{e['tempo']}")
    tempo_file = out / "tempo.csv"
    if tags:
        head = "# clip|tempo tag: written by the app from the script's tempo blocks\n"
        tempo_file.write_text(head + "\n".join(tags) + "\n", encoding="utf-8")
    else:
        tempo_file.unlink(missing_ok=True)
    report["clips_over_20s"] = int(long_clips)
    progress("write", 1.0, "done")
    return {
        "dataset": str(out),
        "clips": int(sum(found)),
        "minutes": round(total / 60, 1),
        "report": report,
        "message": f"{int(sum(found))} clips, {total / 60:.1f} min",
    }


def find_audio(folder: Path) -> list[Path]:
    return sorted(p for p in folder.iterdir() if p.suffix.lower() in AUDIO_EXT)
