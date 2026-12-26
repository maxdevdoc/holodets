#!/bin/sh
# Записи с OpenGameArt (CC0, см. ASSETS.md) -> assets-src/snd: тише, без резкого начала и без верхов.
#   tools/sounds.sh <папка со скачанным>
set -eu
in=$1
out=$(cd "$(dirname "$0")/.." && pwd)/assets-src/snd
mkdir -p "$out"
soft() { # файл имя верхняя_частота пик(дБ) начало длина [фильтр]
  ffmpeg -y -v error -ss "$5" -t "$6" -i "$in/$1" -af "aformat=channel_layouts=mono,highpass=f=70,${7:+$7,}lowpass=f=$3,lowpass=f=$3,afade=t=in:d=0.025,areverse,afade=t=in:d=0.12,areverse" -ar 22050 "$out/tmp.wav" </dev/null
  peak=$(ffmpeg -hide_banner -i "$out/tmp.wav" -af volumedetect -f null - </dev/null 2>&1 | sed -n 's/.*max_volume: \(.*\) dB/\1/p')
  ffmpeg -y -v error -i "$out/tmp.wav" -af "volume=$(echo "$4 - ($peak)" | bc)dB" -c:a pcm_s16le "$out/$2.wav" </dev/null
  rm "$out/tmp.wav"
}
w=40-cc0-water-splash-slime-sfx
soft $w/slime_05.ogg crawl0 1500 -14 0 0.46
soft $w/slime_06.ogg crawl1 1500 -14 0 0.41
soft $w/slime_03.ogg crawl2 1400 -14 0 0.57
soft $w/slime_14.ogg crawl3 1400 -14 0 0.45
soft 25-cc0-mud-sfx/mud_09.ogg splat 900 -9 0 0.49 "asetrate=33000,aresample=44100"
soft $w/bubble_02.ogg jump 1600 -12 0 0.36
soft $w/bubble_01.ogg slurp 2200 -12 0 0.7
soft dog-barking-mono/dog_barking_mono.wav bark 2600 -9 0 2.04
soft dog-grunt/dog-frieda-grunt-96khz-01.flac bite 1800 -11 0 0.58
