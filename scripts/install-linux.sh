#!/usr/bin/env bash
# Build and install Audiobook Builder on Linux, register it with VOXPrint MDL and (unless --no-models) let MDL fetch
# the narrator base model and the four ready voices into the shared store.
#   --prefix DIR    install folder (default /opt/voxprint-ai-suite/audiobook-builder)
#   --bin-dir DIR   where the two commands are linked (default ~/.local/bin)
#   --no-models     skip the model download (CI)
#   --ru-model      also fetch the optional Russian narration model and its stress data (about 4.4 GB; asked
#                   in a terminal, default no; the app also offers it the first time you open a Russian book)
#   --lang en|ru    interface language (default English; asked when run in a terminal without --lang)
#   --qwen3         install the Qwen3-TTS engine into the worker (torch CPU; add --cuda for CUDA)
set -euo pipefail
src="$(cd "$(dirname "$0")/.." && pwd)"
prefix=/opt/voxprint-ai-suite/audiobook-builder; bindir="$HOME/.local/bin"; models=1; engine=(); lang=""; ru_model=0; ru_asked=0
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) prefix="$2"; shift ;;
    --bin-dir) bindir="$2"; shift ;;
    --no-models) models=0 ;;
    --ru-model) ru_model=1; ru_asked=1 ;;
    --lang) lang="$2"; shift ;;
    --qwen3) engine+=(--qwen3) ;;
    --cuda) engine+=(--cuda) ;;
    *) echo "unknown option: $1" >&2; exit 1 ;;
  esac
  shift
done
if [ -z "$lang" ] && [ -t 0 ]; then
  read -r -p "Interface language: [E]nglish (default) or [R]ussian? " answer || true
  case "${answer:-}" in [Rr]*) lang=ru ;; esac
fi
case "${lang:-en}" in en|ru) ;; *) echo "--lang takes en or ru" >&2; exit 1 ;; esac
if [ "$models" = 1 ] && [ "$ru_asked" = 0 ] && [ -t 0 ]; then
  read -r -p "Also download the optional Russian narration model (about 4.4 GB)? [y/N] " answer || true
  case "${answer:-}" in [Yy]*) ru_model=1 ;; esac
fi
cd "$src"
cargo build --release --locked --workspace
mkdir -p "$prefix/bin" "$prefix/share/voxprint-audiobook" "$prefix/share/worker" "$bindir"
install -m 755 target/release/voxprint-audiobook target/release/voxprint-audiobook-ui "$prefix/bin/"
cp app/mdl.json app/voices.json "$prefix/share/voxprint-audiobook/"
cp app/mdl.json "$prefix/mdl.json"
rm -rf "$prefix/share/worker/voxprint_audiobook_worker"
cp -r worker/voxprint_audiobook_worker worker/pyproject.toml worker/README.md "$prefix/share/worker/"
scripts/worker-env.sh --worker-dir "$prefix/share/worker" --mdl "${engine[@]}"
ln -sf "$prefix/bin/voxprint-audiobook" "$bindir/voxprint-audiobook"
ln -sf "$prefix/bin/voxprint-audiobook-ui" "$bindir/voxprint-audiobook-ui"
mdl="$prefix/share/worker/.venv/bin/voxprint-mdl"
version="$(grep -m1 '^version' crates/vxa-cli/Cargo.toml | cut -d'"' -f2)"
"$mdl" register --app audiobook-builder --path "$prefix" --display-name "VOXPrint AI Audiobook Builder" \
  --version "$version" --descriptor "$prefix/mdl.json"
if [ "$models" = 1 ]; then
  "$mdl" ensure --app-manifest "$prefix/mdl.json" --model qwen3-tts-1.7b-base \
    --model voice-seremet --model voice-chulsky --model voice-tovarisch --model voice-ponomarenko --model voice-solokha --model voice-xenium5 \
    --model voice-chenevert --model voice-gurzynski --model voice-tucker --model voice-neilson --model voice-carlyle --model voice-smallheer
  if [ "$ru_model" = 1 ]; then
    "$mdl" ensure --app-manifest "$prefix/mdl.json" --model qwen3-tts-1.7b-ru-stress --model ruaccent-turbo2
  fi
fi
# The language the program starts in; Settings and the View menu change it later. An existing choice is kept.
config="${VXA_CONFIG_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/voxprint-audiobook}"
if [ -n "$lang" ] && [ ! -e "$config/ui.json" ]; then
  mkdir -p "$config"
  printf '{ "language": "%s" }\n' "$lang" > "$config/ui.json"
fi
echo "installed: $prefix (commands in $bindir)" >&2
