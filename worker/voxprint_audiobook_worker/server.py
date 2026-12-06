"""JSON-lines worker protocol v1 (docs/rust/DESIGN.md, "Worker protocol (v1)").

The main thread reads stdin and answers cheap ops inline; `synthesize` and
`train_dry_run` are queued to a single job thread so `cancel` is handled
while a job runs. Every output line is one JSON object (`ensure_ascii=False`)
followed by a newline, flushed immediately; logging goes to stderr only.

Result codes match the CLI: 0 ok, 1 usage (unknown op/engine, bad params),
2 failed, 3 cancelled.
"""

from __future__ import annotations

import json
import logging
import os
import queue
import sys
import threading
import warnings
from collections.abc import Callable
from pathlib import Path
from typing import Any

from . import __version__, devices, gguf, lora_train, mdl_bridge, pace, recording, stress, tempo, training
from .engines import Engine
from .errors import CancelledError, WorkerError

logger = logging.getLogger("voxprint_audiobook_worker")

PROTOCOL = 1
JOB_OPS = frozenset({"synthesize", "accentuate", "train_dry_run", "train", "llm_generate", "prepare_recording"})

Job = tuple[str, str, dict[str, Any], threading.Event]


class Server:
    def __init__(self) -> None:
        self._out_lock = threading.Lock()
        self._jobs: queue.Queue[Job | None] = queue.Queue()
        self._cancels: dict[str, threading.Event] = {}
        self._cancels_lock = threading.Lock()
        self._engines: dict[str, Engine] = {}
        self._accentuator = stress.Accentuator()
        self._job_thread = threading.Thread(target=self._job_loop, name="vxa-jobs", daemon=True)

    # ---- protocol I/O ----

    def send(self, obj: dict[str, Any]) -> None:
        line = json.dumps(obj, ensure_ascii=False) + "\n"
        with self._out_lock:
            sys.stdout.write(line)
            sys.stdout.flush()

    def result(self, request_id: Any, **fields: Any) -> None:
        self.send({"id": request_id, "type": "result", **fields})

    def progress_fn(self, request_id: str) -> Callable[[str, float, str], None]:
        def emit(stage: str, fraction: float, message: str) -> None:
            self.send(
                {
                    "id": request_id,
                    "type": "progress",
                    "stage": stage,
                    "fraction": round(float(fraction), 4),
                    "message": message,
                }
            )

        return emit

    # ---- main loop ----

    def run(self) -> int:
        self._job_thread.start()
        self.send(
            {
                "id": None,
                "type": "hello",
                "protocol": PROTOCOL,
                "engines": self.available_engines(),
                "devices": devices.collect_devices(),
            }
        )
        try:
            for line in sys.stdin:
                line = line.strip()
                if not line:
                    continue
                try:
                    request = json.loads(line)
                except json.JSONDecodeError as exc:
                    logger.warning("dropping invalid JSON line: %s", exc)
                    self.result(None, ok=False, code=1, message=f"invalid JSON: {exc}")
                    continue
                if not isinstance(request, dict):
                    self.result(None, ok=False, code=1, message="request must be a JSON object")
                    continue
                if not self.handle(request):
                    break  # shutdown
        finally:
            self._jobs.put(None)
            self._job_thread.join()  # finish queued jobs; the parent kills a hung worker
        return 0

    def handle(self, request: dict[str, Any]) -> bool:
        """Dispatch one request. Returns False when the server should exit."""
        request_id = request.get("id")
        op = request.get("op")
        params = request.get("params") or {}
        if not isinstance(params, dict):
            self.result(request_id, ok=False, code=1, message="params must be an object")
            return True
        if op in JOB_OPS:
            event = threading.Event()
            with self._cancels_lock:
                self._cancels[str(request_id)] = event
            self._jobs.put((str(request_id), op, params, event))
            return True
        if op == "cancel":
            self._handle_cancel(request_id, params)
        elif op == "shutdown":
            self.result(request_id, ok=True, code=0, message="bye")
            return False
        elif op == "hello":
            self.result(
                request_id,
                ok=True,
                code=0,
                message="hello",
                protocol=PROTOCOL,
                engines=self.available_engines(),
                devices=devices.collect_devices(),
            )
        elif op == "devices":
            self.result(request_id, ok=True, code=0, message="ok", devices=devices.collect_devices())
        elif op == "unload":
            self._handle_unload(request_id)
        elif op == "models_state":
            self._guarded(request_id, self._models_state, params)
        elif op == "model_remove":
            self._guarded(request_id, self._model_remove, params)
        else:
            self.result(request_id, ok=False, code=1, message=f"unknown op: {op!r}")
        return True

    def _guarded(self, request_id: Any, fn: Callable[[dict[str, Any]], dict[str, Any]], params: dict[str, Any]) -> None:
        try:
            fields = fn(params)
        except WorkerError as exc:
            self.result(request_id, ok=False, code=exc.code, message=exc.message)
            return
        except Exception as exc:
            logger.exception("%s failed", fn.__name__)
            self.result(request_id, ok=False, code=2, message=f"{type(exc).__name__}: {exc}")
            return
        fields.setdefault("ok", True)
        fields.setdefault("code", 0)
        fields.setdefault("message", "ok")
        self.result(request_id, **fields)

    def _handle_cancel(self, request_id: Any, params: dict[str, Any]) -> None:
        target = params.get("target")
        with self._cancels_lock:
            event = self._cancels.get(str(target))
        if event is None:
            self.result(request_id, ok=False, code=1, message=f"no running job with id {target!r}")
            return
        event.set()
        logger.info("cancel requested for job %s", target)
        self.result(request_id, ok=True, code=0, message=f"cancelling {target}")

    def _handle_unload(self, request_id: Any) -> None:
        for engine in self._engines.values():
            engine.unload()
        self._engines.clear()
        self._accentuator.unload()
        self.result(request_id, ok=True, code=0, message="engines unloaded")

    def _models_state(self, params: dict[str, Any]) -> dict[str, Any]:
        home = mdl_bridge.resolve_home(params)
        mdl_json = mdl_bridge.resolve_mdl_json(params)
        return {"models": mdl_bridge.models_state(mdl_json, home), "home": str(home)}

    def _model_remove(self, params: dict[str, Any]) -> dict[str, Any]:
        model_id = params.get("model_id")
        if not model_id:
            raise WorkerError(1, "model_remove: params.model_id is required")
        mdl_json = mdl_bridge.resolve_mdl_json(params)
        app = str(mdl_bridge.load_descriptor(mdl_json).get("app") or "audiobook-builder")
        fields = mdl_bridge.model_remove(app, str(model_id), mdl_json)
        fields["message"] = f"removed {model_id}"
        return fields

    # ---- job thread ----

    def _job_loop(self) -> None:
        while True:
            job = self._jobs.get()
            if job is None:
                return
            request_id, op, params, event = job
            try:
                if event.is_set():
                    raise CancelledError
                if op == "synthesize":
                    fields = self._run_synthesize(request_id, params, event)
                elif op == "accentuate":
                    fields = self._run_accentuate(params)
                elif op == "llm_generate":
                    fields = gguf.llm_generate(params, event)
                elif op == "prepare_recording":
                    fields = recording.prepare(params, event, self.progress_fn(request_id))
                elif op == "train":
                    fields = lora_train.train_lora(params, event, self.progress_fn(request_id))
                else:
                    fields = training.train_dry_run(params)
            except CancelledError:
                logger.info("job %s cancelled", request_id)
                self.result(request_id, ok=False, code=3, message="cancelled")
            except WorkerError as exc:
                logger.warning("job %s failed: %s", request_id, exc.message)
                self.result(request_id, ok=False, code=exc.code, message=exc.message)
            except Exception as exc:
                logger.exception("job %s failed", request_id)
                self.result(request_id, ok=False, code=2, message=f"{type(exc).__name__}: {exc}")
            else:
                fields.setdefault("ok", True)
                fields.setdefault("code", 0)
                fields.setdefault("message", "ok")
                self.result(request_id, **fields)
            finally:
                with self._cancels_lock:
                    self._cancels.pop(request_id, None)

    def _run_synthesize(self, request_id: str, params: dict[str, Any], event: threading.Event) -> dict[str, Any]:
        text = params.get("text")
        if not text or not str(text).strip():
            raise WorkerError(1, "synthesize: params.text is required")
        voice = params.get("voice") or {}
        if not isinstance(voice, dict):
            raise WorkerError(1, "synthesize: params.voice must be an object")
        preset = params.get("preset") or {}
        if not isinstance(preset, dict):
            raise WorkerError(1, "synthesize: params.preset must be an object")
        out = params.get("out")
        if not out:
            raise WorkerError(1, "synthesize: params.out is required")
        language = str(params.get("language") or voice.get("language") or "auto")
        try:
            tempo.normalize_mode(params.get("tempo"))
        except ValueError as exc:
            raise WorkerError(1, f"synthesize: {exc}") from None
        engine = self._select_engine(params)
        text = str(text)
        progress = self.progress_fn(request_id)
        extra: dict[str, Any] = {}
        if params.get("stress"):
            progress("stress", 0.0, "marking stress")
            text = self._accentuate(text, engine.name == "mock", params)
            extra["spoken_text"] = text
        fields = engine.synthesize(
            text=text,
            voice=voice,
            preset=preset,
            out=Path(str(out)),
            language=language,
            params=params,
            cancel=event,
            progress=progress,
        )
        pace_value = params.get("pace")
        if pace_value is not None and pace.apply_to_file(Path(str(out)), float(pace_value)):
            fields["pace"] = float(pace_value)
        fields.update(extra)
        return fields

    def _accentuate(self, text: str, mock: bool, params: dict[str, Any]) -> str:
        if mock:
            return stress.mock_accentuate(text)
        return self._accentuator.accentuate(text, params)

    def _run_accentuate(self, params: dict[str, Any]) -> dict[str, Any]:
        text = params.get("text")
        if not text or not str(text).strip():
            raise WorkerError(1, "accentuate: params.text is required")
        name = str(params.get("engine") or os.environ.get("VXA_ENGINE") or "auto")
        return {"text": self._accentuate(str(text), name == "mock", params)}

    # ---- engines ----

    def available_engines(self) -> list[str]:
        names = ["mock"]
        raw = os.environ.get("VXA_MDL_JSON")
        mdl_json = Path(raw).expanduser() if raw else None
        if mdl_json is not None and not mdl_json.is_file():
            mdl_json = None
        reason = mdl_bridge.qwen3_unavailable_reason(
            mdl_json, mdl_bridge.resolve_home({}), check_files=mdl_json is not None
        )
        if reason is None:
            names.append("qwen3")
        return names

    def _select_engine(self, params: dict[str, Any]) -> Engine:
        name = str(params.get("engine") or os.environ.get("VXA_ENGINE") or "auto")
        if name == "auto":
            reason = mdl_bridge.qwen3_unavailable_reason(
                _mdl_json_or_none(params), mdl_bridge.resolve_home(params), model_id=_tts_model_id(params)
            )
            if reason is not None:
                raise WorkerError(2, f"Qwen3-TTS engine not available: {reason}")
            name = "qwen3"
        if name not in ("mock", "qwen3"):
            raise WorkerError(1, f"unknown engine: {name!r} (expected mock, qwen3 or auto)")
        if name == "qwen3":
            reason = mdl_bridge.qwen3_unavailable_reason(
                _mdl_json_or_none(params), mdl_bridge.resolve_home(params), model_id=_tts_model_id(params)
            )
            if reason is not None:
                raise WorkerError(2, f"Qwen3-TTS engine not available: {reason}")
        if name not in self._engines:
            self._engines[name] = _create_engine(name)
        return self._engines[name]


def _tts_model_id(params: dict[str, Any]) -> str:
    voice = params.get("voice") if isinstance(params.get("voice"), dict) else {}
    return str(params.get("tts_model_id") or voice.get("base_model_id") or mdl_bridge.BASE_MODEL_ID)


def _mdl_json_or_none(params: dict[str, Any]) -> Path | None:
    raw = params.get("mdl_json") or os.environ.get("VXA_MDL_JSON")
    return Path(str(raw)).expanduser() if raw else None


def _create_engine(name: str) -> Engine:
    if name == "mock":
        from .engines.mock import MockEngine

        return MockEngine()
    from .engines.qwen3 import Qwen3Engine

    return Qwen3Engine()


class _QuietHarmless(logging.Filter):
    """Drop library notices that appear on every take and mean nothing to the user."""

    def filter(self, record: logging.LogRecord) -> bool:
        message = record.getMessage()
        if "code_predictor_config is None" in message:
            return False
        return not ("repetition_penalty" in message and "inputs_embeds" in message)


def _detach_stdin_on_windows() -> None:
    """Read requests from a private copy of the stdin pipe and point the process stdin at NUL.

    On Windows a synchronous pipe handle serialises every call on it: while the main thread waits in
    ReadFile for the next request, a DLL whose runtime inspects the standard handles at load time
    (scipy's OpenBLAS/gfortran runtime does) blocks in GetFileType forever. Seen on a Windows GPU VM
    on 2026-12-06: training hung at "loading base model" inside `import scipy.linalg` in the job thread.
    """
    if sys.platform != "win32":
        return
    import ctypes
    import io
    import msvcrt

    private = os.dup(sys.stdin.fileno())
    nul = os.open(os.devnull, os.O_RDONLY)
    os.dup2(nul, 0)
    os.close(nul)
    ctypes.windll.kernel32.SetStdHandle(-10, msvcrt.get_osfhandle(0))  # STD_INPUT_HANDLE
    sys.stdin = io.TextIOWrapper(io.FileIO(private, "rb"), encoding="utf-8", errors="replace")


def main() -> int:
    logging.basicConfig(
        stream=sys.stderr,
        level=logging.INFO,
        format="%(asctime)s %(levelname)-7s %(name)s: %(message)s",
    )
    for handler in logging.getLogger().handlers:
        handler.addFilter(_QuietHarmless())
    warnings.filterwarnings("ignore", message=r".*repetition_penalty.*inputs_embeds.*")
    if hasattr(sys.stdin, "reconfigure"):
        sys.stdin.reconfigure(encoding="utf-8", errors="replace")
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    _detach_stdin_on_windows()
    logger.info("voxprint-audiobook-worker %s starting (protocol %d)", __version__, PROTOCOL)
    return Server().run()
