#!/usr/bin/env bash
# Where the audio thread's time goes, by function (and by line).
#
#   workshop/scripts/profile.sh song.lyra [symbol]
#
# Builds Lyra with debug symbols in target/prof (your normal build is left
# alone), plays the song offline with `lyra --profile` under perf, and prints
# the hottest functions. With a symbol (as perf names it, e.g.
# '<octavia_core::voice::BowVoice>::process'), prints that function's hottest
# source lines instead. Needs `perf` (sudo dnf install perf).
set -euo pipefail
song=${1:?usage: profile.sh song.lyra [symbol]}
cd "$(dirname "$0")/../.."
CARGO_PROFILE_RELEASE_DEBUG=true cargo build -q --release -p lyra-app --target-dir target/prof
data=$(mktemp --suffix .perf)
trap 'rm -f "$data"' EXIT
perf record -q -F 2999 -o "$data" -- target/prof/release/lyra --profile "$song" > /dev/null
if [ $# -ge 2 ]; then
    perf report -i "$data" --stdio --no-children --symbols "$2" --sort srcline --percent-limit 0.3 2>/dev/null \
        | grep -v '^#' | grep -v '^$' | head -30
else
    perf report -i "$data" --stdio --no-children --sort dso,symbol --percent-limit 0.7 2>/dev/null \
        | grep -v '^#' | grep -v '^$' | sed 's/ \{2,\}-.*//' | head -30
fi
