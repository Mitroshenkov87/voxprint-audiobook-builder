"""Speaking pace: pitch-preserving time stretch (WSOLA), numpy only.

`pace` 1.0 leaves the audio untouched; 0.85 is 15 % slower, 1.15 faster.
The stretch is applied to one finished chunk, so it never crosses a pause.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
import soundfile as sf

PACE_MIN = 0.75
PACE_MAX = 1.25


def stretch(samples: np.ndarray, sample_rate: int, pace: float) -> np.ndarray:
    """Mono float samples spoken at `pace` times the original speed."""
    if samples.ndim != 1:
        raise ValueError("stretch expects mono audio")
    win = int(0.032 * sample_rate) // 2 * 2
    hop_out = win // 2
    tolerance = int(0.012 * sample_rate)
    hop_in = hop_out * pace
    if len(samples) < win * 2:
        return samples
    padded = np.concatenate([np.zeros(tolerance), samples, np.zeros(win + tolerance)])
    window = np.hanning(win + 1)[:win]
    frames = int((len(samples) / pace - win) / hop_out) + 2
    out = np.zeros(frames * hop_out + win)
    norm = np.zeros_like(out)
    prev = 0  # start (in `padded`) of the previously chosen segment
    for k in range(frames):
        target = int(round(k * hop_in)) + tolerance
        if k == 0:
            pos = target
        else:
            natural = padded[prev + hop_out : prev + hop_out + win]
            lo = max(target - tolerance, 0)
            span = padded[lo : target + tolerance + win]
            if len(span) < win + 1 or len(natural) < win:
                pos = target
            else:
                candidates = np.lib.stride_tricks.sliding_window_view(span, win)
                pos = lo + int(np.argmax(candidates @ natural))
        seg = padded[pos : pos + win]
        if len(seg) < win:
            seg = np.pad(seg, (0, win - len(seg)))
        start = k * hop_out
        out[start : start + win] += seg * window
        norm[start : start + win] += window
        prev = pos
    norm[norm < 1e-6] = 1.0
    result = out / norm
    return result[: int(len(samples) / pace)].astype(samples.dtype, copy=False)


def apply_to_file(path: Path, pace: float) -> bool:
    """Stretch a WAV in place; False when the pace is 1.0 (nothing done)."""
    pace = min(max(float(pace), PACE_MIN), PACE_MAX)
    if abs(pace - 1.0) < 0.01:
        return False
    data, sample_rate = sf.read(str(path), dtype="float32", always_2d=True)
    channels = [stretch(np.ascontiguousarray(data[:, c]), sample_rate, pace) for c in range(data.shape[1])]
    result = np.stack(channels, axis=1)
    sf.write(str(path), np.clip(result, -1.0, 1.0), sample_rate, subtype="PCM_16")
    return True
