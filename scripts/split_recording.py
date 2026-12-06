#!/usr/bin/env python3
"""Cut a long reading-script recording into per-line training clips (clip + same-name .txt).

    python scripts/split_recording.py --script docs/recording-scripts/Voxprint-RecordingScript-ru.txt \\
        --audio my-recording.wav --blocks 1-18 --out my-voice-dataset

The app's training takes a folder of short clips with one transcript each; it does not split a long
recording itself.  This tool does the cutting without any speech recognition: the script has one sentence
per line, so a recording of blocks N..M must contain exactly as many speech runs as there are lines.  The
longest silences are taken as the line boundaries (the shortest ones are commas inside a sentence).

- Record one file per block range you pass; read every line once, no retakes inside the file (cut a failed
  attempt out in an editor first, or record the block again).
- Hints in [brackets] (also the tempo guide "[≈ 9 s]" at the end of a tempo-block line), === headers and the
  voice-owner statement (the STATEMENT / ЗАЯВЛЕНИЕ block) are never part of the text.
- Tempo blocks (TEMPO / ТЕМП: UNHURRIED / НЕСПЕШНО, THOUGHTFUL / ВДУМЧИВО, BRISK / БОДРО): their clips are listed
  in `tempo.csv` (`b16-03.wav|slow`), which the training reads to learn the voice's slower and faster reading.
  After cutting, the tool measures each tempo block and says which one to read again if two came out alike.
- Stress marks (U+0301) are removed from the transcripts.
- Clips are 24 kHz mono 16-bit WAV with ~0.15 s of padding; clips longer than 20 s are reported (the
  training skips them).
- Exit code 0: counts match and the boundary margin is clear.  2: the number of speech runs does not
  match the number of lines (a report is printed and nothing is written unless --force).

Needs numpy and ffmpeg on PATH (both are part of the app).  Standard library otherwise.
"""
import argparse
import re
import shutil
import subprocess
import sys
import wave
from pathlib import Path

try:
    import numpy as np
except ImportError:  # the script parser (block_kind, script_entries) also serves tools that run without numpy
    np = None

SR = 24000
HOP = 240  # 10 ms
PAD = 0.15
MAX_CLIP = 20.0
BLOCK_RE = re.compile(r"^===\s*(?:БЛОК|BLOCK)\s+(\d+)", re.I)
TEMPO_WORDS = {
    "slow": ("НЕСПЕШНО", "UNHURRIED"),
    "normal": ("ВДУМЧИВО", "THOUGHTFUL"),
    "fast": ("БОДРО", "BRISK"),
}
TEMPO_NAMES = {"slow": "unhurried", "normal": "thoughtful", "fast": "brisk"}
MIN_STEP = 0.08  # tempo blocks must differ at least this much (median speaking rate)
TARGET_RE = re.compile(r"\[\s*≈\s*(\d+(?:[.,]\d+)?)\s*(?:с|s)\s*\]")
HINT_RE = re.compile(r"^\s*\[.*\]\s*$")
STRESS = "\u0301"


def parse_blocks(spec):
    out = set()
    for part in spec.split(","):
        a, _, b = part.partition("-")
        out.update(range(int(a), int(b or a) + 1))
    return out


def block_kind(header):
    """A block header -> (kind, tempo tag): kind is main, optional or statement; tag is slow/normal/fast or None."""
    up = header.upper()
    if "ЗАЯВЛЕНИЕ" in up or "STATEMENT" in up:
        return "statement", None
    tag = None
    if "ТЕМП" in up or "TEMPO" in up:
        tag = next((t for t, words in TEMPO_WORDS.items() if any(w in up for w in words)), None)
    return ("optional" if "НЕОБЯЗАТЕЛЬНО" in up or "OPTIONAL" in up else "main"), tag


def script_entries(path, blocks=None):
    """-> [{"block", "index", "text", "kind", "tempo", "target_s"}] for the wanted blocks (None = all).

    The voice-owner statement is never included.
    """
    out, cur, n, kind, tag = [], 0, 0, "main", None
    for raw in Path(path).read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        m = BLOCK_RE.match(line)
        if m:
            cur, n = int(m.group(1)), 0
            kind, tag = block_kind(line)
            continue
        if not line or line.startswith("===") or HINT_RE.match(line) or cur == 0 or kind == "statement":
            continue
        target = TARGET_RE.search(line)
        text = re.sub(r"\s*\[[^\]]*\]", "", line).replace(STRESS, "").strip()
        if (blocks is None or cur in blocks) and text:
            n += 1
            out.append({
                "block": cur, "index": n, "text": text, "kind": kind, "tempo": tag,
                "target_s": float(target.group(1).replace(",", ".")) if target else None,
            })
    return out


def script_lines(path, blocks):
    """-> [(block, index_in_block, text)] for the wanted blocks."""
    return [(e["block"], e["index"], e["text"]) for e in script_entries(path, blocks)]


def spoken_chars(text):
    """Characters with spaces between words, punctuation left out (same unit as the training's tempo check)."""
    words = ["".join(ch for ch in w if ch.isalnum()) for w in text.split()]
    words = [w for w in words if w]
    return sum(len(w) for w in words) + max(0, len(words) - 1)


def tempo_check(entries, durations):
    """Median speaking rate per tempo block and what to read again.  -> (lines to print, problems)."""
    rates = {}
    for e, d in zip(entries, durations):
        if e["tempo"] and d > 0.5:
            rates.setdefault(e["tempo"], []).append(spoken_chars(e["text"]) / d)
    if not rates:
        return [], []
    med = {t: float(np.median(v)) for t, v in rates.items()}
    lines = ["tempo blocks (characters per second of speech): " + ", ".join(
        f"{TEMPO_NAMES[t]} {med[t]:.1f} ({len(rates[t])} lines)" for t in ("slow", "normal", "fast") if t in med)]
    problems = []
    if "normal" in med:
        if "slow" in med and med["slow"] > med["normal"] * (1 - MIN_STEP):
            problems.append(f"the unhurried block is only {100 * (1 - med['slow'] / med['normal']):.0f}% slower than the "
                            f"thoughtful one ({100 * MIN_STEP:.0f}% or more needed): read it again, slower, with longer breaths")
        if "fast" in med and med["fast"] < med["normal"] * (1 + MIN_STEP):
            problems.append(f"the brisk block is only {100 * (med['fast'] / med['normal'] - 1):.0f}% faster than the "
                            f"thoughtful one ({100 * MIN_STEP:.0f}% or more needed): read it again, livelier, like a news presenter")
    if not problems and len(med) == 3:
        lines.append("tempo blocks OK: the three tempos differ enough for the voice to learn them")
    return lines, problems


def decode(path):
    if shutil.which("ffmpeg") is None:
        raise SystemExit("ffmpeg not found on PATH (needed to read the recording; on Windows: winget install Gyan.FFmpeg)")
    cmd = ["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"]
    raw = subprocess.run(cmd, check=True, stdout=subprocess.PIPE).stdout
    return np.frombuffer(raw, dtype=np.float32)


def speech_runs(y, min_gap):
    """Speech runs [(start, end)] in samples; silences shorter than min_gap seconds are bridged."""
    n = len(y) // HOP
    frames = y[: n * HOP].reshape(n, HOP)
    db = 20 * np.log10(np.sqrt((frames**2).mean(1)) + 1e-9)
    floor = np.percentile(db, 5)
    top = np.percentile(db, 95)
    thr = max(floor + 8.0, top - 35.0)
    active = db > thr
    runs, i = [], 0
    while i < n:
        if active[i]:
            j = i
            while j < n and active[j]:
                j += 1
            runs.append([i, j])
            i = j
        else:
            i += 1
    merged = []
    for r in runs:
        if merged and (r[0] - merged[-1][1]) * HOP / SR < min_gap:
            merged[-1][1] = r[1]
        else:
            merged.append(r)
    return [(a * HOP, b * HOP) for a, b in merged if (b - a) * HOP / SR >= 0.25]


def pick_boundaries(runs, count):
    """Choose count runs by merging across the smallest gaps.  -> (segments, margin_seconds or None)."""
    runs = [list(r) for r in runs]
    gaps = [(runs[i + 1][0] - runs[i][1]) / SR for i in range(len(runs) - 1)]
    if len(runs) < count:
        return None, None
    order = sorted(range(len(gaps)), key=lambda i: gaps[i])
    merge = sorted(order[: len(runs) - count])  # smallest gaps get merged
    keep_gaps = [g for i, g in enumerate(gaps) if i not in set(merge)]
    merged_gaps = [gaps[i] for i in merge]
    segs, cur = [], runs[0][:]
    for i in range(len(runs) - 1):
        if i in set(merge):
            cur[1] = runs[i + 1][1]
        else:
            segs.append(tuple(cur))
            cur = runs[i + 1][:]
    segs.append(tuple(cur))
    margin = (min(keep_gaps) - max(merged_gaps)) if keep_gaps and merged_gaps else None
    return segs, margin


def write_wav(path, y):
    pcm = (np.clip(y, -1, 1) * 32767).astype("<i2").tobytes()
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--script", required=True)
    ap.add_argument("--audio", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--blocks", default="1-18", help="blocks recorded in this file, e.g. 1-18 or 5 or 1-4,6 (default 1-18)")
    ap.add_argument("--min-gap", type=float, default=0.35, help="shortest silence (s) that can split lines (default 0.35)")
    ap.add_argument("--force", action="store_true", help="write clips even when the counts do not match (cuts at the largest gaps)")
    a = ap.parse_args(argv)

    entries = script_entries(a.script, parse_blocks(a.blocks))
    lines = [(e["block"], e["index"], e["text"]) for e in entries]
    if not lines:
        print("no script lines for these blocks", file=sys.stderr)
        return 2
    y = decode(a.audio)
    runs = speech_runs(y, a.min_gap)
    print(f"script lines: {len(lines)}   speech runs found: {len(runs)}   audio: {len(y) / SR / 60:.1f} min")
    segs, margin = pick_boundaries(runs, len(lines))
    if segs is None or (len(runs) != len(lines) and len(runs) < len(lines)):
        print(f"MISMATCH: fewer speech runs ({len(runs)}) than lines ({len(lines)}). Lines were read without pauses, or the "
              "file has a different range. Re-record with a clear pause after each line, or lower --min-gap.")
        return 2
    exact = len(runs) == len(lines)
    if not exact:
        print(f"note: {len(runs)} runs merged down to {len(lines)} lines by joining the shortest gaps (commas); "
              f"boundary margin {margin:.2f} s" if margin is not None else "")
        if margin is not None and margin < 0.15 and not a.force:
            print("MISMATCH: pauses inside sentences are as long as pauses between lines, so the cut would be a guess. "
                  "Read with a longer pause after every line, remove retakes, or pass --force to cut anyway.")
            return 2
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    long_clips, tot, tags = [], 0.0, {}
    for entry, (blk, k, text), (s, e) in zip(entries, lines, segs):
        s0, e0 = max(0, s - int(PAD * SR)), min(len(y), e + int(PAD * SR))
        name = f"b{blk:02d}-{k:02d}"
        write_wav(out / f"{name}.wav", y[s0:e0])
        (out / f"{name}.txt").write_text(text + "\n", encoding="utf-8")
        d = (e0 - s0) / SR
        tot += d
        if d > MAX_CLIP:
            long_clips.append((name, d))
        if entry["tempo"]:
            tags[name] = entry["tempo"]
        # sanity: characters per second far from typical speech means a likely misalignment
    cps = [len(t) / (((e - s) / SR) or 1) for (_, _, t), (s, e) in zip(lines, segs)]
    med = float(np.median(cps))
    odd = [f"b{b:02d}-{k:02d}" for (b, k, t), c in zip(lines, cps) if c < med * 0.5 or c > med * 1.8]
    print(f"wrote {len(lines)} clips ({tot / 60:.1f} min) to {out}")
    if long_clips:
        print("over 20 s (training skips them):", ", ".join(f"{n} {d:.1f}s" for n, d in long_clips))
    if odd:
        print("check by ear (text length and clip length disagree, maybe shifted by one line):", ", ".join(odd[:20]))
    if tags:
        tempo_file = out / "tempo.csv"
        rows = ["# clip|tempo tag (slow, normal, fast): written by split_recording.py from the script's tempo blocks"]
        if tempo_file.is_file():  # keep tags from other block ranges cut into the same folder
            rows += [r for r in tempo_file.read_text(encoding="utf-8").splitlines()
                     if r and not r.startswith("#") and r.split("|")[0] not in {f"{n}.wav" for n in tags}]
        rows += [f"{n}.wav|{t}" for n, t in sorted(tags.items())]
        tempo_file.write_text("\n".join(rows) + "\n", encoding="utf-8")
        report, problems = tempo_check(entries, [(e - s) / SR for s, e in segs])
        for line in report:
            print(line)
        for problem in problems:
            print("RE-READ:", problem)
        print(f"tempo tags for {len(tags)} clips written to {tempo_file.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
