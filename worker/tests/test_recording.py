"""prepare_recording: a synthetic reading of the script (noise bursts with pauses) is cut back into its lines."""

from __future__ import annotations

import threading
import wave
from pathlib import Path

import numpy as np
import pytest

from voxprint_audiobook_worker import recording

SCRIPTS = Path(__file__).resolve().parents[2] / "docs" / "recording-scripts"
SR = recording.SR


def _speech(seconds: float, rng: np.random.Generator) -> np.ndarray:
    n = int(seconds * SR)
    t = np.arange(n) / SR
    env = 0.5 + 0.5 * np.sin(2 * np.pi * 4 * t) ** 2  # syllable-like wobble, never silent
    return (0.2 * env * rng.standard_normal(n)).astype(np.float32)


def _reading(entries, rate: float, rng, commas: bool = True, cough_every: int = 0) -> np.ndarray:
    parts = [np.zeros(int(0.8 * SR), np.float32)]
    for n, e in enumerate(entries):
        d = recording.spoken_chars(e["text"]) / rate * recording.TEMPO_FACTOR[e["tempo"]]
        d *= rng.uniform(0.85, 1.15)
        if commas and "," in e["text"] and d > 2:
            parts += [_speech(d * 0.45, rng), np.zeros(int(0.3 * SR), np.float32), _speech(d * 0.55, rng)]
        else:
            parts.append(_speech(d, rng))
        parts.append(np.zeros(int(rng.uniform(0.7, 1.4) * SR), np.float32))
        if cough_every and n % cough_every == cough_every - 1:
            parts += [_speech(0.25, rng), np.zeros(int(0.8 * SR), np.float32)]
    y = np.concatenate(parts)
    return y + (0.0005 * rng.standard_normal(len(y))).astype(np.float32)


def _write(path: Path, y: np.ndarray) -> None:
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes((np.clip(y, -1, 1) * 32767).astype("<i2").tobytes())


def _run(tmp_path, inputs, script):
    return recording.prepare(
        {"inputs": [str(p) for p in inputs], "script": str(script), "out": str(tmp_path / "ds")},
        threading.Event(),
        lambda *a: None,
    )


@pytest.mark.parametrize("lang", ["ru", "en"])
def test_long_file_with_one_optional_block(tmp_path, lang):
    script = SCRIPTS / f"Voxprint-RecordingScript-{lang}.txt"
    entries = recording.script_entries(script.read_text(encoding="utf-8"))
    optional = sorted({e["block"] for e in entries if e["kind"] == "optional"})
    assert optional, "the script has optional blocks"
    read = [e for e in entries if e["kind"] == "main" or e["block"] == optional[0]]
    rng = np.random.default_rng(1)
    y = _reading(read, 11.0, rng, cough_every=40)
    _write(tmp_path / "take.wav", y)
    res = _run(tmp_path, [tmp_path / "take.wav"], script)
    rep = res["report"]
    assert rep["optional_blocks"] == [optional[0]]
    assert rep["lines_found"] >= 0.97 * len(read)
    assert res["clips"] == rep["lines_found"]
    ds = tmp_path / "ds"
    assert len(list(ds.glob("*.wav"))) == res["clips"]
    tempo = (ds / "tempo.csv").read_text(encoding="utf-8")
    assert "|slow" in tempo and "|fast" in tempo
    assert not [i for i in rep["quality"]["issues"] if i["level"] == "bad"]
    assert rep["tempo"]["complete"] and not rep["tempo"]["reread"]


def test_several_files_in_order(tmp_path):
    script = SCRIPTS / "Voxprint-RecordingScript-en.txt"
    entries = [e for e in recording.script_entries(script.read_text(encoding="utf-8")) if e["kind"] == "main"]
    rng = np.random.default_rng(2)
    half = len(entries) // 2
    _write(tmp_path / "a.wav", _reading(entries[:half], 13.0, rng))
    _write(tmp_path / "b.wav", _reading(entries[half:], 13.0, rng))
    res = _run(tmp_path, [tmp_path / "a.wav", tmp_path / "b.wav"], script)
    assert res["report"]["optional_blocks"] == []
    assert res["report"]["lines_found"] >= 0.97 * len(entries)


def test_flat_tempo_asks_for_a_reread(tmp_path):
    script = SCRIPTS / "Voxprint-RecordingScript-en.txt"
    entries = [e for e in recording.script_entries(script.read_text(encoding="utf-8")) if e["kind"] == "main"]
    flat = [dict(e, tempo="normal" if e["tempo"] else None) for e in entries]
    rng = np.random.default_rng(3)
    _write(tmp_path / "t.wav", _reading(flat, 12.0, rng, commas=False))
    res = _run(tmp_path, [tmp_path / "t.wav"], script)
    assert set(res["report"]["tempo"]["reread"]) == {"unhurried", "brisk"}
    assert any(i["code"] == "tempo_reread" for i in res["report"]["quality"]["issues"])


def test_short_or_noisy_is_refused(tmp_path):
    script = SCRIPTS / "Voxprint-RecordingScript-en.txt"
    rng = np.random.default_rng(4)
    _write(tmp_path / "s.wav", np.concatenate([_speech(20, rng), np.zeros(SR, np.float32)]))
    res = _run(tmp_path, [tmp_path / "s.wav"], script)
    assert res["clips"] == 0
    assert any(i["code"] == "short" for i in res["report"]["quality"]["issues"])


def test_unrelated_recording_is_not_the_script(tmp_path):
    script = SCRIPTS / "Voxprint-RecordingScript-ru.txt"
    rng = np.random.default_rng(5)
    parts = []
    for _ in range(120):  # two minutes of 1 s blips: nothing like the script lines
        parts += [_speech(0.6, rng), np.zeros(int(0.4 * SR), np.float32)]
    _write(tmp_path / "x.wav", np.concatenate(parts))
    res = _run(tmp_path, [tmp_path / "x.wav"], script)
    assert res["clips"] == 0
    assert any(i["code"] == "not_script" for i in res["report"]["quality"]["issues"])
