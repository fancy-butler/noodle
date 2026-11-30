#!/bin/bash
# Noodle — layout check: runs the app on a virtual display at several window sizes and views,
# and fails if any rack device overflows its slot or the app panics. Needs Xvfb and xdotool.
# Usage: scripts/layout_check.sh [path/to/noodle]   (screenshots go to /tmp/noodle_layout_*.png)
set -u
BIN=${1:-./target/release/noodle}
HOME_DIR=$(mktemp -d)
fail=0
n=0
for size in 1280x800 1700x1100 2560x1440; do
  for view in "0,0" "0,5" "1" "2" "3"; do
    n=$((n + 1))
    disp=$((90 + n))
    W=${size%x*}; H=${size#*x}
    Xvfb :$disp -screen 0 ${size}x24 >/dev/null 2>&1 &
    XP=$!
    sleep 1
    DISPLAY=:$disp HOME=$HOME_DIR NOODLE_LAYOUT_CHECK=1 NOODLE_PAGE=$view timeout 20 "$BIN" >/tmp/noodle_layout_$n.log 2>&1 &
    AP=$!
    sleep 6
    for w in $(DISPLAY=:$disp xdotool search --name Noodle 2>/dev/null); do DISPLAY=:$disp xdotool windowmove $w 0 0 windowsize $w $W $H; done
    sleep 4
    DISPLAY=:$disp import -window root /tmp/noodle_layout_${size}_${view/,/-}.png 2>/dev/null
    kill $AP 2>/dev/null; kill $XP 2>/dev/null
    wait $AP 2>/dev/null
    if grep -q "LAYOUT:" /tmp/noodle_layout_$n.log; then
      echo "✗ $size view $view: $(grep -m1 LAYOUT: /tmp/noodle_layout_$n.log)"; fail=1
    elif grep -q "panicked" /tmp/noodle_layout_$n.log; then
      echo "✗ $size view $view: $(grep -m1 panicked /tmp/noodle_layout_$n.log)"; fail=1
    else
      echo "✓ $size view $view"
    fi
  done
done
rm -rf "$HOME_DIR"
exit $fail
