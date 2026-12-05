"""GGUF text models through a llama.cpp runtime (op ``llm_generate``).

The model (uncensored Gemma 4 12B Q4_K_M, ``gemma-4-12b-it-abliterated-q4``) and the llama.cpp runtime tarball
(``llama-cpp-cuda`` | ``llama-cpp-vulkan`` | ``llama-cpp-cpu``) both come from the MDL store. The runtime tarball is
unpacked once into ``<cache>/voxprint-audiobook/runtime/<sha12>/`` (program files, not model weights); the GGUF file is
read in place from ``models/blobs/<sha256>``.

Backends: ``cuda`` is the default on NVIDIA, ``vulkan`` runs on any GPU with a Vulkan driver, ``cpu`` everywhere.
"""

from __future__ import annotations

import os
import subprocess
import tarfile
import threading
from pathlib import Path
from typing import Any

from .errors import CancelledError, WorkerError
from .mdl_bridge import blobs_dir, descriptor_model, load_descriptor, resolve_home, resolve_mdl_json

LLM_MODEL_ID = "gemma-4-12b-it-abliterated-q4"
BACKENDS = ("cuda", "vulkan", "cpu")


def runtime_model_id(backend: str) -> str:
    """MDL model id of the llama.cpp runtime for ``backend``."""
    if backend not in BACKENDS:
        raise WorkerError(1, f"unknown gpu_backend {backend!r} (expected one of {', '.join(BACKENDS)})")
    return f"llama-cpp-{backend}"


def cache_root() -> Path:
    """Folder for unpacked runtimes (``$XDG_CACHE_HOME`` or ``~/.cache``)."""
    base = os.environ.get("XDG_CACHE_HOME") or str(Path.home() / ".cache")
    return Path(base) / "voxprint-audiobook" / "runtime"


def _ready_blob(home: Path, entry: dict[str, Any], model_id: str) -> Path:
    blob = blobs_dir(home) / str(entry["sha256"])
    if not blob.is_file() or not blob.with_name(blob.name + ".verified").is_file():
        raise WorkerError(
            2, f"{model_id} is not installed; download it with: voxprint-audiobook model download {model_id}"
        )
    return blob


def unpack_runtime(blob: Path, sha256: str, root: Path | None = None) -> Path:
    """Unpack a llama.cpp tarball once and return the folder that holds ``llama-cli``."""
    target = (root or cache_root()) / sha256[:12]
    marker = target / ".complete"
    if not marker.is_file():
        target.mkdir(parents=True, exist_ok=True)
        with tarfile.open(blob, "r:gz") as archive:
            archive.extractall(target, filter="data")
        marker.write_text("ok\n", encoding="utf-8")
    for candidate in sorted(target.rglob("llama-cli")):
        if candidate.is_file():
            return candidate.parent
    raise WorkerError(2, f"llama-cli not found in the runtime {blob.name}")


def build_command(
    bin_dir: Path, model: Path, prompt: str, *, backend: str, max_tokens: int, temperature: float
) -> list[str]:
    """The llama.cpp command line for one non-interactive completion."""
    command = [
        str(bin_dir / "llama-cli"),
        "-m",
        str(model),
        "-p",
        prompt,
        "-n",
        str(max_tokens),
        "--temp",
        str(temperature),
        "-no-cnv",
        "--no-display-prompt",
    ]
    command += ["-ngl", "0"] if backend == "cpu" else ["-ngl", "999"]
    return command


def llm_generate(params: dict[str, Any], cancel: threading.Event) -> dict[str, Any]:
    """Run one completion with the uncensored Gemma 4 12B on the chosen backend."""
    prompt = str(params.get("prompt") or "")
    if not prompt:
        raise WorkerError(1, "llm_generate needs a prompt")
    backend = str(params.get("gpu_backend") or "cuda")
    home = resolve_home(params)
    descriptor = load_descriptor(resolve_mdl_json(params))
    model_entry = descriptor_model(descriptor, LLM_MODEL_ID)["files"][0]
    runtime_entry = descriptor_model(descriptor, runtime_model_id(backend))["files"][0]
    model = _ready_blob(home, model_entry, LLM_MODEL_ID)
    runtime = _ready_blob(home, runtime_entry, runtime_model_id(backend))
    bin_dir = unpack_runtime(runtime, str(runtime_entry["sha256"]))
    command = build_command(
        bin_dir,
        model,
        prompt,
        backend=backend,
        max_tokens=int(params.get("max_tokens") or 512),
        temperature=float(params.get("temperature") or 0.7),
    )
    env = dict(os.environ, LD_LIBRARY_PATH=f"{bin_dir}:{os.environ.get('LD_LIBRARY_PATH', '')}")
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=env)
    while process.poll() is None:
        if cancel.wait(0.2):
            process.kill()
            process.wait()
            raise CancelledError
    text = process.stdout.read() if process.stdout else ""
    if process.returncode != 0:
        raise WorkerError(2, f"llama.cpp exited with code {process.returncode}")
    return {"text": text.strip(), "backend": backend, "model": LLM_MODEL_ID}
