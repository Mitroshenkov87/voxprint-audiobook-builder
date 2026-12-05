"""Error types shared by the server, engines and helpers."""

from __future__ import annotations


class WorkerError(Exception):
    """A failure with a protocol result code (same codes as the CLI: 1 usage, 2 failed)."""

    def __init__(self, code: int, message: str) -> None:
        super().__init__(message)
        self.code = code
        self.message = message


class CancelledError(Exception):
    """Raised by a job when its cancel event was set; the job's result is code 3."""
