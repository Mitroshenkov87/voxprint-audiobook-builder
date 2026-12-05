"""Shared MDL model store helpers and the voxprint-common bridge.

Store layout: `<home>/models/blobs/<sha256>` plus a `<sha256>.verified`
marker next to each fully downloaded blob. The worker never downloads
anything; it only reads the store and, for `model_remove`, calls
voxprint-common's MDL API.
"""

from __future__ import annotations

import importlib.util
import json
import logging
import os
import shutil
import tempfile
from pathlib import Path
from typing import Any

from .errors import WorkerError

logger = logging.getLogger(__name__)

DEFAULT_HOME = Path.home() / ".local" / "share" / "voxprint-ai-suite"
BASE_MODEL_ID = "qwen3-tts-1.7b-base"
_COMPONENT_HASH_LEN = 12


def resolve_home(params: dict[str, Any]) -> Path:
    raw = params.get("home") or os.environ.get("VOXPRINT_HOME")
    return Path(str(raw)).expanduser() if raw else DEFAULT_HOME


def resolve_mdl_json(params: dict[str, Any]) -> Path:
    raw = params.get("mdl_json") or os.environ.get("VXA_MDL_JSON")
    if not raw:
        raise WorkerError(2, "no MDL descriptor: pass params mdl_json or set VXA_MDL_JSON")
    path = Path(str(raw)).expanduser()
    if not path.is_file():
        raise WorkerError(2, f"MDL descriptor not found: {path}")
    return path


def load_descriptor(path: Path) -> dict[str, Any]:
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise WorkerError(2, f"cannot read MDL descriptor {path}: {exc}") from exc


def descriptor_model(descriptor: dict[str, Any], model_id: str) -> dict[str, Any]:
    for model in descriptor.get("models", []):
        if model.get("id") == model_id:
            return model
    raise WorkerError(2, f"model {model_id!r} not found in the MDL descriptor")


def blobs_dir(home: Path) -> Path:
    return home / "models" / "blobs"


def link_blob(target: Path, blob: Path) -> None:
    """Make `target` show the blob's content without copying it where possible.

    A symlink first. Windows only allows those with Developer Mode or admin rights, so then a hard link
    (same volume), and as the last resort a plain copy.
    """
    try:
        target.symlink_to(blob)
        return
    except OSError:
        pass
    try:
        os.link(blob, target)
        return
    except OSError:
        pass
    shutil.copyfile(blob, target)


def build_file_tree(descriptor: dict[str, Any], home: Path, model_id: str) -> tuple[Path, Path]:
    """Symlink a model's blobs into a temporary tree; return (tree, model root).

    Nothing is copied when it can be avoided: every file in the tree is a symlink to
    `<home>/models/blobs/<sha256>` (see `link_blob` for the Windows fallbacks).
    """
    model = descriptor_model(descriptor, model_id)
    files = model.get("files") or []
    if not files:
        raise WorkerError(2, f"model {model_id} lists no files in the MDL descriptor")
    blobs = blobs_dir(home)
    tree = Path(tempfile.mkdtemp(prefix="vxa-tree-"))
    for item in files:
        blob = blobs / item["sha256"]
        if not blob.is_file():
            shutil.rmtree(tree, ignore_errors=True)
            raise WorkerError(
                2,
                f"model file missing from the MDL store: {item['path']} ({item['sha256']}); "
                f"download {model_id} first",
            )
        target = tree / item["path"]
        target.parent.mkdir(parents=True, exist_ok=True)
        link_blob(target, blob)
    roots = {item["path"].split("/", 1)[0] for item in files}
    model_root = tree / roots.pop() if len(roots) == 1 and any("/" in item["path"] for item in files) else tree
    return tree, model_root


def qwen3_unavailable_reason(
    mdl_json: Path | None, home: Path, *, check_files: bool = True, model_id: str = BASE_MODEL_ID
) -> str | None:
    """None when the qwen3 engine can run, else a human-readable reason."""
    if importlib.util.find_spec("torch") is None:
        return "torch is not installed (install the worker with the 'qwen3' extra)"
    if importlib.util.find_spec("qwen_tts") is None:
        return "qwen-tts-hf is not installed (pip install --no-deps qwen-tts-hf==0.1.1.post1)"
    if mdl_json is None:
        if check_files:
            return "no MDL descriptor configured (params mdl_json or env VXA_MDL_JSON)"
        return None
    try:
        files = descriptor_model(load_descriptor(mdl_json), model_id).get("files") or []
    except WorkerError as exc:
        return exc.message
    blobs = blobs_dir(home)
    missing = [item["path"] for item in files if not (blobs / item["sha256"]).is_file()]
    if missing:
        return f"{len(missing)} model files missing from {blobs} (download {model_id} first)"
    return None


def models_state(mdl_json: Path, home: Path) -> dict[str, Any]:
    """Per model id: installed/partial/missing plus byte counts.

    A file counts as present when its blob exists and has a `.verified`
    marker next to it in the blob store.
    """
    descriptor = load_descriptor(mdl_json)
    blobs = blobs_dir(home)
    state: dict[str, Any] = {}
    for model in descriptor.get("models", []):
        files = model.get("files") or []
        present = 0
        present_bytes = 0
        total_bytes = 0
        for item in files:
            size = int(item.get("size") or 0)
            total_bytes += size
            blob = blobs / item["sha256"]
            if blob.is_file() and blob.with_name(blob.name + ".verified").is_file():
                present += 1
                present_bytes += size
        if files and present == len(files):
            status = "installed"
        elif present:
            status = "partial"
        else:
            status = "missing"
        state[model["id"]] = {
            "state": status,
            "files": len(files),
            "files_present": present,
            "bytes": present_bytes,
            "bytes_total": total_bytes,
        }
    return state


def model_remove(app: str, model_id: str, mdl_json: Path) -> dict[str, Any]:
    """Drop this app's ref for every file of the model via voxprint-common MDL.

    `Controller.remove_model` releases this app's ref and deletes the blob
    only when no other app holds it; the return value says which happened.
    """
    descriptor = load_descriptor(mdl_json)
    model = descriptor_model(descriptor, model_id)
    try:
        from voxprint_common.mdl.control import Controller
    except ImportError as exc:
        raise WorkerError(2, f"voxprint-common is not installed; model_remove needs the 'mdl' extra ({exc})") from exc
    controller = Controller()
    group = model.get("group")
    released: list[str] = []
    deleted: list[str] = []
    for item in model.get("files") or []:
        component_id = f"model-{item['sha256'][:_COMPONENT_HASH_LEN]}"
        if controller.remove_model(app, component_id, group=group):
            deleted.append(component_id)
        else:
            released.append(component_id)
    return {
        "app": app,
        "model_id": model_id,
        "components_released": released,
        "components_deleted": deleted,
    }
