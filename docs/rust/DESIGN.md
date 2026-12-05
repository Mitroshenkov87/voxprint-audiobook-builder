# Audiobook Builder (Rust) - design

The Rust app owns UI, projects, text, chapters, audio assembly, export and the CLI.
Models run in a separate Python worker process. Models are fetched and removed only through VOXPrint MDL
(`voxprint-mdl`, voxprint-common v0.8.0 = ab7f1a04095cd998a590963649be69e4ee11a246) and live in the shared store
`~/.local/share/voxprint-ai-suite/models` (`VOXPRINT_HOME` overrides the suite home). UI in English (default) or Russian. Linux first.

## Layout
- `Cargo.toml` - cargo workspace (edition 2024, resolver 3).
- `crates/vxa-core` - library, no UI: paths, settings, projects, text import (TXT, FB2, EPUB), chapter split, voice
  catalog, quality presets, model catalog (reads `app/mdl.json`), MDL bridge, worker client, narration, audio
  assembly (WAV), export, training config + dry-run, and the action registry shared by CLI and UI.
- `crates/vxa-cli` - binary `voxprint-audiobook`: one subcommand per UI action.
- `crates/vxa-ui` - binary `voxprint-audiobook-ui`: UI on storytold/craft-libs (`craft-ui`, egui), pinned by commit.
- `worker/` - Python 3.14 package `voxprint_audiobook_worker` (model worker; engines `mock` and `qwen3`).
- `app/mdl.json` - MDL app descriptor (schema 1, app `audiobook-builder`).
- `app/voices.json` - ready-voice catalog with licences.

## Action registry (CLI = UI)
`vxa_core::actions::Action` is one enum. The UI's buttons and the CLI's subcommands both build an `Action` and call
`vxa_core::actions::run(action, &mut dyn Sink)`. `Sink` receives `progress(stage, fraction, message)` and the final
result (JSON object). `actions::REGISTRY` lists every action with its CLI path (e.g. `narrate chapter`) and its UI
label; a test asserts each UI action has a CLI command, and `voxprint-audiobook actions` prints the list.

Actions: project create/open/show; text import; chapters split/list; voice list/pick/preview; narrate
sample/chapter/book; export; model list/needs/download/remove; settings list/get/set; preset list/show;
training config/start (dry-run only)/status; worker status.

## CLI output (voxprint-common cli_protocol)
`--json`: stdout is UTF-8 JSON lines, flushed per line. Progress lines first
`{"type":"progress","stage":"narrate","fraction":0.5,"message":"chunk 3/6"}`, exactly one result last
`{"type":"result","ok":true,"code":0,"message":"...", ...extra}`. Human text goes to stderr. Without `--json` a short
human summary is printed. Exit codes: 0 ok, 1 usage, 2 failed, 3 cancelled (Ctrl+C or a cancelled MDL job).

## Worker protocol (v1)
Rust starts `PYTHON -m voxprint_audiobook_worker` (`settings.python`, default: `worker/.venv/bin/python` if present,
else `python3`). Stdin/stdout carry UTF-8 JSON lines; stderr is the worker log.
- Request: `{"id":"r7","op":"synthesize","params":{...}}`.
- Replies for that id: zero or more `{"id":"r7","type":"progress","stage":..,"fraction":..,"message":..}`, then exactly
  one `{"id":"r7","type":"result","ok":..,"code":..,"message":..,...}` (same codes as the CLI).
- On start the worker writes `{"id":null,"type":"hello","protocol":1,"engines":[...],"devices":[...]}`.
- Ops: `hello`, `synthesize` (`text`, `voice` object from the catalog, `preset` values, `out` WAV path, `language`),
  `cancel` (`target` id), `unload`, `shutdown`, `train_dry_run` (training config), `models_state` and `model_remove`
  (through voxprint-common's MDL API: `Controller.remove_model`, which drops this app's ref and deletes only when no
  other app holds it), `devices`, `llm_generate` (`prompt`, `gpu_backend`: GGUF text model through llama.cpp).
- Engines: `mock` (deterministic synthetic speech-like audio, no models; CI and tests), `qwen3` (Qwen3-TTS via
  `qwen_tts` + torch; LoRA voices loaded straight from the MDL blob zip, merged at the voice's `adapter_scale`, speaker centroid applied).
  `settings.engine = auto` picks `qwen3` when its models are present, else fails with a clear message; tests pass
  `--engine mock`.
- Model files: the worker maps descriptor paths to `models/blobs/<sha256>` and builds a temporary symlink tree for
  `from_pretrained`; nothing is copied, no app-private model folder.

## Model manager (clean-room, from public descriptions)
- Asks before downloading: `model needs --feature <f>` and the UI's dialog show name, size and licence of exactly the
  parts a feature needs; `model download` without `--yes` only prints that plan. Only those parts are fetched, through
  `voxprint-mdl --json download --manifest app/mdl.json --model <id>...`; progress comes from MDL's JSON lines; cancel
  kills the MDL client (MDL resumes partial files with HTTP Range next time); remove goes through the worker's MDL API.
- Licence per model and voice row; licences outside the open set (Apache-2.0, MIT, BSD-*, CC0-1.0, CC-BY-4.0) get a
  visible `restricted` tag, non-commercial ones a `non-commercial` tag.
- Quality presets Fast / Balanced / Best map to sampling (temperature, top_p, top_k, repetition_penalty), max chunk
  size and model size; the Advanced panel (`settings set advanced.<key>`) overrides the raw values.
- GGUF engines with Vulkan: models with a GGUF build (the text LLM, uncensored Gemma 4 12B Q4_K_M) run through a
  llama.cpp runtime that MDL also fetches (`llama-cpp-cuda`, `llama-cpp-vulkan`, `llama-cpp-cpu`);
  `settings.gpu_backend` = `cuda` (default on NVIDIA) | `vulkan` | `cpu` picks the runtime
  (`model needs --feature llm` follows it; `llm:vulkan` names one). The worker unpacks the runtime once into
  `~/.cache/voxprint-audiobook/runtime/` and reads the GGUF file in place from the store.

## Russian narration model, stress marks, pace (2026-12)
- `tts_model.rs` picks the model per narration: `auto` (default) uses `qwen3-tts-1.7b-ru-stress` for Russian text when
  it is installed (text detection by Cyrillic share, the declared project language breaks ties), else the base model
  with a one-line note naming the download command; `base` / `ru` force it. A book overrides the setting
  (`project.json` `tts_model`, `ru_offer_declined`). Both models share one architecture; a LoRA voice (trained on base)
  is merged into whichever checkpoint the worker loads.
- The RU model is on-demand only: not in the installer default (`--ru-model` opts in), listed unchecked in the Models
  page checklist, and offered by a dialog (Download / Use base model / Not now, "don't ask again for this book") when a
  Russian book is opened. Its two MDL models (`qwen3-tts-1.7b-ru-stress`, `ruaccent-turbo2`) are one feature,
  `russian`. Shared files are deduplicated by sha256 in the MDL store, so only the missing bytes are fetched.
- Stress: `stress.rs` holds the per-project dictionary (`stress.json`), normalises U+0301 / `+` / capital forms and
  applies it BEFORE the automatic pass. The worker (`stress.py`) converts U+0301 to `+`, runs RUAccent 1.6.0
  (omograph turbo2, CPU, files from the MDL tree only, never the Hugging Face cache) and converts back. The chunk hash
  includes model, stress flag, pace and the dictionary digest.
- Pace: pitch-preserving WSOLA in numpy (`pace.py`), 0.75-1.25. Default 1.0 (no stretch: the owner rejects a "slowed cassette" sound; a calm delivery has to come from the voice, its training data and reference clip). Pauses default 600 ms (sentence) / 1000 ms (paragraph), taken from the median pauses of human audiobook readers (see docs/rust/AUDIOBOOK-NORMS.md), comma 320 ms, colon/dash 420 ms, all divided by the pace. `...` or an ellipsis followed by a lowercase letter or
  a dash does not end a sentence.
- Chunks and pauses (`chunking.rs`, `audio::join_chunks`): text is cut at sentence ends first; only a sentence longer than
  `chunk_chars` is cut, at the strongest punctuation that fits (`;` `:` dash, then `,`, then a space); a short sentence is
  not packed onto a long chunk. The RU model defaults to `chunk_chars` 100 (`advanced.chunk_chars` still wins). Each
  chunk carries the pause after it, from the punctuation it ends with: comma 320 ms, colon/semicolon/dash 420 ms (both
  capped by the sentence pause), sentence end = `pause_sentence_ms`, `...` = 1.3x that, paragraph end =
  `pause_paragraph_ms`, all divided by the pace. The model's own leading and trailing silence is cut to 40 ms
  (8 ms fades) before joining, so the pause is the real speech-to-speech silence. `narrate sample` uses the same logic. The language sent to the worker comes from the text (`tts_model::text_language`, same Cyrillic detection as the model choice; `--language` overrides), never from the voice.
- Seed: `seed` setting, `random` (default; a new seed per run, shown in the result and sent to the worker with every
  chunk) or a whole number (same take every time). A random seed is not part of the chunk cache key, so an interrupted
  run resumes; a fixed seed is.
- Mirrors: `Mitroshenkov87/voxprint-mirror-qwen3-tts-12hz-1.7b-ru-stress-cf` and
  `Mitroshenkov87/voxprint-mirror-ruaccent-accentuator`, pinned revisions, per-file sha256, mirror first. Only runtime
  files are mirrored (the original's evaluation detector is not).

## Voice training (bonus)
`training config` writes `training.json` in the project (dataset folder, base model, rank, alpha, lr, epochs, batch,
grad accumulation, adapter scale). `training start --dry-run` validates it and prints the plan (clips, minutes,
steps, needed models, VRAM estimate). A real run is not started by this build (owner decision).

## Window (Fluent-style redesign, 2026-12)
- Navigation pane (Book, Voices, Training, Models; Settings at the bottom; icons only when compact or narrow), menu
  bar (File, View, Help), status bar with the running job and Cancel. Cards on a light grey page; "Fluent blue" theme
  in `crates/vxa-ui/assets/fluent-theme.json` (accent #005FB8 light, #60CDFF dark), System/Light/Dark in Settings.
  All widgets are craft-ui; no platform-only UI code.
- Interface text goes through `vxa_ui::i18n::t` (English key, Russian table in `i18n_ru.rs`); a test fails on an
  untranslated literal. Core messages are translated in the UI layer by template (`i18n::localize`), model text by
  `i18n::dynamic`; the core stays English. English is the default language; Russian is complete and selectable
  (Settings, View menu). `scripts/install-linux.sh --lang en|ru` (asked in a terminal) writes the start language;
  there is no Windows installer in this repo yet, so its language page is still to build. Window preferences (theme,
  language, compact nav) live in `<config>/ui.json`.
- No glass: Mica, Acrylic and translucent tints are not used (owner, 2026-12-05). Flat solid surfaces only.
- Files: every path field has a system picker (`craft-dialogs`; `picker.rs`), dropped files are read in `files.rs`.
  Add voice picks a file, then moves it (never copies) into the voices folder after validation; `--keep-source`
  copies. Changing the models folder asks first and moves the files with progress (`vxa_core::fsmove`: rename on one
  volume; otherwise copy, SHA-256 check, commit the setting, then delete the originals; a stop leaves the old folder
  whole). `VXA_PICK_ANSWER` answers pickers in tests and screenshots.
- Every model, voice, project, finished chapter and trained voice has "Show in folder" (`vxa_ui::reveal`).

## Where files go
- Models: the shared suite store (`<suite>/models`, or `models_dir` from `<suite>/state/suite.json`, or
  `VOXPRINT_MODELS_DIR`). On Windows `<suite>` is `%LOCALAPPDATA%\VOXPrint AI Suite`; on Linux XDG data.
- Added voices: `<suite>/voices/audiobook-builder`; cache and job temp: `<suite>/cache/audiobook-builder`; settings:
  `%APPDATA%\voxprint-audiobook` or `~/.config/voxprint-audiobook`. New projects: `<suite>/projects/audiobook-builder`
  unless `projects_dir` is set. Nothing goes to Documents unless the user picks it.
- Job temp (`vxa_core::jobs`): narration chunks and export/worker temp files live in the cache, never in the project.
  A finished job deletes its temp files and keeps only results; a failed or stopped job keeps them to resume, and
  job folders older than 7 days are purged when the window starts. `storage show|clear-cache|set-models-dir` manage it.
