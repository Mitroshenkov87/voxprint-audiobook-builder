#!/usr/bin/env bash
# Model-free smoke: the CLI and the headless UI (Xvfb) each narrate a sample with the mock engine.
# Usage: scripts/thin-smoke.sh <dir with the built binaries>
set -euo pipefail
bin="$1"; tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
export VXA_CONFIG_DIR="$tmp/config" VOXPRINT_HOME="$tmp/home" VXA_ENGINE=mock
"$bin/voxprint-audiobook" --engine mock --json narrate sample --voice seremet --text "Добрый день. Это проверка." --out "$tmp/cli.wav" | tail -n 1
cat > "$tmp/script.json" <<JSON
[{"cli": "project create", "args": {"dir": "$tmp/proj", "title": "Smoke"}},
 {"cli": "voice pick", "args": {"id": "solokha"}},
 {"cli": "narrate sample", "args": {"voice": "solokha", "text": "Добрый день. Это проверка.", "out": "$tmp/ui.wav"}}]
JSON
xvfb-run -a "$bin/voxprint-audiobook-ui" --engine mock --project "$tmp/proj" --script "$tmp/script.json" --exit-when-done
python3 scripts/check_wav.py "$tmp/cli.wav" "$tmp/ui.wav"
echo "thin smoke ok" >&2
