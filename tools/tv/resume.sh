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
NOWAKE_FLAG="${NOWAKE_FLAG:-/var/lib/homehook/no-wake-launch}"
POWERON_SUM="${POWERON_SUM:-/var/lib/homehook/bootd-override.md5}"   # written by home-setup.sh power-on on, removed by power-on off
BT_RECONNECT_FLAG="${BT_RECONNECT_FLAG:-/var/lib/homehook/no-bt-reconnect}"
BT_AUDIO_DB="${BT_AUDIO_DB:-/var/lib/bluetooth-audio/paired_audio_device_list.json}"
ME="com.samrenfrew.lumen.native com.samrenfrew.lumen com.samrenfrew.lumen.dev"
APPS=/media/developer/apps/usr/palm/applications
LOG="${LOG:-/tmp/homehook.log}"
LUNA="${LUNA:-luna-send}"

target () {
  for id in $ME; do [ -d "$APPS/$id" ] && { echo "$id"; return 0; }; done
  return 1
}

clear_bt_last_soundout () {
  [ -f "$BT_RECONNECT_FLAG" ] && [ -f "$BT_AUDIO_DB" ] || return 0
  grep -q '"isLastSoundOutBluetooth"[[:space:]]*:[[:space:]]*true' "$BT_AUDIO_DB" 2>/dev/null || return 0
  if command -v node >/dev/null 2>&1; then
    node -e '
      var fs = require("fs"), p = process.argv[1];
      var d = JSON.parse(fs.readFileSync(p, "utf8"));
      if (d && d.isLastSoundOutBluetooth) {
        d.isLastSoundOutBluetooth = false;
        var tmp = p + ".tmp";
        fs.writeFileSync(tmp, JSON.stringify(d, null, 4) + "\n");
        fs.renameSync(tmp, p);
      }
    ' "$BT_AUDIO_DB" 2>/dev/null
  elif command -v python3 >/dev/null 2>&1; then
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
  else
    sed 's/"isLastSoundOutBluetooth"[[:space:]]*:[[:space:]]*true/"isLastSoundOutBluetooth": false/g' "$BT_AUDIO_DB" > "$BT_AUDIO_DB.tmp" && mv -f "$BT_AUDIO_DB.tmp" "$BT_AUDIO_DB"
  fi
}

dismiss_bt_reconnect_alert () {
  if command -v node >/dev/null 2>&1; then
    node -e '
      var cp = require("child_process"), fs = require("fs");
      var raw = process.argv[1], logPath = process.argv[2], luna = process.argv[3];
      var msg;
      try { msg = JSON.parse(raw); } catch (e) { process.exit(0); }
      if (!msg || typeof msg !== "object") process.exit(0);
      var alertAction = String(msg.alertAction || "").toLowerCase();
      if (alertAction === "close" || alertAction === "closeall") process.exit(0);

      function stamp () {
        var d = new Date();
        function pad (n) { return (n < 10 ? "0" : "") + n; }
        return pad(d.getHours()) + ":" + pad(d.getMinutes()) + ":" + pad(d.getSeconds());
      }
      function log (text) {
        try { fs.appendFileSync(logPath, stamp() + " bt-reconnect: " + text + "\n"); } catch (e) {}
      }
      function runLuna (args) {
        try {
          return String(cp.execFileSync(luna, args, { stdio: ["ignore", "pipe", "ignore"], timeout: 5000 }));
        } catch (e) {
          return "";
        }
      }
      function extractAction (obj) {
        if (!obj || typeof obj !== "object") return null;
        var act = (obj.action && typeof obj.action === "object") ? obj.action : obj;
        var uri = "";
        if (act.serviceURI || act.serviceMethod) {
          var base = String(act.serviceURI || "").replace(/\/+$/, "");
          var method = String(act.serviceMethod || "").replace(/^\/+/, "");
          uri = (base && method) ? (base + "/" + method) : (base || method);
        } else if (act.uri) {
          uri = String(act.uri);
        } else if (obj.onclick || obj.onClick) {
          uri = String(obj.onclick || obj.onClick);
        }
        var params = {};
        if (act.launchParams && typeof act.launchParams === "object") params = act.launchParams;
        else if (act.params && typeof act.params === "object") params = act.params;
        else if (obj.params && typeof obj.params === "object") params = obj.params;
        return uri ? { uri: uri, params: params } : null;
      }
      function choiceOf (params) {
        if (!params || typeof params !== "object") return "";
        return String(params.button || params.selection || params.action || "").toLowerCase();
      }
      function isCancel (btn, act) {
        var c = choiceOf(act && act.params);
        if (["cancel", "no", "close", "reject", "decline", "dismiss"].indexOf(c) !== -1) return true;
        var t = String((btn && (btn.type || btn.buttonType)) || "").toLowerCase();
        return t === "cancel";
      }
      function isAccept (btn, act) {
        var c = choiceOf(act && act.params);
        if (["ok", "yes", "connect", "accept", "confirm"].indexOf(c) !== -1) return true;
        if (act && /\/connect$/i.test(act.uri)) return true;
        var t = String((btn && (btn.type || btn.buttonType)) || "").toLowerCase();
        return t === "ok" || t === "confirm";
      }

      var rawList = [];
      if (msg.alertInfo && typeof msg.alertInfo === "object") rawList.push(msg.alertInfo);
      if (Array.isArray(msg.alerts)) {
        msg.alerts.forEach(function (a) { if (a && typeof a === "object") rawList.push(a); });
      }
      if (!rawList.length || msg.buttons || msg.alertId) rawList.push(msg);

      var seen = {};
      for (var i = 0; i < rawList.length; i++) {
        var a = rawList[i];
        var src = String(a.sourceId || msg.sourceId || "");
        var ts = String(a.timestamp || msg.timestamp || "");
        var alertId = String(a.alertId || msg.alertId || "");
        if (!alertId && src && ts) alertId = src + "-" + ts;
        if (!alertId || seen[alertId]) continue;
        var buttons = Array.isArray(a.buttons) ? a.buttons : (Array.isArray(msg.buttons) ? msg.buttons : []);
        var onClose = extractAction(a.onCloseAction || msg.onCloseAction || a.onclose || msg.onclose);

        var isBtPrompt = false;
        var hasConnect = false;
        var cancelBtn = null;
        var parsed = [];
        for (var j = 0; j < buttons.length; j++) {
          var b = buttons[j];
          if (!b || typeof b !== "object") continue;
          var act = extractAction(b);
          parsed.push({ btn: b, act: act });
          if (act && act.uri.indexOf("com.webos.service.btaudiosrc") !== -1) {
            if (act.uri.indexOf("notifyUserSelection") !== -1) isBtPrompt = true;
            if (/\/connect$/i.test(act.uri)) hasConnect = true;
            if (!cancelBtn && isCancel(b, act)) cancelBtn = act;
          }
        }
        if (onClose && onClose.uri.indexOf("com.webos.service.btaudiosrc") !== -1) {
          if (onClose.uri.indexOf("notifyUserSelection") !== -1) isBtPrompt = true;
          if (!cancelBtn && !isAccept(null, onClose)) cancelBtn = onClose;
        }
        var fromBt = src.indexOf("btaudiosrc") !== -1 || alertId.indexOf("btaudiosrc") !== -1;
        if (!isBtPrompt && fromBt && hasConnect && buttons.length >= 2) isBtPrompt = true;
        if (!cancelBtn && isBtPrompt && parsed.length === 2) {
          var acceptIdx = -1;
          for (var k = 0; k < 2; k++) {
            if (isAccept(parsed[k].btn, parsed[k].act)) acceptIdx = k;
          }
          if (acceptIdx !== -1) {
            var other = parsed[1 - acceptIdx];
            if (other.act && other.act.uri.indexOf("com.webos.service.btaudiosrc") !== -1 && !isAccept(other.btn, other.act)) {
              cancelBtn = other.act;
            }
          }
        }
        if (!isBtPrompt || (src && src.indexOf("btaudiosrc") === -1)) {
          if (fromBt && buttons.length) log("ignored btaudiosrc alert " + alertId + " (buttons=" + buttons.length + ")");
          continue;
        }
        seen[alertId] = true;
        var closeRes = runLuna(["-n", "1", "luna://com.webos.notification/closeAlert", JSON.stringify({ alertId: alertId })]);
        if (!/"returnValue"\s*:\s*true/.test(closeRes)) {
          closeRes = runLuna(["-n", "1", "-a", "com.webos.surfacemanager", "luna://com.webos.notification/closeAlert", JSON.stringify({ alertId: alertId })]);
        }
        var detail = "close-only";
        if (cancelBtn) {
          runLuna(["-n", "1", cancelBtn.uri, JSON.stringify(cancelBtn.params)]);
          detail = String((cancelBtn.params && (cancelBtn.params.type || cancelBtn.params.button)) || cancelBtn.uri);
        }
        log("dismissed alert " + alertId + " (" + detail + ")");
      }
    ' "$1" "$LOG" "$LUNA" 2>/dev/null
  elif command -v python3 >/dev/null 2>&1; then
    python3 - "$1" "$LOG" "$LUNA" <<'PY' 2>/dev/null
import datetime, json, subprocess, sys

raw, log_path, luna = sys.argv[1], sys.argv[2], sys.argv[3]
try:
    msg = json.loads(raw)
except Exception:
    sys.exit(0)
if not isinstance(msg, dict):
    sys.exit(0)
if str(msg.get("alertAction") or "").lower() in ("close", "closeall"):
    sys.exit(0)

def log(text):
    stamp = datetime.datetime.now().strftime("%H:%M:%S")
    with open(log_path, "a") as f:
        f.write(f"{stamp} bt-reconnect: {text}\n")

def run_luna(args):
    try:
        r = subprocess.run([luna] + args, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=5, check=False)
        return r.stdout.decode("utf-8", "ignore")
    except Exception:
        return ""

def extract_action(obj):
    if not isinstance(obj, dict):
        return None
    act = obj["action"] if isinstance(obj.get("action"), dict) else obj
    uri = ""
    if act.get("serviceURI") or act.get("serviceMethod"):
        base = str(act.get("serviceURI") or "").rstrip("/")
        method = str(act.get("serviceMethod") or "").lstrip("/")
        uri = f"{base}/{method}" if (base and method) else (base or method)
    elif act.get("uri"):
        uri = str(act["uri"])
    elif obj.get("onclick") or obj.get("onClick"):
        uri = str(obj.get("onclick") or obj.get("onClick"))
    params = {}
    if isinstance(act.get("launchParams"), dict):
        params = act["launchParams"]
    elif isinstance(act.get("params"), dict):
        params = act["params"]
    elif isinstance(obj.get("params"), dict):
        params = obj["params"]
    return (uri, params) if uri else None

def choice_of(params):
    if not isinstance(params, dict):
        return ""
    return str(params.get("button") or params.get("selection") or params.get("action") or "").lower()

def is_cancel(btn, act):
    if act and choice_of(act[1]) in ("cancel", "no", "close", "reject", "decline", "dismiss"):
        return True
    return isinstance(btn, dict) and str(btn.get("type") or btn.get("buttonType") or "").lower() == "cancel"

def is_accept(btn, act):
    if act and (choice_of(act[1]) in ("ok", "yes", "connect", "accept", "confirm") or act[0].lower().endswith("/connect")):
        return True
    return isinstance(btn, dict) and str(btn.get("type") or btn.get("buttonType") or "").lower() in ("ok", "confirm")

candidates = []
if isinstance(msg.get("alertInfo"), dict):
    candidates.append(msg["alertInfo"])
if isinstance(msg.get("alerts"), list):
    candidates.extend(a for a in msg["alerts"] if isinstance(a, dict))
if not candidates or "buttons" in msg or "alertId" in msg:
    candidates.append(msg)

seen = set()
for alert in candidates:
    src = str(alert.get("sourceId") or msg.get("sourceId") or "")
    ts = str(alert.get("timestamp") or msg.get("timestamp") or "")
    alert_id = str(alert.get("alertId") or msg.get("alertId") or "")
    if not alert_id and src and ts:
        alert_id = f"{src}-{ts}"
    if not alert_id or alert_id in seen:
        continue
    buttons = alert.get("buttons") if isinstance(alert.get("buttons"), list) else (msg.get("buttons") if isinstance(msg.get("buttons"), list) else [])
    on_close = extract_action(alert.get("onCloseAction") or msg.get("onCloseAction") or alert.get("onclose") or msg.get("onclose"))
    is_bt_prompt = False
    has_connect = False
    cancel_btn = None
    parsed = []
    for b in buttons:
        if not isinstance(b, dict):
            continue
        act = extract_action(b)
        parsed.append((b, act))
        if act and "com.webos.service.btaudiosrc" in act[0]:
            if "notifyUserSelection" in act[0]:
                is_bt_prompt = True
            if act[0].lower().endswith("/connect"):
                has_connect = True
            if cancel_btn is None and is_cancel(b, act):
                cancel_btn = act
    if on_close and "com.webos.service.btaudiosrc" in on_close[0]:
        if "notifyUserSelection" in on_close[0]:
            is_bt_prompt = True
        if cancel_btn is None and not is_accept(None, on_close):
            cancel_btn = on_close
    from_bt = "btaudiosrc" in src or "btaudiosrc" in alert_id
    if not is_bt_prompt and from_bt and has_connect and len(buttons) >= 2:
        is_bt_prompt = True
    if cancel_btn is None and is_bt_prompt and len(parsed) == 2:
        accept_idx = next((i for i, (b, act) in enumerate(parsed) if is_accept(b, act)), -1)
        if accept_idx != -1:
            ob, oact = parsed[1 - accept_idx]
            if oact and "com.webos.service.btaudiosrc" in oact[0] and not is_accept(ob, oact):
                cancel_btn = oact
    if not is_bt_prompt or (src and "btaudiosrc" not in src):
        if from_bt and buttons:
            log(f"ignored btaudiosrc alert {alert_id} (buttons={len(buttons)})")
        continue
    seen.add(alert_id)
    close_res = run_luna(["-n", "1", "luna://com.webos.notification/closeAlert", json.dumps({"alertId": alert_id})])
    if '"returnValue":true' not in close_res.replace(" ", ""):
        run_luna(["-n", "1", "-a", "com.webos.surfacemanager", "luna://com.webos.notification/closeAlert", json.dumps({"alertId": alert_id})])
    detail = "close-only"
    if cancel_btn is not None:
        run_luna(["-n", "1", cancel_btn[0], json.dumps(cancel_btn[1])])
        detail = str(cancel_btn[1].get("type") or cancel_btn[1].get("button") or cancel_btn[0])
    log(f"dismissed alert {alert_id} ({detail})")
PY
  fi
  clear_bt_last_soundout
}

run_bt_alert_stream () {
  cand="$1"
  fifo="/tmp/homehook-bt-alerts.$$"
  rm -f "$fifo"
  mkfifo "$fifo" || return 1
  if [ -n "$cand" ]; then
    "$LUNA" -i -a "$cand" luna://com.webos.notification/getAlertNotification '{"subscribe":true}' </dev/null >"$fifo" 2>/dev/null &
  else
    "$LUNA" -i luna://com.webos.notification/getAlertNotification '{"subscribe":true}' </dev/null >"$fifo" 2>/dev/null &
  fi
  lpid=$!
  ok=0
  while IFS= read -r l; do
    if [ "$ok" = 0 ]; then
      case "$l" in
        *'"subscribed":true'*|*'"subscribed": true'*|*'"alertAction"'*|*'"alertInfo"'*)
          ok=1
          echo "$(date +%T) bt-reconnect: watching alerts as '${cand:-default}'" >> "$LOG"
          case "$l" in *btaudiosrc*) ;; *) continue ;; esac ;;
        *'"subscribed":false'*|*'"subscribed": false'*|*'"returnValue":false'*|*'"returnValue": false'*)
          echo "$(date +%T) bt-reconnect: caller '${cand:-default}' rejected: $l" >> "$LOG"
          break ;;
      esac
    fi
    [ -f "$BT_RECONNECT_FLAG" ] || continue
    case "$l" in
      *btaudiosrc*) dismiss_bt_reconnect_alert "$l" ;;
    esac
  done < "$fifo"
  kill "$lpid" 2>/dev/null
  wait "$lpid" 2>/dev/null
  rm -f "$fifo"
  [ "$ok" = 1 ]
}

watch_bt_alerts () {
  rm -f /tmp/homehook-bt-alerts.*
  while true; do
    if [ ! -f "$BT_RECONNECT_FLAG" ]; then
      sleep 2
      continue
    fi
    for cand in com.webos.surfacemanager com.webos.app.notification com.webos.app.notificationcenter ""; do
      run_bt_alert_stream "$cand" && break
    done
    sleep 5
  done
}

clear_bt_last_soundout
watch_bt_alerts &

while true; do
  # a subscription made before standby survives it; if luna-send ever ends, subscribe again
  "$LUNA" -i luna://com.webos.service.tvpower/power/getPowerState '{"subscribe":true}' </dev/null 2>/dev/null | while IFS= read -r l; do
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
