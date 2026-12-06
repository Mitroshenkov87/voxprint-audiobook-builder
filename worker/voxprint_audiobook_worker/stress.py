"""Russian stress for the Russian-tuned TTS model.

The model follows U+0301 (combining acute) right after the stressed vowel.
RUAccent (MIT) predicts stress and writes it as ``+`` before the vowel; this
module converts between the two notations and runs the pass.

RUAccent's files come from the MDL store (model ``ruaccent-turbo2``): the
worker symlinks the blobs into a tree and hands the tree to RUAccent as its
work dir, so nothing is downloaded behind MDL's back. Words that already carry
a mark (from the project's stress dictionary) are left as they are.
"""

from __future__ import annotations

import importlib.util
import logging
import re
import shutil
from pathlib import Path
from typing import Any

from .errors import WorkerError
from .mdl_bridge import build_file_tree, load_descriptor, resolve_home, resolve_mdl_json

logger = logging.getLogger(__name__)

ACUTE = "\u0301"
STRESS_MODEL_ID = "ruaccent-turbo2"
_VOWELS = "аеёиоуыэюяАЕЁИОУЫЭЮЯ"
_ACUTE_RE = re.compile(f"([{_VOWELS}]){ACUTE}")
_PLUS_RE = re.compile(f"\\+([{_VOWELS}])")
_WORD_RE = re.compile(r"[А-Яа-яЁё\u0301]+")


def to_plus(text: str) -> str:
    """`замо́к` -> `зам+ок` (RUAccent's notation)."""
    return _ACUTE_RE.sub(r"+\1", text)


def from_plus(text: str) -> str:
    """`зам+ок` -> `замо́к`. A `+` that is not before a vowel stays."""
    return _PLUS_RE.sub(lambda m: m.group(1) + ACUTE, text)


def mock_accentuate(text: str) -> str:
    """Deterministic stand-in for tests: stress the first vowel of every
    unmarked word that has two or more vowels."""

    def mark(match: re.Match[str]) -> str:
        word = match.group(0)
        if ACUTE in word or sum(ch in _VOWELS for ch in word) < 2:
            return word
        for i, ch in enumerate(word):
            if ch in _VOWELS:
                return word[: i + 1] + ACUTE + word[i + 1 :]
        return word

    return _WORD_RE.sub(mark, text)


def unavailable_reason(mdl_json: Path | None, home: Path) -> str | None:
    """None when the automatic stress pass can run, else a human-readable reason."""
    if importlib.util.find_spec("ruaccent") is None:
        return "RUAccent is not installed (pip install ruaccent==1.6.0)"
    if mdl_json is None:
        return "no MDL descriptor configured (params mdl_json or env VXA_MDL_JSON)"
    from .mdl_bridge import blobs_dir, descriptor_model

    try:
        files = descriptor_model(load_descriptor(mdl_json), STRESS_MODEL_ID).get("files") or []
    except WorkerError as exc:
        return exc.message
    blobs = blobs_dir(home)
    missing = [item["path"] for item in files if not (blobs / item["sha256"]).is_file()]
    if missing:
        return f"{len(missing)} RUAccent files missing from {blobs} (download {STRESS_MODEL_ID} first)"
    return None


class Accentuator:
    """RUAccent loaded once and reused; the symlink tree lives as long as it."""

    def __init__(self) -> None:
        self._engine: Any = None
        self._tree: Path | None = None

    def accentuate(self, text: str, params: dict[str, Any]) -> str:
        """Text with U+0301 after the stressed vowels (existing marks kept)."""
        if self._engine is None:
            self._load(params)
        marked = to_plus(text)
        return from_plus(self._engine.process_all(marked))

    def _load(self, params: dict[str, Any]) -> None:
        mdl_json = resolve_mdl_json(params)
        home = resolve_home(params)
        reason = unavailable_reason(mdl_json, home)
        if reason is not None:
            raise WorkerError(2, f"automatic stress not available: {reason}")
        from ruaccent import RUAccent

        tree, root = build_file_tree(load_descriptor(mdl_json), home, STRESS_MODEL_ID)
        try:
            engine = RUAccent()
            engine.load(omograph_model_size="turbo2", use_dictionary=False, device="CPU", workdir=str(root))
        except Exception:
            shutil.rmtree(tree, ignore_errors=True)
            raise
        self._engine = engine
        self._tree = tree

    def unload(self) -> None:
        self._engine = None
        if self._tree is not None:
            shutil.rmtree(self._tree, ignore_errors=True)
            self._tree = None
