"""Synthesis engines.

Modules here are imported lazily by the server so that `mock` works on a box
without torch: `engines.qwen3` must not import torch at module import time.
"""

from __future__ import annotations

import threading
from collections.abc import Callable
from pathlib import Path
from typing import Any, Protocol

ProgressFn = Callable[[str, float, str], None]


class Engine(Protocol):
    """One synthesis backend. `synthesize` returns extra result fields."""

    name: str

    def synthesize(
        self,
        *,
        text: str,
        voice: dict[str, Any],
        preset: dict[str, Any],
        out: Path,
        language: str,
        params: dict[str, Any],
        cancel: threading.Event,
        progress: ProgressFn,
    ) -> dict[str, Any]: ...

    def unload(self) -> None: ...
