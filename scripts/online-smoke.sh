#!/usr/bin/env bash
# Online model-manager smoke: ask, download one ready voice through MDL, see it installed, remove it.
# Usage: scripts/online-smoke.sh <path to voxprint-audiobook>   (VOXPRINT_HOME should point at a scratch home)
set -euo pipefail
cli="$1"
last() { tail -n 1; }
check() { python3 -c "import json,sys; r=json.loads(sys.stdin.read()); $1" ; }
"$cli" --json model needs --feature voice:noa | last | check "assert r['ok'] and any(p['id']=='voice-noa' for p in r['parts']), r"
"$cli" --json model download voice-noa | last | check "assert r['ok'] and r['confirmed'] is False, r"
"$cli" --json model download voice-noa --yes | last | check "assert r['ok'], r"
"$cli" --json model list | last | check "m={x['id']:x for x in r['models']}; assert m['voice-noa']['state']=='installed', m['voice-noa']"
"$cli" --json model remove voice-noa | last | check "assert r['ok'], r"
"$cli" --json model list | last | check "m={x['id']:x for x in r['models']}; assert m['voice-noa']['state']=='missing', m['voice-noa']"
echo "online smoke ok" >&2
