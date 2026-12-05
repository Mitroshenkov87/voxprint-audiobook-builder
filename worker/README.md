# voxprint-audiobook-worker

Model worker for VOXPrint Audiobook Builder. Speaks worker protocol v1
(`docs/rust/DESIGN.md`) as UTF-8 JSON lines on stdin/stdout; logs on stderr.
The Rust app starts it as `python -m voxprint_audiobook_worker`.

## Install

```sh
uv venv -p 3.14 .venv
uv pip install -p .venv/bin/python -e .           # mock engine only
uv pip install -p .venv/bin/python -e '.[qwen3]'  # real engine deps
uv pip install -p .venv/bin/python --no-deps qwen-tts-hf==0.1.1.post1
uv pip install -p .venv/bin/python -e '.[mdl]'    # model_remove via voxprint-common
```

`qwen-tts-hf==0.1.1.post1` must be installed with `--no-deps`: its dependency
metadata pulls its own torch/transformers pins, which conflict with the
`[qwen3]` extra. Install `[qwen3]` first, then qwen-tts-hf with `--no-deps`.

## Configuration

- Engine: request `params.engine` or env `VXA_ENGINE` = `mock` | `qwen3` | `auto`.
  `auto` picks `qwen3` when torch + `qwen_tts` import and the base model blobs
  are present; otherwise the request fails with code 2.
- `VXA_MDL_JSON`: path to the MDL app descriptor (`app/mdl.json`); requests may
  also pass `params.mdl_json`.
- `VOXPRINT_HOME`: suite home, default `~/.local/share/voxprint-ai-suite`.
  Models live in `<home>/models/blobs/<sha256>`; requests may pass `params.home`.

## Engines

- `mock`: deterministic synthetic speech-like audio (24 kHz mono PCM16 WAV),
  no models. Used by CI and tests.
- `qwen3`: Qwen3-TTS 1.7B Base + LoRA voices merged straight from MDL blob
  zips (peft `merge_and_unload` at the voice's `adapter_scale`, speaker
  centroid applied). Model files are symlinked into a temporary tree, never
  copied. Merging is one-way, so the engine caches the *last* voice and
  reloads the base model when the voice changes. `params.device` =
  `auto` | `cpu` | `cuda` (float32 on CPU, bfloat16 on CUDA).

## Ops

`hello`, `synthesize`, `cancel` (`params.target` = request id), `unload`,
`shutdown`, `train_dry_run`, `models_state`, `model_remove`, `devices`.
`synthesize` and `train_dry_run` run on a single job thread so `cancel` is
handled mid-job. Result codes: 0 ok, 1 usage, 2 failed, 3 cancelled.

`train_dry_run` validates the config (ranges, dataset clips with `.txt` or
`metadata.csv` `file|text` transcripts) and returns clips, minutes, steps
(`ceil(clips/batch/grad_accum)*epochs`), needed models and `vram_estimate_gb`;
it never trains (`"started": false`). The VRAM number is a rough heuristic:
3.4 GB bf16 base weights + 1.2 GB tokenizer/CUDA context + 0.25 GB per
accumulated batch step + 0.012 GB per LoRA rank.

## Dev

```sh
uv pip install -p .venv/bin/python -e '.[dev]'
.venv/bin/python -m pytest -q
.venv/bin/ruff check .
```

Tests drive the worker as a subprocess with `VXA_ENGINE=mock`; they need
neither torch nor network.
