#!/bin/sh
# Toggles TV audio mute via Luna. Bound to the 2025+ Magic Remote AI button (key 428) by home-setup.sh unfuck-mute on.
STATE=/tmp/lumen-mute-state
is_muted=""
for uri in luna://com.webos.audio/getVolume luna://com.webos.audio/getStatus luna://com.webos.service.audio/master/getVolume; do
  out=$(luna-send -n 1 -w 2000 "$uri" '{}' </dev/null 2>/dev/null | tr -d ' \t\r\n')
  case "$out" in
    *'"muted":true'*|*'"mute":true'*|*'"muteStatus":true'*|*'"mute":1'*) is_muted=1; break ;;
    *'"muted":false'*|*'"mute":false'*|*'"muteStatus":false'*|*'"mute":0'*) is_muted=0; break ;;
  esac
done
if [ -z "$is_muted" ]; then
  [ -f "$STATE" ] && is_muted=1 || is_muted=0
fi
if [ "$is_muted" = 1 ]; then
  rm -f "$STATE"
  exec luna-send -n 1 luna://com.webos.audio/setMuted '{"muted":false}' </dev/null >/dev/null 2>&1
else
  : > "$STATE"
  exec luna-send -n 1 luna://com.webos.audio/setMuted '{"muted":true}' </dev/null >/dev/null 2>&1
fi
