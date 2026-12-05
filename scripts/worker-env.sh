#!/usr/bin/env bash
# Create the model worker's Python 3.14 environment in <worker>/.venv.
#   --dev     test tools (pytest, ruff)
#   --mdl     voxprint-common (VOXPrint MDL) pinned by commit
#   --qwen3   Qwen3-TTS engine (torch CPU wheels; add --cuda for CUDA 13 wheels)
# --worker-dir DIR chooses another worker folder (the installer uses this).
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
worker="$here/worker"; extras=(); qwen=0; cuda=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dev) extras+=(dev) ;;
    --mdl) extras+=(mdl) ;;
    --qwen3) extras+=(qwen3 mdl); qwen=1 ;;
    --cuda) cuda=1 ;;
    --worker-dir) worker="$2"; shift ;;
    *) echo "unknown option: $1" >&2; exit 1 ;;
  esac
  shift
done
cd "$worker"
[ -x .venv/bin/python ] || uv venv -q -p 3.14 .venv
py=.venv/bin/python
if [ "$qwen" = 1 ]; then
  index=https://download.pytorch.org/whl/cpu; [ "$cuda" = 1 ] && index=https://download.pytorch.org/whl/cu130
  uv pip install -q -p "$py" --index-url "$index" torch==2.11.0 torchaudio==2.11.0
fi
spec="."
if [ ${#extras[@]} -gt 0 ]; then spec=".[$(IFS=,; echo "${extras[*]}")]"; fi
uv pip install -q -p "$py" -e "$spec"
if [ "$qwen" = 1 ]; then
  uv pip install -q -p "$py" --no-deps qwen-tts-hf==0.1.1.post1
fi
echo "worker environment ready: $worker/.venv" >&2
