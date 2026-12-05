"""Check that each argument is a valid PCM WAV with real (non-silent) audio. Standard library only."""

import array
import math
import sys
import wave


def check(path: str) -> str:
    with wave.open(path, "rb") as w:
        rate, width, channels, frames = w.getframerate(), w.getsampwidth(), w.getnchannels(), w.getnframes()
        data = w.readframes(frames)
    if width != 2:
        raise SystemExit(f"{path}: expected 16-bit PCM, got {8 * width}-bit")
    samples = array.array("h", data)
    duration = frames / rate
    rms = math.sqrt(sum(s * s for s in samples) / max(1, len(samples))) / 32768
    if duration < 0.3 or rms < 0.005:
        raise SystemExit(f"{path}: not real audio (duration {duration:.2f} s, rms {rms:.4f})")
    return f"{path}: ok, {rate} Hz, {channels} ch, {duration:.2f} s, rms {rms:.3f}"


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        print(check(arg))
