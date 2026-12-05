#!/usr/bin/env python3
"""Cut a long reading-script recording into per-line training clips (clip + same-name .txt).

    python scripts/split_recording.py --script docs/recording-scripts/Voxprint-RecordingScript-ru.txt \\
        --audio my-recording.wav --blocks 1-15 --out my-voice-dataset

The app's training takes a folder of short clips with one transcript each; it does not split a long
recording itself.  This tool does the cutting without any speech recognition: the script has one sentence
per line, so a recording of blocks N..M must contain exactly as many speech runs as there are lines.  The
longest silences are taken as the line boundaries (the shortest ones are commas inside a sentence).

- Record one file per block range you pass; read every line once, no retakes inside the file (cut a failed
  attempt out in an editor first, or record the block again).
- Hints in [brackets], === headers and the voice-owner statement (block 18) are never part of the text.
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

import numpy as np

SR = 24000
HOP = 240  # 10 ms
PAD = 0.15
MAX_CLIP = 20.0
BLOCK_RE = re.compile(r"^===\s*(?:БЛОК|BLOCK)\s+(\d+)", re.I)
HINT_RE = re.compile(r"^\s*\[.*\]\s*$")
STRESS = "\u0301"


def parse_blocks(spec):
    out = set()
    for part in spec.split(","):
        a, _, b = part.partition("-")
        out.update(range(int(a), int(b or a) + 1))
    return out


def script_lines(path, blocks):
    """-> [(block, index_in_block, text)] for the wanted blocks."""
    out, cur, n = [], 0, 0
    for raw in Path(path).read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        m = BLOCK_RE.match(line)
        if m:
            cur, n = int(m.group(1)), 0
            continue
        if not line or line.startswith("===") or HINT_RE.match(line) or cur == 0:
            continue
        text = re.sub(r"\s*\[[^\]]*\]", "", line).replace(STRESS, "").strip()
        if cur in blocks and cur < 18 and text:
            n += 1
            out.append((cur, n, text))
    return out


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
    ap.add_argument("--blocks", default="1-15", help="blocks recorded in this file, e.g. 1-15 or 5 or 1-4,6 (default 1-15)")
    ap.add_argument("--min-gap", type=float, default=0.35, help="shortest silence (s) that can split lines (default 0.35)")
    ap.add_argument("--force", action="store_true", help="write clips even when the counts do not match (cuts at the largest gaps)")
    a = ap.parse_args(argv)

    lines = script_lines(a.script, parse_blocks(a.blocks))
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
    long_clips, tot = [], 0.0
    for (blk, k, text), (s, e) in zip(lines, segs):
        s0, e0 = max(0, s - int(PAD * SR)), min(len(y), e + int(PAD * SR))
        name = f"b{blk:02d}-{k:02d}"
        write_wav(out / f"{name}.wav", y[s0:e0])
        (out / f"{name}.txt").write_text(text + "\n", encoding="utf-8")
        d = (e0 - s0) / SR
        tot += d
        if d > MAX_CLIP:
            long_clips.append((name, d))
        # sanity: characters per second far from typical speech means a likely misalignment
    cps = [len(t) / (((e - s) / SR) or 1) for (_, _, t), (s, e) in zip(lines, segs)]
    med = float(np.median(cps))
    odd = [f"b{b:02d}-{k:02d}" for (b, k, t), c in zip(lines, cps) if c < med * 0.5 or c > med * 1.8]
    print(f"wrote {len(lines)} clips ({tot / 60:.1f} min) to {out}")
    if long_clips:
        print("over 20 s (training skips them):", ", ".join(f"{n} {d:.1f}s" for n, d in long_clips))
    if odd:
        print("check by ear (text length and clip length disagree, maybe shifted by one line):", ", ".join(odd[:20]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
