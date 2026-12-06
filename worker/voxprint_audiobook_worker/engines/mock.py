"""`mock` engine: deterministic synthetic speech-like audio, no models, no torch.

One "syllable" per vowel (Cyrillic and Latin): a short harmonic tone with an
amplitude envelope. Whitespace becomes a short pause, sentence punctuation a
longer one. The base pitch is derived from the voice id and gender (male
~110-130 Hz, female ~200-230 Hz). Every random-looking choice is seeded from
a hash of the request, so identical input always produces identical WAV
bytes. A tiny per-syllable sleep keeps a long synthesis cancellable and
simulates streaming generation. Output is 24000 Hz mono 16-bit PCM WAV.
"""

from __future__ import annotations

import hashlib
import random
import threading
import time
from pathlib import Path
from typing import Any

import numpy as np
import soundfile as sf

from .. import tempo
from ..errors import CancelledError, WorkerError
from . import ProgressFn

SAMPLE_RATE = 24000
_VOWELS = frozenset("aeiouyаеёиоуыэюя")
_LONG_PAUSE = frozenset(".,!?;")
_MOCK_TEMPO_SPEED = {"unhurried": 0.85, "thoughtful": 1.0, "standard": 1.2}
_SHORT_PAUSE_S = 0.05
_LONG_PAUSE_S = 0.22
_SYLLABLE_SLEEP_S = 0.002
_PEAK = 0.45


def voice_base_pitch(voice: dict[str, Any]) -> float:
    """Deterministic base pitch in Hz, derived from the voice id and gender."""
    voice_id = str(voice.get("id") or voice.get("name") or "voice")
    roll = int.from_bytes(hashlib.sha256(voice_id.encode("utf-8")).digest()[:4], "little")
    if str(voice.get("gender") or "").lower() == "female":
        return 200.0 + roll % 31  # 200-230 Hz
    return 110.0 + roll % 21  # 110-130 Hz


class MockEngine:
    """Synthetic speech-like audio for CI and tests."""

    name = "mock"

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
        del language  # the mock voice does not care
        mode = tempo.normalize_mode(params.get("tempo"))
        # The mock "reader" is slower or faster per tempo mode, like a multi-tempo voice.
        speed = _preset_speed(preset) * _MOCK_TEMPO_SPEED[mode] * (1 + tempo.clamp_fine(params.get("tempo_fine")) / 100)
        seed = int.from_bytes(hashlib.sha256(text.encode("utf-8")).digest()[:8], "little")
        rng = random.Random(seed)
        pitch = voice_base_pitch(voice)
        total = sum(1 for ch in text if ch.lower() in _VOWELS)
        if total == 0:
            raise WorkerError(1, "synthesize: text has no vowels, nothing to speak")
        parts: list[np.ndarray] = []
        done = 0
        step = max(total // 20, 1)
        progress("synthesize", 0.0, f"0/{total} syllables")
        for ch in text:
            if cancel.is_set():
                raise CancelledError
            if ch.lower() in _VOWELS:
                seconds = rng.uniform(0.12, 0.2) / speed
                parts.append(_syllable(pitch * rng.uniform(0.94, 1.06), seconds, rng))
                done += 1
                if done % step == 0 or done == total:
                    progress("synthesize", done / total, f"{done}/{total} syllables")
                time.sleep(_SYLLABLE_SLEEP_S)
            elif ch in _LONG_PAUSE:
                parts.append(np.zeros(round(_LONG_PAUSE_S / speed * SAMPLE_RATE), dtype=np.float32))
            elif ch.isspace():
                parts.append(np.zeros(round(_SHORT_PAUSE_S / speed * SAMPLE_RATE), dtype=np.float32))
        if cancel.is_set():
            raise CancelledError
        samples = np.concatenate(parts)
        peak = float(np.max(np.abs(samples)))
        if peak > _PEAK:
            samples = samples * (_PEAK / peak)
        out.parent.mkdir(parents=True, exist_ok=True)
        sf.write(str(out), samples, SAMPLE_RATE, subtype="PCM_16")
        progress("write", 1.0, "wrote WAV")
        return {
            "out": str(out),
            "engine": self.name,
            "sample_rate": SAMPLE_RATE,
            "duration_s": round(len(samples) / SAMPLE_RATE, 3),
            "seed": params.get("seed"),  # echoed; the mock is deterministic by text
            "tempo": mode,
            "tempo_tag": tempo.MODE_TAG[mode],
        }

    def unload(self) -> None:
        """The mock caches nothing."""


def _preset_speed(preset: dict[str, Any]) -> float:
    try:
        speed = float(preset.get("speed", 1.0))
    except TypeError, ValueError:
        speed = 1.0
    return min(max(speed, 0.5), 2.0)


def _syllable(freq: float, seconds: float, rng: random.Random) -> np.ndarray:
    n = max(round(seconds * SAMPLE_RATE), 1)
    t = np.arange(n, dtype=np.float32) / SAMPLE_RATE
    vibrato = 1.0 + 0.02 * np.sin(2.0 * np.pi * rng.uniform(4.0, 6.0) * t)
    phase = 2.0 * np.pi * freq * np.cumsum(vibrato, dtype=np.float32) / SAMPLE_RATE
    wave = np.zeros(n, dtype=np.float32)
    for k in range(1, 6):
        wave += np.float32(0.5 / k) * np.sin(k * phase)
    envelope = np.clip(np.sin(np.pi * np.arange(n, dtype=np.float32) / max(n - 1, 1)), 0.0, 1.0) ** 0.7
    return (wave * envelope).astype(np.float32)
