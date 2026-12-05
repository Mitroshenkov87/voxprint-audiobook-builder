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
voxprint-audiobook-ui                   # tabs: Project, Voices, Narrate, Export, Models, Settings, Training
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
voxprint-audiobook --project ~/Books/Duel voice pick miriam
voxprint-audiobook model needs --feature narrate:miriam      # what is missing: name, size, licence
voxprint-audiobook model download qwen3-tts-1.7b-base voice-miriam --yes
voxprint-audiobook --project ~/Books/Duel --json narrate chapter 1
voxprint-audiobook --project ~/Books/Duel narrate book
voxprint-audiobook --project ~/Books/Duel export --format m4b --out Duel.m4b
voxprint-audiobook narrate sample --voice levi --text "Добрый вечер." --out levi.wav
voxprint-audiobook settings set preset best
voxprint-audiobook --project ~/Books/Duel training config --dataset ~/clips --voice-name Me
voxprint-audiobook --project ~/Books/Duel training start --dry-run
```
Worker lookup: `VXA_WORKER_DIR` / `VXA_PYTHON` (or `settings set worker_dir|python`); engine `--engine qwen3|mock|auto`.

## Tests
```bash
scripts/worker-env.sh --dev && (cd worker && .venv/bin/ruff check . && .venv/bin/python -m pytest -q)
cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked          # CLI end to end through the real worker with the mock engine
scripts/thin-smoke.sh target/debug       # CLI + headless UI narrate a sample (mock engine, needs xvfb-run)
```
