#!/usr/bin/env bash
# Takes a picture of a demo, without opening a window if gamescope is installed.
#
#   shoot.sh <demo> <frame> [<frame>:<input>]...
#   shoot.sh effects 200 30:KeyP 60:KeyP        taps P on frames 30 and 60
#   shoot.sh camera 200 10:+KeyD 150:-KeyD      holds D from frame 10 to 150
#   shoot.sh arena 200 10:@900,360 30:MouseLeft points the mouse and clicks
#
# Every frame is 1/60 of a second, however long it takes, so the same command gives the same
# picture. Keys are the names in Bevy's KeyCode, or MouseLeft and MouseRight. Prints the path of the
# picture.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

[ $# -ge 2 ] || { sed -n '2,11s/^# \{0,1\}//p' "$0"; exit 1; }
demo=$1 frame=$2
shift 2

picture=$PWD/shots/$demo-$frame.png
log=$PWD/shots/$demo.log
mkdir -p shots
rm -f "$picture"

cargo build --quiet --package demos --bin "$demo"
binary=$(cargo metadata --format-version 1 --no-deps | jq -r .target_directory)/debug/$demo
run=("$binary")
command -v gamescope >/dev/null &&
    run=(gamescope --backend headless -W 1280 -H 720 -w 1280 -h 720 -- "$binary")

# gamescope often crashes as it closes, after the picture is safe. Only a missing picture counts.
{ DEMO_SCRIPT="$frame $picture $*" timeout 120 "${run[@]}" || true; } >"$log" 2>&1
[ -f "$picture" ] || {
    tail -40 "$log" >&2
    echo "shoot.sh: no picture" >&2
    exit 1
}
echo "$picture"
