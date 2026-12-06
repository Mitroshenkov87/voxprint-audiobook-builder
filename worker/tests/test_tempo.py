"""Tempo tags, the dataset tempo report, the offset blend and the mock engine's tempo modes."""

from __future__ import annotations

import numpy as np
import pytest
import soundfile as sf
from test_server import _synthesize_params, _train_config

from voxprint_audiobook_worker import tempo
from voxprint_audiobook_worker.training import dataset_rows, tempo_analysis, use_tempo_tags

SR = 24000
TEXT = "Сервер перезапустился, и журнал снова показывает ровную загрузку процессора."


def _voiced(seconds: float, pad: float = 0.3) -> np.ndarray:
    t = np.arange(int(SR * seconds), dtype=np.float32) / SR
    tone = 0.3 * np.sin(2 * np.pi * 180 * t)
    silence = np.zeros(int(SR * pad), dtype=np.float32)
    return np.concatenate([silence, tone, silence])


def _dataset(root, durations, tags=None):
    root.mkdir(parents=True, exist_ok=True)
    for i, seconds in enumerate(durations):
        sf.write(root / f"b{i:03d}.wav", _voiced(seconds), SR)
        (root / f"b{i:03d}.txt").write_text(TEXT, encoding="utf-8")
    if tags:
        tempo.write_tags(root, tags)
    return root


def test_speech_seconds_cuts_the_padding():
    assert tempo.speech_seconds(_voiced(4.0, pad=0.5), SR) == pytest.approx(4.0, abs=0.03)
    assert tempo.speech_seconds(np.zeros(10, dtype=np.float32), SR) == 0.0


def test_spoken_chars_and_rate():
    assert tempo.spoken_chars("Сто́ит, — да!") == len("Стоит да")
    assert tempo.clip_rate("короткий", 2.0) is None  # under 10 characters
    assert tempo.clip_rate(TEXT, 0.5) is None  # under a second
    assert tempo.clip_rate(TEXT, 5.0) == pytest.approx(tempo.spoken_chars(TEXT) / 5.0)


def test_auto_tags_against_the_median():
    rows = [{"audio": f"c{i}.wav", "rate": r} for i, r in enumerate([10, 12, 12, 12, 14, None])]
    tempo.tag_rows(rows, {"c5": "fast"})
    assert [r["tempo"] for r in rows] == ["slow", "normal", "normal", "normal", "fast", "fast"]
    assert rows[5]["tempo_source"] == "script" and rows[0]["tempo_source"] == "auto"


def test_tags_file_round_trip(tmp_path):
    tempo.write_tags(tmp_path, {"b16-01": "slow", "b18-01": "fast", "x": "bogus"})
    assert tempo.read_tags(tmp_path) == {"b16-01": "slow", "b18-01": "fast"}
    assert tempo.read_tags(tmp_path / "missing") == {}


def test_report_enables_offsets_and_flags_same_tempo_blocks(tmp_path):
    # 14 slow script clips that are really read at the thoughtful rate, 14 fast ones that are faster.
    durations = [6.0] * 14 + [6.0] * 14 + [4.5] * 14
    tags = {f"b{i:03d}": "slow" for i in range(14)} | {f"b{i:03d}": "fast" for i in range(28, 42)}
    root = _dataset(tmp_path / "ds", durations, tags)
    info = tempo_analysis(root, dataset_rows(root))
    assert info["enabled"] is True
    assert info["tags"]["slow"]["clips"] == 14 and info["tags"]["slow"]["script_clips"] == 14
    assert any("unhurried block" in w for w in info["warnings"])
    assert not any("brisk block" in w for w in info["warnings"])
    assert info["reread"] == ["unhurried"]
    assert info["steps_pct"]["unhurried"] == 0 and info["steps_pct"]["brisk"] > 20
    assert info["tags"]["normal"]["speech_wpm"] > 0


def test_tempo_tags_off_ignores_tempo_csv(tmp_path):
    # The same dataset as above, but the app says tempo modes are off: tempo.csv is not read at all.
    durations = [6.0] * 14 + [6.0] * 14 + [4.5] * 14
    tags = {f"b{i:03d}": "slow" for i in range(14)} | {f"b{i:03d}": "fast" for i in range(28, 42)}
    root = _dataset(tmp_path / "ds", durations, tags)
    rows = dataset_rows(root)
    tempo_analysis(root, rows, script_tags=False)
    assert all(row["tempo_source"] == "auto" for row in rows)
    off = tempo_analysis(root, dataset_rows(root), script_tags=False)
    assert all(t["script_clips"] == 0 for t in off["tags"].values())
    on = tempo_analysis(root, dataset_rows(root))
    assert on["tags"]["slow"]["script_clips"] == 14


def test_use_tempo_tags_flag():
    assert use_tempo_tags({}) is True
    assert use_tempo_tags({"tempo_tags": True}) is True
    assert use_tempo_tags({"tempo_tags": False}) is False


def test_report_without_enough_tagged_clips(tmp_path):
    root = _dataset(tmp_path / "ds", [6.0] * 5)
    info = tempo_analysis(root, dataset_rows(root))
    assert info["enabled"] is False
    assert "keeps one tempo" in info["warnings"][0]


def test_blend_moves_towards_the_neighbour():
    offsets = {"slow": np.array([-2.0, 0.0]), "fast": np.array([0.0, 4.0])}
    assert tempo.blend(offsets, "normal", 0).tolist() == [0.0, 0.0]
    assert tempo.blend(offsets, "slow", 0).tolist() == [-2.0, 0.0]
    assert tempo.blend(offsets, "normal", -10).tolist() == [-1.0, 0.0]  # half way to slow
    assert tempo.blend(offsets, "normal", 10).tolist() == [0.0, 2.0]
    assert tempo.blend(offsets, "slow", -10).tolist() == [-3.0, 0.0]  # past the slow end, linear
    assert tempo.blend(offsets, "fast", 25).tolist() == [0.0, 6.0]  # fine is clamped to +-10
    assert tempo.blend({}, "slow", 0) is None


def test_mode_validation():
    assert tempo.normalize_mode(None) == "thoughtful"
    assert tempo.normalize_mode(" Standard ") == "standard"
    with pytest.raises(ValueError):
        tempo.normalize_mode("ludicrous")
    assert tempo.clamp_fine("-30") == -10 and tempo.clamp_fine("x") == 0


def test_spk_offset_only_for_slow_and_fast():
    torch = pytest.importorskip("torch")
    from voxprint_audiobook_worker.lora_train import _spk_for

    spk = torch.ones(1, 3, dtype=torch.bfloat16)
    delta = torch.nn.Parameter(torch.tensor([[1.0, 1.0, 1.0], [-1.0, 0.0, 0.0]]))
    assert _spk_for({"spk_embedding": spk, "tempo": "normal"}, delta) is spk
    slow = _spk_for({"spk_embedding": spk, "tempo": "slow"}, delta)
    assert slow.dtype == torch.bfloat16 and slow.float().tolist() == [[2.0, 2.0, 2.0]]
    fast = _spk_for({"spk_embedding": spk, "tempo": "fast"}, delta)
    fast.float().sum().backward()
    assert delta.grad[1].tolist() == [1.0, 1.0, 1.0] and delta.grad[0].tolist() == [0.0, 0.0, 0.0]


def test_dry_run_reports_tempo(worker, tmp_path):
    root = _dataset(tmp_path / "ds", [6.0] * 3)
    rid = worker.send("train_dry_run", _train_config(root))
    _, result = worker.wait_result(rid)
    assert result["ok"] is True, result
    assert set(result["tempo"]["tags"]) == {"slow", "normal", "fast"}
    assert result["tempo"]["enabled"] is False


def test_mock_tempo_modes_change_the_length(worker, tmp_path):
    lengths = {}
    for mode in ("unhurried", "thoughtful", "standard"):
        params = _synthesize_params(tmp_path / f"{mode}.wav") | {"tempo": mode}
        _, result = worker.wait_result(worker.send("synthesize", params))
        assert result["ok"] is True, result
        assert result["tempo"] == mode and result["tempo_tag"] == tempo.MODE_TAG[mode]
        lengths[mode] = result["duration_s"]
    assert lengths["unhurried"] > lengths["thoughtful"] > lengths["standard"]
    _, bad = worker.wait_result(worker.send("synthesize", _synthesize_params(tmp_path / "x.wav") | {"tempo": "x"}))
    assert bad["ok"] is False and bad["code"] == 1


def test_qwen3_prompt_per_tempo_mode_uses_tag_ref_and_offset():
    torch = pytest.importorskip("torch")
    from types import SimpleNamespace

    from voxprint_audiobook_worker.engines.qwen3 import Qwen3Engine

    calls = []

    class FakeModel:
        def create_voice_clone_prompt(self, ref_audio, ref_text):
            calls.append(ref_text)
            return [SimpleNamespace(ref_spk_embedding=torch.zeros(3, dtype=torch.bfloat16))]

    engine = Qwen3Engine()
    engine._model = FakeModel()
    engine._prompt = ["single-tempo prompt"]
    assert engine._prompt_for("unhurried", 0) == (["single-tempo prompt"], "slow")  # no offsets learned
    engine._center = torch.tensor([1.0, 1.0, 1.0])
    engine._offsets = {"slow": np.array([-1.0, 0.0, 0.0]), "fast": np.array([0.0, 0.0, 2.0])}
    engine._refs = {"normal": (None, SR, "normal ref"), "slow": (None, SR, "slow ref")}
    prompt, tag = engine._prompt_for("unhurried", 0)
    assert tag == "slow" and calls == ["slow ref"]
    assert prompt[0].ref_spk_embedding.float().tolist() == [0.0, 1.0, 1.0]
    prompt, tag = engine._prompt_for("standard", -10)  # no fast ref clip: the normal one
    assert tag == "fast" and calls[-1] == "normal ref"
    assert prompt[0].ref_spk_embedding.float().tolist() == [1.0, 1.0, 2.0]
    engine._prompt_for("unhurried", 0)
    assert len(calls) == 2  # cached
