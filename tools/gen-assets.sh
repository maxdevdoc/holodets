#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$here/web/assets"
python3 "$here/tools/gen_sounds.py" "$here/web/assets"
