"""End-to-end tests: drive the worker as a subprocess (VXA_ENGINE=mock).

No torch, no network, no models.
"""

from __future__ import annotations

import json
import queue

import numpy as np
import pytest
import soundfile as sf

SAMPLE_TEXT = "Добрый день. Это короткая проверка голоса."


def _synthesize_params(out, text=SAMPLE_TEXT, voice=None):
    return {
        "text": text,
        "voice": voice or {"id": "seremet", "gender": "male", "language": "ru"},
        "preset": {},
        "out": str(out),
        "language": "ru",
    }


def _make_dataset(root, clips=3, seconds=1.0):
    root.mkdir(parents=True, exist_ok=True)
    t = np.arange(int(24000 * seconds), dtype=np.float32) / 24000
    for i in range(clips):
        sf.write(root / f"clip{i}.wav", 0.2 * np.sin(2 * np.pi * 220 * t), 24000)
        (root / f"clip{i}.txt").write_text(f"transcript {i}", encoding="utf-8")
    return root


def _train_config(dataset, **overrides):
    config = {
        "dataset_dir": str(dataset),
        "base_model_id": "qwen3-tts-1.7b-base",
        "rank": 16,
        "alpha": 32,
        "lr": 1e-4,
        "epochs": 2,
        "batch_size": 2,
        "grad_accum": 1,
        "adapter_scale": 1.0,
        "voice_name": "testvoice",
    }
    config.update(overrides)
    return config


def test_hello(worker):
    hello = worker.hello
    assert hello["id"] is None
    assert hello["type"] == "hello"
    assert hello["protocol"] == 1
    assert "mock" in hello["engines"]
    assert isinstance(hello["devices"], list)
    kinds = {device["type"] for device in hello["devices"]}
    assert {"cpu", "cuda", "vulkan", "nvidia-smi"} <= kinds
    cpu = next(device for device in hello["devices"] if device["type"] == "cpu")
    assert cpu["cores"] > 0
    assert cpu["ram_gb"] > 0


def test_synthesize_writes_valid_wav(worker, tmp_path):
    out = tmp_path / "preview.wav"
    rid = worker.send("synthesize", _synthesize_params(out))
    progress, result = worker.wait_result(rid)
    assert result["ok"] is True
    assert result["code"] == 0
    assert result["out"] == str(out)
    assert result["engine"] == "mock"
    assert progress, "expected progress lines before the result"
    assert all(line["type"] == "progress" for line in progress)
    fractions = [line["fraction"] for line in progress]
    assert fractions == sorted(fractions)
    data, sr = sf.read(out)
    info = sf.info(out)
    assert sr == 24000
    assert info.channels == 1
    assert info.subtype == "PCM_16"
    assert len(data) / sr > 0.5
    rms = float(np.sqrt(np.mean(np.square(data, dtype=np.float64))))
    assert rms > 0.01


def test_synthesize_reports_the_seed_it_was_given(worker, tmp_path):
    params = _synthesize_params(tmp_path / "seeded.wav")
    params["seed"] = 4242
    rid = worker.send("synthesize", params)
    _, result = worker.wait_result(rid)
    assert result["ok"] is True
    assert result["seed"] == 4242


def test_harmless_library_notices_are_filtered():
    import logging

    from voxprint_audiobook_worker.server import _QuietHarmless

    def record(message):
        return logging.LogRecord("x", logging.INFO, __file__, 1, message, None, None)

    quiet = _QuietHarmless()
    assert not quiet.filter(record("code_predictor_config is None. Initializing defaults"))
    assert not quiet.filter(record("repetition_penalty applies only to new tokens with inputs_embeds"))
    assert quiet.filter(record("voice changed a -> b: reloading base model"))


def test_exactly_one_result_per_request(worker, tmp_path):
    rid = worker.send("synthesize", _synthesize_params(tmp_path / "a.wav", text="раз два"))
    _, result = worker.wait_result(rid)
    assert result["ok"] is True
    with pytest.raises(queue.Empty):
        worker.read_line(timeout=1.0)


def test_cancel_during_long_synthesis(worker, tmp_path):
    rid = worker.send("synthesize", _synthesize_params(tmp_path / "long.wav", text="а" * 4000))
    first = worker.read_line(timeout=20)
    assert first["id"] == rid
    assert first["type"] == "progress"
    cancel_id = worker.send("cancel", {"target": rid})
    results, _ = worker.wait_results({rid, cancel_id}, timeout=30)
    assert results[rid]["ok"] is False
    assert results[rid]["code"] == 3
    assert results[cancel_id]["ok"] is True


def test_unknown_op_returns_code_1(worker):
    rid = worker.send("frobnicate", {"x": 1})
    _, result = worker.wait_result(rid)
    assert result["ok"] is False
    assert result["code"] == 1


def test_train_dry_run(worker, tmp_path):
    dataset = _make_dataset(tmp_path / "dataset")
    rid = worker.send("train_dry_run", _train_config(dataset))
    _, result = worker.wait_result(rid)
    assert result["ok"] is True, result
    assert result["dry_run"] is True
    assert result["started"] is False
    assert result["clips"] == 3
    assert result["steps"] == 4  # ceil(3 / 2 / 1) * 2 epochs
    assert result["needed_models"] == ["qwen3-tts-1.7b-base"]
    assert result["vram_estimate_gb"] > 0
    assert result["minutes"] == pytest.approx(3 / 60, abs=0.02)


def test_train_dry_run_bad_config(worker, tmp_path):
    dataset = _make_dataset(tmp_path / "dataset")
    lonely = tmp_path / "lonely"
    lonely.mkdir()
    sf.write(lonely / "clip.wav", np.zeros(24000, dtype=np.float32), 24000)
    bad_configs = [
        _train_config(dataset, dataset_dir=str(tmp_path / "missing")),  # dataset_dir absent
        _train_config(dataset, rank=0),  # out of range
        _train_config(dataset, epochs=0),  # out of range
        _train_config(lonely),  # clip without transcript
    ]
    for config in bad_configs:
        rid = worker.send("train_dry_run", config)
        _, result = worker.wait_result(rid)
        assert result["ok"] is False, config
        assert result["code"] == 2, config


def test_models_state(worker, tmp_path):
    home = tmp_path / "home"
    blobs = home / "models" / "blobs"
    blobs.mkdir(parents=True)

    def add_blob(sha, size, verified=True):
        (blobs / sha).write_bytes(b"x" * size)
        if verified:
            (blobs / f"{sha}.verified").write_text("", encoding="utf-8")

    sha_installed = "a" * 64
    sha_present = "b" * 64
    sha_unverified = "c" * 64
    sha_missing = "d" * 64
    add_blob(sha_installed, 3)
    add_blob(sha_present, 4)
    add_blob(sha_unverified, 5, verified=False)  # blob without .verified -> not present
    descriptor = {
        "schema": 1,
        "app": "audiobook-builder",
        "models": [
            {"id": "m-installed", "files": [{"path": "a/f", "size": 3, "sha256": sha_installed}]},
            {
                "id": "m-partial",
                "files": [
                    {"path": "b/f1", "size": 4, "sha256": sha_present},
                    {"path": "b/f2", "size": 5, "sha256": sha_unverified},
                ],
            },
            {"id": "m-missing", "files": [{"path": "c/f", "size": 7, "sha256": sha_missing}]},
        ],
    }
    mdl_json = tmp_path / "mdl.json"
    mdl_json.write_text(json.dumps(descriptor), encoding="utf-8")
    rid = worker.send("models_state", {"mdl_json": str(mdl_json), "home": str(home)})
    _, result = worker.wait_result(rid)
    assert result["ok"] is True
    models = result["models"]
    assert models["m-installed"]["state"] == "installed"
    assert models["m-installed"]["bytes"] == 3
    assert models["m-partial"]["state"] == "partial"
    assert models["m-partial"]["files_present"] == 1
    assert models["m-partial"]["bytes"] == 4
    assert models["m-missing"]["state"] == "missing"
    assert models["m-missing"]["bytes"] == 0


def test_shutdown_exits_zero(worker):
    rid = worker.send("shutdown")
    _, result = worker.wait_result(rid)
    assert result["ok"] is True
    assert worker.proc.wait(timeout=15) == 0


def test_eof_exits_zero(worker):
    assert worker.proc.stdin is not None
    worker.proc.stdin.close()
    assert worker.proc.wait(timeout=15) == 0
