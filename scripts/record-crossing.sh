#!/usr/bin/env bash
# Standalone, silent side-by-side WebM. Both eyes of a tick share a decoded frame.
set -euo pipefail
cd "$(dirname "$0")/.."
dir=artifacts/film/crossing
./xd sequence crossing --tick 0 --frames 141 --fps 30 --ipd-mm 64 --orbit 0.038 --out "$dir"
ffmpeg -nostdin -v error -y -framerate 30 -i "$dir/L-beauty-%05d.png" -framerate 30 -i "$dir/R-beauty-%05d.png" \
  -filter_complex '[0:v][1:v]hstack=inputs=2,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p' \
  -an -color_primaries bt709 -colorspace bt709 -color_trc iec61966-2-1 -color_range tv \
  -c:v libvpx-vp9 -b:v 0 -crf 18 -row-mt 1 -threads 6 -speed 3 -g 15 "$dir/crossing.webm"
cp "$dir/crossing.webm" web/preview/crossing.webm
python3 scripts/review-timeline.py
