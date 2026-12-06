"""GGUF runtime op ``llm_generate`` with a fake llama.cpp runtime and a fake model in a fake MDL store."""

from __future__ import annotations

import io
import json
import sys
import tarfile
from pathlib import Path

import pytest
from conftest import WorkerProc

from voxprint_audiobook_worker import gguf

FAKE_CLI = '#!/bin/sh\n# fake llama-cli: echo the arguments that matter\necho "generated with $@"\n'


def _fake_store(tmp_path: Path, backend: str = "vulkan") -> tuple[Path, Path]:
    home = tmp_path / "home"
    blobs = home / "models" / "blobs"
    blobs.mkdir(parents=True)
    tar_bytes = io.BytesIO()
    with tarfile.open(fileobj=tar_bytes, mode="w:gz") as archive:
        data = FAKE_CLI.encode()
        info = tarfile.TarInfo("build/bin/llama-cli")
        info.size, info.mode = len(data), 0o755
        archive.addfile(info, io.BytesIO(data))
    runtime_sha, model_sha = "e" * 64, "f" * 64
    for sha, payload in ((runtime_sha, tar_bytes.getvalue()), (model_sha, b"GGUF")):
        (blobs / sha).write_bytes(payload)
        (blobs / f"{sha}.verified").write_text("", encoding="utf-8")
    descriptor = {
        "schema": 1,
        "app": "audiobook-builder",
        "models": [
            {"id": gguf.LLM_MODEL_ID, "files": [{"path": "m.gguf", "size": 4, "sha256": model_sha}]},
            {"id": f"llama-cpp-{backend}", "files": [{"path": "r.tar.gz", "size": 1, "sha256": runtime_sha}]},
        ],
    }
    mdl_json = tmp_path / "mdl.json"
    mdl_json.write_text(json.dumps(descriptor), encoding="utf-8")
    return home, mdl_json


@pytest.fixture
def worker(tmp_path):
    """A worker whose runtime cache lives in the test's temp folder."""
    proc = WorkerProc({"XDG_CACHE_HOME": str(tmp_path / "cache")})
    try:
        yield proc
    finally:
        proc.close()


def test_command_offloads_on_gpu_backends_only(tmp_path):
    gpu = gguf.build_command(tmp_path, tmp_path / "m.gguf", "hi", backend="vulkan", max_tokens=8, temperature=0.5)
    cpu = gguf.build_command(tmp_path, tmp_path / "m.gguf", "hi", backend="cpu", max_tokens=8, temperature=0.5)
    assert gpu[gpu.index("-ngl") + 1] == "999"
    assert cpu[cpu.index("-ngl") + 1] == "0"
    assert gpu[0].endswith("llama-cli")  # old runtime without llama-completion
    assert "--jinja" in gpu and "-st" in gpu
    (tmp_path / "llama-completion").write_text("")
    new = gguf.build_command(tmp_path, tmp_path / "m.gguf", "hi", backend="cuda", max_tokens=8, temperature=0.5)
    assert new[0].endswith("llama-completion")


def test_answer_text_drops_thinking_channel():
    raw = "<|channel>thought\n* plan *<channel|>Ответ модели. [end of text]\n"
    assert gguf.answer_text(raw) == "Ответ модели."
    assert gguf.answer_text("plain answer [end of text]") == "plain answer"
    with pytest.raises(gguf.WorkerError):
        gguf.answer_text("<|channel>thought\n* still planning")


@pytest.mark.skipif(
    sys.platform == "win32", reason="fake runtime is a shell script; the catalog llama.cpp runtimes are Linux builds"
)
def test_llm_generate_end_to_end_with_fake_runtime(worker, tmp_path):
    home, mdl_json = _fake_store(tmp_path)
    rid = worker.send(
        "llm_generate",
        {"prompt": "Mark the speakers.", "gpu_backend": "vulkan", "home": str(home), "mdl_json": str(mdl_json)},
    )
    _, result = worker.wait_result(rid)
    assert result["ok"] is True, result
    assert result["backend"] == "vulkan"
    assert "Mark the speakers." in result["text"]


def test_llm_generate_missing_runtime_is_failure(worker, tmp_path):
    home, mdl_json = _fake_store(tmp_path, backend="cuda")
    rid = worker.send(
        "llm_generate", {"prompt": "x", "gpu_backend": "vulkan", "home": str(home), "mdl_json": str(mdl_json)}
    )
    _, result = worker.wait_result(rid)
    assert result["code"] == 2


def test_llm_generate_unknown_backend_is_usage_error(worker, tmp_path):
    home, mdl_json = _fake_store(tmp_path)
    rid = worker.send(
        "llm_generate", {"prompt": "x", "gpu_backend": "rocm", "home": str(home), "mdl_json": str(mdl_json)}
    )
    _, result = worker.wait_result(rid)
    assert result["code"] == 1


def test_runtime_ids_follow_the_platform():
    assert gguf.runtime_model_id("cuda", "linux") == "llama-cpp-cuda"
    assert gguf.runtime_model_id("vulkan", "win32") == "llama-cpp-vulkan-win"


def _zip(path: Path, files: dict[str, bytes]) -> Path:
    import zipfile

    with zipfile.ZipFile(path, "w") as archive:
        for name, data in files.items():
            archive.writestr(name, data)
    return path


def test_windows_runtime_zips_unpack_into_one_folder(tmp_path):
    programs = _zip(tmp_path / "llama.zip", {"llama-completion.exe": b"MZ", "ggml-cuda.dll": b"MZ"})
    cudart = _zip(tmp_path / "cudart.zip", {"cudart64_13.dll": b"MZ", "cublas64_13.dll": b"MZ"})
    bin_dir = gguf.unpack_runtime([programs, cudart], "a" * 64, root=tmp_path / "cache")
    assert (bin_dir / "llama-completion.exe").is_file()
    assert (bin_dir / "cudart64_13.dll").is_file()
    cmd = gguf.build_command(bin_dir, tmp_path / "m.gguf", "hi", backend="cuda", max_tokens=8, temperature=0.5)
    assert cmd[0].endswith("llama-completion.exe")


def test_runtime_zip_with_unsafe_paths_is_refused(tmp_path):
    bad = _zip(tmp_path / "bad.zip", {"../evil.exe": b"MZ"})
    with pytest.raises(gguf.WorkerError):
        gguf.unpack_runtime(bad, "b" * 64, root=tmp_path / "cache")
