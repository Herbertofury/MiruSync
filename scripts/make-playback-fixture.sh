#!/usr/bin/env bash
# Produce a synthetic open test clip. No source media, account, or network needed.
set -euo pipefail
out="${1:-MiruSync.fixture.S01E01.mp4}"
ffmpeg -hide_banner -loglevel error -n \
  -f lavfi -i 'testsrc2=size=320x180:rate=24:duration=16' \
  -f lavfi -i 'sine=frequency=440:sample_rate=48000:duration=16' \
  -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac \
  -metadata title='MiruSync Synthetic Series S01E01' \
  -movflags +faststart -shortest "$out"
ffprobe -v error -show_entries format=duration:format_tags=title -of json "$out"
