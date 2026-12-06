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


TEMPO_TXT = """=== БЛОК 16. ТЕМП 1 ИЗ 3: НЕСПЕШНО ===
[Медленно.]

Сервер снова работает ровно. [≈ 3 с]
Датчик прогревают десять минут. [≈ 3 с]

=== BLOCK 17. TEMPO 2 OF 3: THOUGHTFUL ===
Сервер снова работает ровно. [≈ 2 s]
Датчик прогревают десять минут. [≈ 2 s]

=== БЛОК 18. ТЕМП 3 ИЗ 3: БОДРО ===
Сервер снова работает ровно. [≈ 2 с]
Датчик прогревают десять минут. [≈ 2 с]

=== БЛОК 20. НЕОБЯЗАТЕЛЬНО: МАТ ===
Ну пиздец, опять сборка упала.

=== БЛОК 22. ЗАЯВЛЕНИЕ ВЛАДЕЛЬЦА ГОЛОСА ===
Меня зовут [ИМЯ].
"""


def test_block_kinds_and_tempo_targets(tmp_path):
    assert sr_mod.block_kind("=== БЛОК 16. ТЕМП 1 ИЗ 3: НЕСПЕШНО (РЕКОМЕНДУЕТСЯ) ===") == ("main", "slow")
    assert sr_mod.block_kind("=== BLOCK 18. TEMPO 3 OF 3: BRISK ===") == ("main", "fast")
    assert sr_mod.block_kind("=== BLOCK 20. OPTIONAL: SWEARING ===") == ("optional", None)
    assert sr_mod.block_kind("=== BLOCK 22. VOICE OWNER STATEMENT ===") == ("statement", None)
    p = tmp_path / "s.txt"
    p.write_text(TEMPO_TXT, encoding="utf-8")
    entries = sr_mod.script_entries(p)
    assert [e["tempo"] for e in entries] == ["slow", "slow", "normal", "normal", "fast", "fast", None]
    assert entries[0]["text"] == "Сервер снова работает ровно." and entries[0]["target_s"] == 3.0
    assert entries[-1]["kind"] == "optional"


def test_tempo_check_names_the_block_to_read_again():
    entries = [{"tempo": t, "text": "Сервер снова работает ровно."} for t in ("slow", "normal", "fast")]
    lines, problems = sr_mod.tempo_check(entries, [2.05, 2.0, 1.5])
    assert len(problems) == 1 and "unhurried block" in problems[0]
    lines, problems = sr_mod.tempo_check(entries, [2.6, 2.0, 1.5])
    assert problems == [] and "OK" in lines[-1]


@needs_ffmpeg
def test_split_writes_tempo_tags(tmp_path):
    s = tmp_path / "s.txt"
    s.write_text(TEMPO_TXT, encoding="utf-8")
    a = tmp_path / "rec.wav"
    parts = [silence(1)]
    for seconds in (3.0, 3.2, 2.2, 2.4, 1.6, 1.7):
        parts += [tone(seconds), silence(1.2)]
    write(a, parts)
    out = tmp_path / "ds"
    assert sr_mod.main(["--script", str(s), "--audio", str(a), "--out", str(out), "--blocks", "16-18"]) == 0
    tags = (out / "tempo.csv").read_text(encoding="utf-8").splitlines()[1:]
    assert tags == [
        "b16-01.wav|slow",
        "b16-02.wav|slow",
        "b17-01.wav|normal",
        "b17-02.wav|normal",
        "b18-01.wav|fast",
        "b18-02.wav|fast",
    ]
    assert (out / "b16-01.txt").read_text(encoding="utf-8").strip() == "Сервер снова работает ровно."

    from voxprint_audiobook_worker import tempo

    assert tempo.read_tags(out) == {
        "b16-01": "slow",
        "b16-02": "slow",
        "b17-01": "normal",
        "b17-02": "normal",
        "b18-01": "fast",
        "b18-02": "fast",
    }
