#!/bin/sh
# Готовит web/assets из assets-src: модели -> .wecl (уровни детализации) или .glb, текстуры -> .wetex; звуки.
# Нужен построенный we-cluster: cargo build --release -p we-cluster в папке движка (или WE_CLUSTER=<путь>).
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
engine=${WE_ENGINE:-$here/../web-engine}
bin=${WE_CLUSTER:-$engine/target/release/we-cluster}
src=$here/assets-src
out=$here/web/assets
mkdir -p "$out"
one() {
  case $1 in
    dog) "$bin" character "$src/dog.glb" --clips "$src/dog.glb" --max-texture 512 -o "$out/dog.glb" --json >/dev/null ;;
    hostess) "$bin" character "$src/hostess.glb" --clips "$src/hostess.glb" --max-texture 512 -o "$out/hostess.glb" --json >/dev/null ;;
    # прозрачное рисует обычный материал Bevy
    flute|tumbler|decanter) "$bin" prop "$src/$1.glb" -o "$out/$1.glb" --json >/dev/null ;;
    fir) "$bin" build "$src/fir.glb" -o "$out/fir.wecl" --foliage 'Christmas_Tree_Leaf*' --no-impostor --max-texture 256 --json >/dev/null ;;
    # слой текстур на каждый материал: крупно только то, что видно крупно
    floor|table|torte|fridge|fridgedoor) "$bin" build "$src/$1.glb" -o "$out/$1.wecl" --no-foliage --max-texture 1024 --json >/dev/null ;;
    olivier|remote|meat|ring|carrot|fork|parsley|door|slice|board|cucumbers|champagne|wine|candles|lamp|gift|glasses|clock|salt|milk|saucer|onion|lemon|fish|pot|teapot|knife) "$bin" build "$src/$1.glb" -o "$out/$1.wecl" --no-foliage --max-texture 256 --json >/dev/null ;;
    *) "$bin" build "$src/$1.glb" -o "$out/$1.wecl" --no-foliage --max-texture 512 --json >/dev/null ;;
  esac
  echo "$1"
}
if [ "${1:-}" = one ]; then one "$2"; exit; fi
[ $# -gt 0 ] || { set -- $(cd "$src" && ls *.glb | sed 's/\.glb$//'); python3 "$here/tools/gen_sounds.py" "$out"; cp "$src"/snd/*.wav "$out/"; }
printf '%s\n' "$@" | xargs -P 6 -n 1 "$0" one
