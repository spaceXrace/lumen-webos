#!/bin/sh
# Every switch-on opens Lumen, the Live TV of a resume never shows. Started at boot by 60-homehook; runs as root.
# With Quick Start+ on, switching on from standby (remote, Wake-on-LAN, Home Assistant) is a resume, not a boot: bootd does nothing and the
# TV brings back its last input. The power state reports "Prepare Resume" about 2 s before "Screen On", with nothing in front yet, so Home is
# opened then. Lumen is opened itself, not the Home stand-in, which showed a "Home" loading screen before Lumen.
# watch.sh still opens Lumen at each wake as the fallback. Findings: docs/home-and-power-on.md, "Waking from standby".
# At "Request Power Off", about 3.5 s before standby, a Lumen in front is sent to its home screen. The TV shows a picture of the last screen
# for about 2.5 s after the next switch-on, and it was the screensaver. Lumen is closed in standby, so it starts fresh at each switch-on anyway.
# Only while Settings > Home and Power opens Lumen at power-on (POWERON_SUM); also switched off by /var/lib/homehook/no-wake-launch (shared with watch.sh).
export PATH="/bin:/sbin:/usr/bin:/usr/sbin:$PATH"
NOWAKE_FLAG=/var/lib/homehook/no-wake-launch
POWERON_SUM=/var/lib/homehook/bootd-override.md5   # written by home-setup.sh power-on on, removed by power-on off
BT_RECONNECT_FLAG=/var/lib/homehook/no-bt-reconnect
BT_AUDIO_DB=/var/lib/bluetooth-audio/paired_audio_device_list.json
ME="com.samrenfrew.lumen.native com.samrenfrew.lumen com.samrenfrew.lumen.dev"
APPS=/media/developer/apps/usr/palm/applications
LOG=/tmp/homehook.log

trap 'kill 0 2>/dev/null' EXIT INT TERM

target () {
  for id in $ME; do [ -d "$APPS/$id" ] && { echo "$id"; return 0; }; done
  return 1
}

clear_bt_last_soundout () {
  [ -f "$BT_RECONNECT_FLAG" ] && [ -f "$BT_AUDIO_DB" ] || return 0
  grep -q '"isLastSoundOutBluetooth"[[:space:]]*:[[:space:]]*true' "$BT_AUDIO_DB" 2>/dev/null || return 0
  python3 - "$BT_AUDIO_DB" <<'PY' 2>/dev/null
import json, os, sys
p = sys.argv[1]
with open(p) as f:
    d = json.load(f)
if d.get('isLastSoundOutBluetooth'):
    d['isLastSoundOutBluetooth'] = False
    tmp = p + '.tmp'
    with open(tmp, 'w') as f:
        json.dump(d, f, indent=4)
    os.replace(tmp, p)
PY
}

dismiss_bt_reconnect_alert () {
  python3 - "$1" "$LOG" <<'PY' 2>/dev/null
import datetime, json, subprocess, sys

raw, log_path = sys.argv[1], sys.argv[2]
try:
    msg = json.loads(raw)
except Exception:
    sys.exit(0)

candidates = []
if isinstance(msg.get("alertInfo"), dict):
    candidates.append(msg["alertInfo"])
if isinstance(msg.get("alerts"), list):
    candidates.extend(a for a in msg["alerts"] if isinstance(a, dict))
if isinstance(msg, dict) and ("alertId" in msg or "buttons" in msg):
    candidates.append(msg)

seen = set()
for alert in candidates:
    alert_id = alert.get("alertId")
    if not alert_id or alert_id in seen:
        continue
    seen.add(alert_id)
    src = str(alert.get("sourceId") or "")
    buttons = alert.get("buttons") or []
    cancel_btn = None
    is_bt_prompt = False
    for b in buttons:
        if not isinstance(b, dict):
            continue
        onclick = str(b.get("onclick") or "")
        params = b.get("params") if isinstance(b.get("params"), dict) else {}
        if "com.webos.service.btaudiosrc/notifyUserSelection" in onclick:
            is_bt_prompt = True
            btn_name = str(params.get("button") or "").lower()
            if btn_name in ("cancel", "no"):
                cancel_btn = (onclick, params)
    if not is_bt_prompt or (src and src != "com.webos.service.btaudiosrc"):
        continue
    if cancel_btn is None:
        continue
    subprocess.run(
        ["luna-send", "-n", "1", "luna://com.webos.notification/closeAlert", json.dumps({"alertId": alert_id})],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False,
    )
    subprocess.run(
        ["luna-send", "-n", "1", cancel_btn[0], json.dumps(cancel_btn[1])],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False,
    )
    stamp = datetime.datetime.now().strftime("%H:%M:%S")
    with open(log_path, "a") as f:
        f.write(f"{stamp} bt-reconnect: dismissed alert {alert_id} ({cancel_btn[1].get('type', 'unknown')})\n")
PY
}

watch_bt_alerts () {
  while true; do
    luna-send -i luna://com.webos.notification/getAlertNotification '{"subscribe":true}' </dev/null 2>/dev/null | while IFS= read -r l; do
      [ -f "$BT_RECONNECT_FLAG" ] || continue
      case "$l" in
        *btaudiosrc*) dismiss_bt_reconnect_alert "$l" ;;
      esac
    done
    sleep 5
  done
}

clear_bt_last_soundout
watch_bt_alerts &

while true; do
  # a subscription made before standby survives it; if luna-send ever ends, subscribe again
  luna-send -i luna://com.webos.service.tvpower/power/getPowerState '{"subscribe":true}' </dev/null 2>/dev/null | while IFS= read -r l; do
    case "$l" in
      *'"Prepare Resume"'*)
        clear_bt_last_soundout
        { [ -f "$NOWAKE_FLAG" ] || [ ! -f "$POWERON_SUM" ]; } && continue
        t=$(target) || continue
        r=$(luna-send -n 1 luna://com.webos.applicationManager/launch "{\"id\":\"$t\",\"noSplash\":true}" </dev/null 2>&1)
        echo "$(date +%T) resume: open $t: $r" >> "$LOG" ;;
      *'"Request Power Off"'*)
        clear_bt_last_soundout
        [ -f "$NOWAKE_FLAG" ] && continue
        f=$(luna-send -n 1 luna://com.webos.applicationManager/getForegroundAppInfo '{}' </dev/null 2>/dev/null)
        for id in $ME; do
          case "$f" in *'"appId":"'$id'"'*)
            # a plain relaunch is the Home button: Lumen leaves the screensaver, Settings or the Guide for its home screen
            r=$(luna-send -n 1 luna://com.webos.applicationManager/launch "{\"id\":\"$id\"}" </dev/null 2>&1)
            echo "$(date +%T) power off: $id to its home screen: $r" >> "$LOG" ;;
          esac
        done ;;
    esac
  done
  sleep 5
done
