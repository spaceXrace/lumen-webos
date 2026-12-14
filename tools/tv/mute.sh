#!/bin/sh
# Toggles TV audio mute via Luna. Bound to the 2025+ Magic Remote AI button (key 428) by home-setup.sh unfuck-mute on.
out=$(luna-send -n 1 luna://com.webos.audio/getStatus '{}' </dev/null 2>/dev/null)
case "$out" in
  *'"mute":true'*|*'"mute": true'*|*'"muteStatus":true'*|*'"muteStatus": true'*|*'"muted":true'*|*'"muted": true'*)
    exec luna-send -n 1 luna://com.webos.audio/setMuted '{"muted":false}' </dev/null >/dev/null 2>&1 ;;
  *)
    exec luna-send -n 1 luna://com.webos.audio/setMuted '{"muted":true}' </dev/null >/dev/null 2>&1 ;;
esac
