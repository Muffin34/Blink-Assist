#!/usr/bin/env bash
# Turns the owner's sound effects (MP3) into the small WAV clips the app plays
# (src-tauri/sounds). Windows plays WAV from memory with no extra code, so the clips are
# made mono, 32 kHz, 16-bit, with the leading silence cut, a short fade at the end and a
# peak of -1 dBFS, so each is easy to hear (the owner found -16 dBFS too quiet to notice).
# Settings, Sounds turns them off. Needs ffmpeg. Usage:
#   scripts/make_sounds.sh <folder with the MP3s>
set -euo pipefail
src=${1:?folder with the MP3s}
out="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/sounds"
mkdir -p "$out"

# name in the app : source file : longest it may run (s)
cues=(
  "appear:*Riser*.mp3:1.3"
  "look-away:*Grass_Liquid_Click*.mp3:1.2"
  "look-back:*Acknowledge_Ding*.mp3:1.8"
  "dismiss:*5._Click*.mp3:0.4"
)
for cue in "${cues[@]}"; do
  IFS=: read -r name pattern max <<<"$cue"
  file=$(ls "$src"/$pattern | head -1)
  trim="silenceremove=start_periods=1:start_threshold=-60dB,atrim=0:$max"
  fade="afade=t=out:st=$(awk "BEGIN{print $max-0.25}"):d=0.25"
  peak=$(ffmpeg -hide_banner -i "$file" -af "$trim,pan=mono|c0=0.5*c0+0.5*c1,volumedetect" -f null - 2>&1 |
    sed -n 's/.*max_volume: \(-\?[0-9.]*\) dB.*/\1/p')
  gain=$(awk "BEGIN{print -1 - ($peak)}")
  ffmpeg -hide_banner -loglevel error -y -i "$file" \
    -af "$trim,pan=mono|c0=0.5*c0+0.5*c1,$fade,volume=${gain}dB" \
    -ar 32000 -ac 1 -c:a pcm_s16le -map_metadata -1 -fflags +bitexact -flags:a +bitexact \
    "$out/$name.wav"
  echo "$name.wav from $(basename "$file"): $(stat -c %s "$out/$name.wav") bytes, gain ${gain} dB"
done
