#!/bin/sh
# Runs the Shield pointer bridge on the TV, keeping /bin/sh as the parent so
# 60-homehook's running() check finds it. A clean TERM/INT is forwarded to
# Python so EVIOCGRAB is always released on stop.
LOG=/tmp/shield-pointer.log
if [ -f "$LOG" ]; then
  size=$(wc -c < "$LOG" 2>/dev/null | tr -d ' ')
  [ "${size:-0}" -gt 204800 ] && : > "$LOG"
fi
python3 -u /var/lib/homehook/shield-pointer.py >> "$LOG" 2>&1 &
child=$!
term() {
  kill -TERM "$child" 2>/dev/null
  wait "$child" 2>/dev/null
  exit 0
}
trap term TERM INT
wait "$child"
rc=$?
exit "$rc"
