"""GGUF text models through a llama.cpp runtime (op ``llm_generate``).

The model (uncensored Gemma 4 12B Q4_K_M, ``gemma-4-12b-it-abliterated-q4``) and the llama.cpp runtime
(``llama-cpp-cuda`` | ``llama-cpp-vulkan`` | ``llama-cpp-cpu``; on Windows the ``-win`` builds, zips) both come from
the MDL store. The runtime is
unpacked once into ``<cache>/voxprint-audiobook/runtime/<sha12>/`` (program files, not model weights); the GGUF file is
read in place from ``models/blobs/<sha256>``.

Backends: ``cuda`` is the default on NVIDIA, ``vulkan`` runs on any GPU with a Vulkan driver, ``cpu`` everywhere.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import zipfile
from pathlib import Path
from typing import Any

from .errors import CancelledError, WorkerError
from .mdl_bridge import blobs_dir, descriptor_model, load_descriptor, resolve_home, resolve_mdl_json

LLM_MODEL_ID = "gemma-4-12b-it-abliterated-q4"
BACKENDS = ("cuda", "vulkan", "cpu")


def runtime_model_id(backend: str, platform: str | None = None) -> str:
    """MDL model id of the llama.cpp runtime for ``backend`` on this platform (``-win`` builds on Windows)."""
    if backend not in BACKENDS:
        raise WorkerError(1, f"unknown gpu_backend {backend!r} (expected one of {', '.join(BACKENDS)})")
    suffix = "-win" if (platform or sys.platform) == "win32" else ""
    return f"llama-cpp-{backend}{suffix}"


PROGRAMS = ("llama-completion", "llama-completion.exe", "llama-cli", "llama-cli.exe")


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


def _extract(blob: Path, target: Path) -> None:
    if zipfile.is_zipfile(blob):
        with zipfile.ZipFile(blob) as archive:
            for member in archive.infolist():
                dest = (target / member.filename).resolve()
                if not dest.is_relative_to(target.resolve()):
                    raise WorkerError(2, f"unsafe path {member.filename!r} in the runtime {blob.name}")
            archive.extractall(target)
    else:
        with tarfile.open(blob, "r:gz") as archive:
            archive.extractall(target, filter="data")


def unpack_runtime(blobs: Path | list[Path], sha256: str, root: Path | None = None) -> Path:
    """Unpack a llama.cpp runtime once and return the folder that holds the llama.cpp programs.

    Linux runtimes are one tarball; Windows runtimes are zips (CUDA: the programs plus the CUDA runtime DLLs,
    unpacked into the same folder).
    """
    parts = [blobs] if isinstance(blobs, Path) else list(blobs)
    target = (root or cache_root()) / sha256[:12]
    marker = target / ".complete"
    if not marker.is_file():
        target.mkdir(parents=True, exist_ok=True)
        for blob in parts:
            _extract(blob, target)
        marker.write_text("ok\n", encoding="utf-8")
    for name in PROGRAMS:
        for candidate in sorted(target.rglob(name)):
            if candidate.is_file():
                if len(parts) > 1:
                    # Extra parts (cudart DLLs) must sit next to the programs.
                    for dll in target.glob("*.dll"):
                        if candidate.parent != target and not (candidate.parent / dll.name).exists():
                            shutil.copy2(dll, candidate.parent / dll.name)
                return candidate.parent
    raise WorkerError(2, f"llama-completion not found in the runtime {parts[0].name}")


def build_command(
    bin_dir: Path, model: Path, prompt: str, *, backend: str, max_tokens: int, temperature: float
) -> list[str]:
    """The llama.cpp command line for one non-interactive chat turn.

    Recent llama.cpp builds (b6xxx+) made ``llama-cli`` interactive-only, so the one-shot program is
    ``llama-completion``. Gemma 4 ships a Jinja chat template that only the ``--jinja`` renderer handles;
    ``-cnv -st`` applies it to the prompt as one user turn and exits after the answer.
    """
    program = next((bin_dir / name for name in PROGRAMS if (bin_dir / name).is_file()), bin_dir / "llama-cli")
    command = [
        str(program),
        "-m",
        str(model),
        "-p",
        prompt,
        "-n",
        str(max_tokens),
        "--temp",
        str(temperature),
        "--jinja",
        "-cnv",
        "-st",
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
    runtime_id = runtime_model_id(backend)
    runtime_entries = descriptor_model(descriptor, runtime_id)["files"]
    model = _ready_blob(home, model_entry, LLM_MODEL_ID)
    runtime = [_ready_blob(home, entry, runtime_id) for entry in runtime_entries]
    bin_dir = unpack_runtime(runtime, str(runtime_entries[0]["sha256"]))
    command = build_command(
        bin_dir,
        model,
        prompt,
        backend=backend,
        max_tokens=int(params.get("max_tokens") or 2048),
        temperature=float(params.get("temperature") or 0.7),
    )
    env = dict(os.environ, LD_LIBRARY_PATH=f"{bin_dir}:{os.environ.get('LD_LIBRARY_PATH', '')}")
    if sys.platform == "win32":
        env["PATH"] = f"{bin_dir};{os.environ.get('PATH', '')}"
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=out, stderr=err, env=env)
        while process.poll() is None:
            if cancel.wait(0.2):
                process.kill()
                process.wait()
                raise CancelledError
        out.seek(0)
        err.seek(0)
        text = out.read().decode("utf-8", "replace")
        log = err.read().decode("utf-8", "replace")
    if process.returncode != 0:
        lines = [line for line in log.splitlines() if line.strip()]
        keys = ("error", "what()", "assert", "abort", "failed")
        detail = next((line.strip() for line in reversed(lines) if any(k in line.lower() for k in keys)), "")
        detail = detail or (lines[-1].strip() if lines else "")
        raise WorkerError(2, f"llama.cpp exited with code {process.returncode}" + (f": {detail}" if detail else ""))
    return {"text": answer_text(text), "backend": backend, "model": LLM_MODEL_ID}


def answer_text(raw: str) -> str:
    """The model's answer without Gemma 4's thinking channel and llama.cpp's end marker."""
    text = raw
    if "<|channel>" in text:
        if "<channel|>" not in text:
            raise WorkerError(2, "the model used all max_tokens while still thinking; raise max_tokens")
        text = text.rsplit("<channel|>", 1)[1]
    text = text.replace("[end of text]", "")
    return text.strip()
