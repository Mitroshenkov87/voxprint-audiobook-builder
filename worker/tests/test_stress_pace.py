"""Russian stress helpers, the pace stretch and the stress/pace worker options (mock engine)."""

from __future__ import annotations

import numpy as np
import soundfile as sf

from voxprint_audiobook_worker import pace, stress

ACUTE = "\u0301"


def test_plus_and_acute_roundtrip():
    assert stress.to_plus(f"замо{ACUTE}к") == "зам+ок"
    assert stress.from_plus("зам+ок") == f"замо{ACUTE}к"
    assert stress.from_plus(stress.to_plus(f"Замо{ACUTE}к")) == f"Замо{ACUTE}к"
    assert stress.from_plus("2+2 = 4") == "2+2 = 4"


def test_mock_accentuate_marks_unmarked_words_once():
    out = stress.mock_accentuate(f"Добрый день, замо{ACUTE}к и да.")
    assert out == f"До{ACUTE}брый день, замо{ACUTE}к и да."
    assert stress.mock_accentuate(out) == out


def test_stretch_changes_length_not_pitch():
    sr = 24000
    t = np.arange(sr * 2) / sr
    tone = (0.3 * np.sin(2 * np.pi * 220 * t)).astype(np.float32)
    slow = pace.stretch(tone, sr, 0.8)
    fast = pace.stretch(tone, sr, 1.25)
    assert abs(len(slow) / len(tone) - 1 / 0.8) < 0.02
    assert abs(len(fast) / len(tone) - 1 / 1.25) < 0.02

    def freq(x):
        spectrum = np.abs(np.fft.rfft(x[sr // 2 : sr // 2 + sr // 2]))
        return np.argmax(spectrum) * sr / (sr // 2)

    assert abs(freq(slow) - 220) < 6
    assert abs(freq(fast) - 220) < 6


def test_pace_one_leaves_file_alone(tmp_path):
    path = tmp_path / "a.wav"
    sf.write(path, np.zeros(2400, dtype=np.float32), 24000, subtype="PCM_16")
    before = path.read_bytes()
    assert pace.apply_to_file(path, 1.0) is False
    assert path.read_bytes() == before


def test_synthesize_with_stress_and_pace(worker, tmp_path):
    params = {
        "text": "Добрый день. Это короткая проверка голоса.",
        "voice": {"id": "seremet", "gender": "male", "language": "ru"},
        "preset": {},
        "out": str(tmp_path / "plain.wav"),
        "language": "ru",
    }
    _, plain = worker.wait_result(worker.send("synthesize", params))
    assert plain["ok"] is True and "spoken_text" not in plain
    params["out"] = str(tmp_path / "slow.wav")
    params.update({"stress": True, "pace": 0.8, "tts_model_id": "qwen3-tts-1.7b-ru-stress"})
    _, slow = worker.wait_result(worker.send("synthesize", params))
    assert slow["ok"] is True
    assert ACUTE in slow["spoken_text"]
    assert slow["pace"] == 0.8
    plain_len = sf.info(tmp_path / "plain.wav").duration
    slow_len = sf.info(tmp_path / "slow.wav").duration
    assert slow_len > plain_len * 1.15


def test_accentuate_op(worker):
    _, result = worker.wait_result(worker.send("accentuate", {"text": f"Добрый замо{ACUTE}к"}))
    assert result["ok"] is True
    assert result["text"] == f"До{ACUTE}брый замо{ACUTE}к"
    _, bad = worker.wait_result(worker.send("accentuate", {"text": "  "}))
    assert bad["ok"] is False and bad["code"] == 1
