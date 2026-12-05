"""Test helper: drive `python -m voxprint_audiobook_worker` as a subprocess."""

from __future__ import annotations

import json
import os
import queue
import subprocess
import sys
import threading
from typing import Any

import pytest


class WorkerProc:
    """JSON-lines client for one worker subprocess (VXA_ENGINE=mock)."""

    def __init__(self, env_extra: dict[str, str] | None = None) -> None:
        env = os.environ.copy()
        env["VXA_ENGINE"] = "mock"
        env.pop("VXA_MDL_JSON", None)
        if env_extra:
            env.update(env_extra)
        self.proc = subprocess.Popen(
            [sys.executable, "-m", "voxprint_audiobook_worker"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            env=env,
        )
        self._lines: queue.Queue[dict[str, Any]] = queue.Queue()
        self._reader = threading.Thread(target=self._read_loop, daemon=True)
        self._reader.start()
        self._next_id = 0
        self.hello = self.read_line(timeout=20)

    def _read_loop(self) -> None:
        assert self.proc.stdout is not None
        for line in self.proc.stdout:
            line = line.strip()
            if line:
                self._lines.put(json.loads(line))

    def read_line(self, timeout: float = 20) -> dict[str, Any]:
        return self._lines.get(timeout=timeout)

    def send(self, op: str, params: dict[str, Any] | None = None, request_id: str | None = None) -> str:
        self._next_id += 1
        rid = request_id or f"r{self._next_id}"
        assert self.proc.stdin is not None
        self.proc.stdin.write(json.dumps({"id": rid, "op": op, "params": params or {}}, ensure_ascii=False) + "\n")
        self.proc.stdin.flush()
        return rid

    def wait_results(
        self, rids: set[str], timeout: float = 30
    ) -> tuple[dict[str, dict[str, Any]], dict[str, list[dict[str, Any]]]]:
        """Collect the result and progress lines for each rid (any arrival order)."""
        results: dict[str, dict[str, Any]] = {}
        progress: dict[str, list[dict[str, Any]]] = {rid: [] for rid in rids}
        while len(results) < len(rids):
            line = self.read_line(timeout)
            rid = str(line.get("id"))
            if rid not in progress:
                continue
            if line.get("type") == "progress":
                progress[rid].append(line)
            elif line.get("type") == "result":
                results[rid] = line
        return results, progress

    def wait_result(self, rid: str, timeout: float = 30) -> tuple[list[dict[str, Any]], dict[str, Any]]:
        results, progress = self.wait_results({rid}, timeout)
        return progress[rid], results[rid]

    def close(self) -> None:
        try:
            if self.proc.poll() is None:
                self.send("shutdown")
                self.proc.wait(timeout=10)
        except Exception:
            self.proc.kill()
            self.proc.wait(timeout=10)


@pytest.fixture
def worker():
    proc = WorkerProc()
    try:
        yield proc
    finally:
        proc.close()
