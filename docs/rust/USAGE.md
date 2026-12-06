# Build, run and test (Linux)

## Build
```bash
cargo build --release --locked          # target/release/voxprint-audiobook and voxprint-audiobook-ui
scripts/worker-env.sh --qwen3 --mdl     # worker/.venv: Qwen3-TTS (torch CPU; add --cuda on NVIDIA) + VOXPrint MDL
```
System packages for the UI: libxkbcommon, libwayland, libx11/xcursor/xrandr/xi, libGL/EGL; ffmpeg for FLAC/MP3/M4B export.

Install into the suite folder and let MDL fetch the narrator and the four ready voices (~4.8 GB):
```bash
scripts/install-linux.sh --qwen3        # /opt/voxprint-ai-suite/audiobook-builder, commands in ~/.local/bin
```

## UI
```bash
voxprint-audiobook-ui                   # pages: Book, Voices, Training, Models, Settings
voxprint-audiobook-ui --script steps.json --exit-when-done   # headless (xvfb-run) agent/smoke mode
```
`steps.json` is a JSON array of `{"cli": "<command path>", "args": {...}}`, the same actions as the CLI.

## CLI
Every UI action has a command (`voxprint-audiobook actions` lists them). `--json` prints JSON lines: progress, then one
result (`type`, `ok`, `code`, `message`, ...). Exit codes: 0 ok, 1 usage, 2 failed, 3 cancelled.
```bash
voxprint-audiobook project create ~/Books/Duel --title "Duel"
voxprint-audiobook --project ~/Books/Duel text import duel.epub
voxprint-audiobook --project ~/Books/Duel chapters split --mode auto
voxprint-audiobook voice list --ready
voxprint-audiobook --project ~/Books/Duel voice pick solokha
voxprint-audiobook model needs --feature narrate:solokha      # what is missing: name, size, licence
voxprint-audiobook model download qwen3-tts-1.7b-base voice-solokha --yes
voxprint-audiobook --project ~/Books/Duel --json narrate chapter 1
voxprint-audiobook --project ~/Books/Duel narrate book
voxprint-audiobook --project ~/Books/Duel export --format m4b --out Duel.m4b
voxprint-audiobook narrate sample --voice seremet --text "Добрый вечер." --out seremet.wav   # text language is detected from the text (override: --language en)
voxprint-audiobook settings set preset best
voxprint-audiobook --project ~/Books/Duel training config --dataset ~/clips --voice-name Me
voxprint-audiobook --project ~/Books/Duel training start --dry-run
```
Worker lookup: `VXA_WORKER_DIR` / `VXA_PYTHON` (or `settings set worker_dir|python`); engine `--engine qwen3|mock|auto`.

### Russian narration, stress, pace
The Russian narration model (`qwen3-tts-1.7b-ru-stress`, about 3.9 GB, plus the stress data `ruaccent-turbo2`, about
0.5 GB) is an optional download, never part of the default install. Without it Russian text is read by the base model.
```bash
voxprint-audiobook model needs --feature russian                       # size and licence of what is missing
voxprint-audiobook model download qwen3-tts-1.7b-ru-stress ruaccent-turbo2 --yes
scripts/install-linux.sh --ru-model                                    # or tick it in the first-run list of the UI
voxprint-audiobook settings set tts_model auto|base|ru                 # default auto: Russian text -> Russian model
voxprint-audiobook --project ~/Books/Duel project model ru            # this book only (auto|base|ru|inherit)
voxprint-audiobook --project ~/Books/Duel stress set замок "з+амок"    # per-word stress, applied before the automatic pass
voxprint-audiobook --project ~/Books/Duel stress list|remove|preview
voxprint-audiobook settings set pace 0.85                              # 0.75-1.25, pitch kept; default 1.0 = as generated; other values time-stretch the finished audio (optional tweak)
voxprint-audiobook settings set pause_sentence_ms 350                  # sentence end, speech to speech; comma/colon/... follow from it
voxprint-audiobook settings set pause_paragraph_ms 800
voxprint-audiobook settings set seed 12345                             # same take every time; "random" (default) = new take, seed shown
voxprint-audiobook narrate sample --voice seremet --model ru --text "Если вы слышите мой голос..." --out seremet-ru.wav
```
A stress is written `з+амок` (plus before the vowel) or `зАмок`, or with U+0301 after the vowel. Marks are only
added for the Russian model; the base model gets plain text. The mirrors of both downloads are our own Hugging Face
repos first, the original repos second (`app/mdl.json`).

## Tests
```bash
scripts/worker-env.sh --dev && (cd worker && .venv/bin/ruff check . && .venv/bin/python -m pytest -q)
cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked          # CLI end to end through the real worker with the mock engine
scripts/thin-smoke.sh target/debug       # CLI + headless UI narrate a sample (mock engine, needs xvfb-run)
```
