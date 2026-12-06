"""scripts/split_recording.py: cuts a synthetic 'recording' into per-line clips."""

import importlib.util
import shutil
import wave
from pathlib import Path

import numpy as np
import pytest

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "split_recording.py"
spec = importlib.util.spec_from_file_location("split_recording", SCRIPT)
sr_mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sr_mod)

needs_ffmpeg = pytest.mark.skipif(shutil.which("ffmpeg") is None, reason="ffmpeg not installed")
SR = 24000
TXT = """=== БЛОК 1. ПРИВЕТСТВИЕ ===
[Тихо.]

Первая строка.
Вторая, с запятой.
Третья строка!

=== БЛОК 2. ДАЛЬШЕ ===
Сто\u0301ит ли это?

=== БЛОК 18. ЗАЯВЛЕНИЕ ===
Меня зовут [ИМЯ].
"""


def tone(seconds):
    t = np.arange(int(seconds * SR)) / SR
    return (0.3 * np.sin(2 * np.pi * 200 * t) * (1 + 0.3 * np.sin(2 * np.pi * 3 * t))).astype(np.float32)


def silence(seconds):
    return np.zeros(int(seconds * SR), dtype=np.float32)


def write(path, parts):
    y = np.concatenate(parts)
    y = y + np.random.default_rng(0).normal(0, 1e-4, len(y)).astype(np.float32)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes((np.clip(y, -1, 1) * 32767).astype("<i2").tobytes())


def test_script_lines_skip_hints_headers_stress_and_owner_statement(tmp_path):
    p = tmp_path / "s.txt"
    p.write_text(TXT, encoding="utf-8")
    lines = sr_mod.script_lines(p, {1, 2, 18})
    assert [(b, k) for b, k, _ in lines] == [(1, 1), (1, 2), (1, 3), (2, 1)]
    assert lines[-1][2] == "Стоит ли это?"
    assert sr_mod.parse_blocks("1-3,5") == {1, 2, 3, 5}


@needs_ffmpeg
def test_split_matches_lines_and_writes_pairs(tmp_path):
    s = tmp_path / "s.txt"
    s.write_text(TXT, encoding="utf-8")
    a = tmp_path / "rec.wav"
    parts = [silence(1), tone(2.0), silence(1.2), tone(1.0), silence(0.15), tone(1.0)]
    parts += [silence(1.3), tone(2.5), silence(1.1), tone(1.5), silence(1)]
    write(a, parts)
    out = tmp_path / "ds"
    assert sr_mod.main(["--script", str(s), "--audio", str(a), "--out", str(out), "--blocks", "1-2"]) == 0
    names = sorted(p.name for p in out.iterdir())
    assert names == [f"{c}.{e}" for c in ("b01-01", "b01-02", "b01-03", "b02-01") for e in ("txt", "wav")]
    assert (out / "b01-02.txt").read_text(encoding="utf-8").strip() == "Вторая, с запятой."
    with wave.open(str(out / "b01-02.wav")) as w:
        assert w.getframerate() == SR and w.getnchannels() == 1
        assert 2.0 < w.getnframes() / SR < 2.6  # two 1 s halves bridged over the 0.15 s comma


@needs_ffmpeg
def test_split_reports_mismatch_when_lines_are_missing(tmp_path):
    s = tmp_path / "s.txt"
    s.write_text(TXT, encoding="utf-8")
    a = tmp_path / "rec.wav"
    write(a, [silence(1), tone(2.0), silence(1.2), tone(2.0), silence(1)])
    out = tmp_path / "ds"
    assert sr_mod.main(["--script", str(s), "--audio", str(a), "--out", str(out), "--blocks", "1-2"]) == 2
    assert not out.exists()
