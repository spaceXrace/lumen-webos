#!/bin/sh
# Makes Lumen the TV's Home app and the app the TV opens when it is switched on. Runs on the TV as root, from /var/lib/homehook/.
# Background and sources: docs/home-and-power-on.md, docs/research/prior-art.md (Hearth 2.0, Glasshouse).
# The Home takeover is adapted from Glasshouse (rorygallagher2024/glasshouse, MIT): server/lib/home-takeover.js and samrescan.js.
#
#   sh home-setup.sh check              read only: what this TV has, and whether each method can work here. Run this first.
#   sh home-setup.sh status             read only: what is in place now.
#   sh home-setup.sh state              read only: the same as key=value lines, for Lumen's Settings (lib/tvsetup.ts).
#   sh home-setup.sh native-home on     Home, Exit and Back out of an app open Lumen: a stand-in app under LG Home's id is bind-mounted
#                                       over LG Home's folder, and the stand-in opens Lumen. Redone at each boot by the guard.
#   sh home-setup.sh native-home off    back to LG Home.
#   sh home-setup.sh lg-home            opens LG's own Home once: the stand-in is unmounted, and mounted again as soon as another app is
#                                       in front, so Home opens Lumen again after that.
#   sh home-setup.sh power-on on        the power button, the TV's own button and a cold start open Lumen (a copy of bootd's file).
#                                       Starts working after one full restart (`reboot`).
#   sh home-setup.sh power-on off       the TV opens its last input again from the next restart.
#   sh home-setup.sh saver-mount on     LG's screensaver app becomes Lumen Screensaver: a copy of the native side app under LG's screensaver
#                                       id, with Lumen's settings, pictures and fonts, is bind-mounted over LG's folder (docs/plans/side-apps.md
#                                       section 4, docs/plans/native-saver.md). Redone at each boot by the guard, which also stages the copy
#                                       again after the side app, Lumen's pictures or the fonts change. Refuses the old web side app.
#   sh home-setup.sh saver-mount off    back to LG's screensaver.
#   sh home-setup.sh retire-web         uninstalls the web Lumen and its Guide and Quick Settings, once Lumen Native is installed. Home and
#                                       power-on move to Lumen Native first if they named the web Lumen. bootd reads its copy only at a full
#                                       restart, so while it still names the web Lumen the uninstall waits for the guard at the next restart:
#                                       a switch-on that asks for a missing app opens LG's Apps store on an error page instead.
#   sh home-setup.sh overlay <feature> on|off
#                                       switches one of Lumen Overlay's features (guide, quick, saver, dock; docs/plans/one-overlay.md) on or
#                                       off. Writes only the flag watch.sh reads (overlay-<feature>-off); nothing is installed or removed.
#   sh home-setup.sh retire-side        uninstalls the old side apps (Lumen Guide, Quick Settings and Screensaver), once Lumen Overlay is
#                                       installed. The guard does it too.
#   sh home-setup.sh shield-pointer on|off|reconnect
#                                       enables/disables the Shield pointer bridge (shield-pointer.py) or retries its Shield ADB bootstrap.
#   sh home-setup.sh guard              run at each boot (and each TV scripts restart) by 60-homehook: undoes the mounts if no Lumen
#                                       build is installed, mounts them again, and removes the power-on copy if a firmware update
#                                       changed LG's own file.
#
# Nothing here changes LG's own files: the mount only covers them. Every change is logged to /tmp/homehook.log and can be undone with the
# "off" commands, or by hand:
#   rm -f /var/luna/preferences/bootd.json; reboot
#   rm -f /var/lib/homehook/home-mount; reboot
#   rm -f /var/lib/homehook/saver-mount; reboot
export PATH="/bin:/sbin:/usr/bin:/usr/sbin:$PATH"

HH="${HH:-/var/lib/homehook}"
APPS="${APPS:-/media/developer/apps/usr/palm/applications}"
ME="com.samrenfrew.lumen.native com.samrenfrew.lumen com.samrenfrew.lumen.dev"
LGHOME=com.webos.app.home
STOCK="${STOCK:-/etc/palm/bootd.json}"
OVERRIDE="${OVERRIDE:-/var/luna/preferences/bootd.json}"
BOOTD_BIN="${BOOTD_BIN:-/usr/sbin/bootd}"
OVR_SUM="$HH/bootd-override.md5"     # the sum of the copy we wrote: a copy with another sum is someone else's and is left alone
STOCK_SUM="$HH/bootd-stock.md5"      # LG's file when we wrote the copy: if it changes (firmware update), the copy goes
HOME_BACKUP="$HH/defaultApps.backup.json"
LGHOME_DIR="${LGHOME_DIR:-/usr/palm/applications/$LGHOME}"
STAND_IN="$HH/home-app"               # the stand-in Home app, mounted over LG Home's folder
TAKEOVER="$HH/home-mount"          # holds the Lumen id while the takeover is on; the guard mounts again at each boot
LGSAVER=com.webos.app.screensaver
LGSAVER_DIR="${LGSAVER_DIR:-/usr/palm/applications/$LGSAVER}"
OVERLAY=com.samrenfrew.lumen.native.overlay
OLD_SIDE="com.samrenfrew.lumen.native.guide com.samrenfrew.lumen.native.quick com.samrenfrew.lumen.native.saver"
OVERLAY_FEATURES="guide quick saver dock banner"
INPUT_BANNER_SRC="/usr/palm/applications/com.webos.app.inputcommon/qml/UserInterfaceLayer/Containers/MainViewLayer/InputBanner/InputBanner.qml"
INPUT_BANNER_COPY="$HH/input-banner/InputBanner.qml"
INPUT_BANNER_STOCK="$HH/input-banner/InputBanner.stock.qml"
INPUT_BANNER_OLD="/usr/palm/applications/com.webos.app.inputcommon/qml/Interfaces/InputBannerInterfaces/InputBannerController.qml"
BANNER_MOUNT_STAMP=/tmp/homehook-banner-mounted
STALE_INPUTS=/tmp/homehook-stale-inputs
STALE_REREAD=/tmp/homehook-stale-reread
EXT_INPUT_APPS="com.webos.app.hdmi1 com.webos.app.hdmi2 com.webos.app.hdmi3 com.webos.app.hdmi4 com.webos.app.externalinput.av1 com.webos.app.externalinput.av2 com.webos.app.externalinput.component"
HDMI_SPLASH_DIR="$HH/hdmi-splash"
SAVER=com.samrenfrew.lumen.native.saver   # or Lumen Overlay when installed, which is the screensaver when launched with no mode
SAVER_MAIN=lumen-saver
[ -d "$APPS/com.samrenfrew.lumen.native.overlay" ] && SAVER=com.samrenfrew.lumen.native.overlay && SAVER_MAIN=lumen-overlay
NATIVE=com.samrenfrew.lumen.native
WEB="com.samrenfrew.lumen com.samrenfrew.lumen.guide com.samrenfrew.lumen.quick"
RETIRE="$HH/retire-web"              # there while the web Lumen waits for a restart to be uninstalled
SAVER_COPY="$HH/saver-app"           # the side app with LG's screensaver id, mounted over LG's screensaver folder
SAVER_FLAG="$HH/saver-mount"         # there while the screensaver mount is on; the guard mounts again at each boot
AERIAL_COPY="$HH/aerial-app"         # Lumen's Aerial video screensaver web app, mounted over LG's screensaver folder
AERIAL_FLAG="$HH/aerial-saver"       # there while Aerial screensaver is enabled
NOSIGNAL_FLAG="$HH/aerial-nosignal"  # there while Aerial No HDMI Signal replacement is enabled
LGVIDEOADS=com.webos.app.videoads
LGVIDEOADS_DIR="${LGVIDEOADS_DIR:-/usr/palm/applications/$LGVIDEOADS}"
AERIAL_VIDEOCOPY="$HH/aerial-videoads"
NOSIGNAL_APP=com.samrenfrew.lumen.nosignal
BT_RECONNECT_FLAG="$HH/no-bt-reconnect"   # suppresses webOS's "connect to previously connected Bluetooth device again?" prompt
BT_AUDIO_DB="${BT_AUDIO_DB:-/var/lib/bluetooth-audio/paired_audio_device_list.json}"
KEYBINDS="${KEYBINDS:-}"
NOMUTE_APP=org.webosbrew.inputhook.nomute
UNFUCK_MUTE_FLAG="$HH/unfuck-mute"        # disables hold-Vol-Down mute (via Input Hook NoMute) and maps Mute toggle to AI button (428)
REMOTE_BINDS="$HH/remote-binds.json"      # Lumen's remapped remote app buttons (uinput_code -> appId or "disable")
MUTE_SCRIPT="$HH/mute.sh"
BLOCK_SCHEMA=/etc/palm/schemas/sam/applicationManager.blockSystemApp.schema
LOADED="${LOADED:-/tmp/lumen-poweron.loaded}"   # what bootd read at this boot (written once per boot by the guard): an app id or "off"
REASONS="remoteKey localKey micomPower wakeOnLan wakeOnWiFi"
LOG="${LOG:-/tmp/homehook.log}"
LUNA="${LUNA:-luna-send}"

log () { echo "$(date +%T) home-setup: $*" >> "$LOG"; }
say () { echo "$*"; log "$*"; }
sum () { md5sum "$1" 2>/dev/null | cut -d ' ' -f 1; }
installed () { [ -f "$APPS/$1/appinfo.json" ]; }
queue_unique () {
  [ -f "$1" ] && grep -qxF "$2" "$1" 2>/dev/null && return 0
  printf '%s\n' "$2" >> "$1"
}

# the Lumen build to point at: $1 if given (must be one of ME), else the stable build if installed, else the dev build
target () {
  if [ -n "$1" ]; then
    for id in $ME; do [ "$1" = "$id" ] && installed "$id" && { echo "$id"; return 0; }; done
    return 1
  fi
  for id in $ME; do installed "$id" && { echo "$id"; return 0; }; done
  return 1
}
any_lumen () { for id in $ME; do installed "$id" && return 0; done; [ ! -d "$APPS" ]; }   # no apps folder (not mounted yet) counts as installed

ours () { [ -s "$OVERRIDE" ] && [ -f "$OVR_SUM" ] && [ "$(sum "$OVERRIDE")" = "$(cat "$OVR_SUM")" ]; }

home_app () {   # the app general.defaultApps.home names, or ''
  $LUNA -n 1 luna://com.webos.settingsservice/getSystemSettings '{"category":"general","keys":["defaultApps"]}' 2>/dev/null \
    | tr -d '\n' | sed -n 's/.*"defaultApps": *{[^}]*"home": *"\([^"]*\)".*/\1/p'
}
# the takeover is in place: LG Home's folder is the stand-in's
mounted () { [ "$(stat -c %d:%i "$LGHOME_DIR" 2>/dev/null)" = "$(stat -c %d:%i "$STAND_IN" 2>/dev/null)" ] && [ -d "$STAND_IN" ]; }
# the app Home opens: the takeover's Lumen while mounted, else the system setting
home_now () { if mounted; then cat "$TAKEOVER" 2>/dev/null; else home_app; fi; }
app_category () {   # the appCategory array the app manager has for $1, as printed
  $LUNA -n 1 luna://com.webos.service.applicationmanager/getAppInfo "{\"id\":\"$1\",\"properties\":[\"id\",\"appCategory\"]}" 2>/dev/null \
    | tr -d '\n ' | sed -n 's/.*"appCategory":\(\[[^]]*\]\).*/\1/p'
}

do_check () {
  echo "== Lumen builds installed"
  for id in $ME; do installed "$id" && echo "  $id: yes, appCategory $(app_category "$id")" || echo "  $id: no"; done
  echo "  LG Home ($LGHOME) appCategory: $(app_category "$LGHOME")"
  echo "== Native Home (takeover)"
  if [ -f "$BLOCK_SCHEMA" ]; then echo "  blockSystemApp: yes"; else echo "  blockSystemApp: NO (native-home on will refuse)"; fi
  echo "  LG Home process: $(lghome_pids)"
  mounted && echo "  mounted: yes, opens $(cat "$TAKEOVER" 2>/dev/null)" || echo "  mounted: no"
  echo "  general.defaultApps.home: $(home_app)"
  echo "== Power-on app (bootd)"
  if grep -q "$OVERRIDE" "$BOOTD_BIN" 2>/dev/null; then echo "  bootd names $OVERRIDE: yes"; else echo "  bootd names $OVERRIDE: NO (this method will not work here)"; fi
  if grep -q firstAppByPowerOnReason "$STOCK" 2>/dev/null; then echo "  $STOCK has firstAppByPowerOnReason: yes"; else echo "  $STOCK has firstAppByPowerOnReason: NO (this method will not work here)"; fi
  if command -v node >/dev/null 2>&1; then echo "  node: yes (needed to write the copy)"; else echo "  node: NO (power-on on will refuse)"; fi
  echo "  LG's table:"
  if command -v node >/dev/null 2>&1; then
    node -e 'var t=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).common.firstAppByPowerOnReason;Object.keys(t).forEach(function(k){console.log("    "+k+": "+t[k])})' "$STOCK" 2>&1
  else grep -A15 firstAppByPowerOnReason "$STOCK" | sed 's/^/    /'; fi
  [ -f "$OVERRIDE" ] && { ours && echo "  a copy is in place (ours)" || echo "  a copy is in place that is NOT ours: power-on on will refuse"; }
  echo "  last power-on reason: $($LUNA -n 1 luna://com.webos.service.tvpower/power/getPowerOnReason '{}' 2>&1 | tr -d '\n')"
  echo "  bootd's loaded copy is only read at a full restart; status shows what is on disk."
}

do_status () {
  echo "native-home: $(home_now)$(mounted && echo ' (takeover mounted)')"
  if ours; then
    echo "power-on: $(override_app) (ours; from the next full restart if just set)"
  elif [ -f "$OVERRIDE" ]; then echo "power-on: a copy that is not ours is in place"
  else echo "power-on: off (LG's own table)"; fi
  if saver_mounted; then echo "saver-mount: on"; elif [ -f "$SAVER_FLAG" ]; then echo "saver-mount: asked for, not in place"; else echo "saver-mount: off"; fi
}

override_app () { tr -d '\n' < "$OVERRIDE" 2>/dev/null | sed -n 's/.*"remoteKey" *: *"\([^"]*\)".*/\1/p'; }

# key=value lines: home (the Home app now), native (ok, or why it cannot be set), poweron (an app id, off or foreign),
# poweron_support (ok, or why not), poweron_loaded (what bootd read at this boot: an app id, off, or unknown when the guard has not run)
do_state () {
  echo "home=$(home_now)"
  if ! target >/dev/null; then echo native=no-lumen
  elif [ ! -f "$BLOCK_SCHEMA" ]; then echo native=no-block
  elif [ ! -d "$LGHOME_DIR" ]; then echo native=no-lghome
  else echo native=ok; fi
  if ours; then echo "poweron=$(override_app)"; elif [ -f "$OVERRIDE" ]; then echo poweron=foreign; else echo poweron=off; fi
  if ! grep -q "$OVERRIDE" "$BOOTD_BIN" 2>/dev/null; then echo poweron_support=no-bootd
  elif ! grep -q firstAppByPowerOnReason "$STOCK" 2>/dev/null; then echo poweron_support=no-table
  elif ! command -v node >/dev/null 2>&1; then echo poweron_support=no-node
  else echo poweron_support=ok; fi
  echo "poweron_loaded=$(cat "$LOADED" 2>/dev/null || echo unknown)"
  # saver: on (mounted and the app manager has it), off, or broken (asked for but not in place)
  if saver_mounted && [ "$(sam_type "$LGSAVER")" = native ]; then echo saver=on
  elif [ -f "$SAVER_FLAG" ]; then echo saver=broken
  else echo saver=off; fi
  for f in $OVERLAY_FEATURES; do if [ -f "$HH/overlay-$f-off" ]; then echo "overlay_$f=off"; else echo "overlay_$f=on"; fi; done
  if [ -f "$BT_RECONNECT_FLAG" ]; then echo bt_reconnect_suppress=on; else echo bt_reconnect_suppress=off; fi
  if [ -f "$UNFUCK_MUTE_FLAG" ]; then echo unfuck_mute=on; else echo unfuck_mute=off; fi
  if installed "$NOMUTE_APP"; then echo inputhook_nomute=on; else echo inputhook_nomute=off; fi
  if [ -f "$AERIAL_FLAG" ] && aerial_mounted; then echo aerial_saver=on; else echo aerial_saver=off; fi
  if [ -f "$NOSIGNAL_FLAG" ]; then echo aerial_nosignal=on; else echo aerial_nosignal=off; fi
  if [ -f "$HH/shield-pointer" ]; then echo shield_pointer=on; else echo shield_pointer=off; fi
  if shield_pointer_running; then echo shield_pointer_running=yes; else echo shield_pointer_running=no; fi
  echo "shield_pointer_link=$(shield_pointer_link_state)"
}

shield_pointer_pids () {
  for f in $(grep -alF "shield-pointer" /proc/[0-9]*/cmdline 2>/dev/null); do
    p=${f%/cmdline}
    cmd=$({ tr '\0' ' ' < "$f"; } 2>/dev/null)
    case "$cmd" in
      *shield-pointer.sh*|*shield-pointer.py*) echo "${p#/proc/}" ;;
    esac
  done
}

stray_pointer_bridge_pids () {
  for f in $(grep -alF "lg_pointer_bridge.py" /proc/[0-9]*/cmdline 2>/dev/null); do
    p=${f%/cmdline}
    cmd=$({ tr '\0' ' ' < "$f"; } 2>/dev/null)
    case "$cmd" in
      *python*lg_pointer_bridge.py*) echo "${p#/proc/}" ;;
    esac
  done
}

all_pointer_pids () { shield_pointer_pids; stray_pointer_bridge_pids; }
shield_pointer_running () { [ -n "$(shield_pointer_pids)" ]; }

shield_pointer_link_state () {
  if shield_pointer_running; then
    st=$(cat /tmp/shield-pointer.state 2>/dev/null | tr -d ' \n\r')
    case "$st" in ok|down) echo "$st" ;; *) echo down ;; esac
  else
    if [ ! -f "$HH/shield-adbkey" ]; then echo no-key; else echo down; fi
  fi
}

stop_stray_pointer_bridge () {
  pids=$(stray_pointer_bridge_pids)
  [ -n "$pids" ] || return 0
  kill -TERM $pids 2>/dev/null
  i=0
  while [ $i -lt 15 ] && [ -n "$(stray_pointer_bridge_pids)" ]; do
    sleep 0.2 2>/dev/null || sleep 1
    i=$((i + 1))
  done
  pids=$(stray_pointer_bridge_pids)
  [ -n "$pids" ] && kill -KILL $pids 2>/dev/null
  return 0
}

shield_pointer_on () {
  touch "$HH/shield-pointer"
  stop_stray_pointer_bridge
  if ! shield_pointer_running; then
    [ -x "$HH/shield-pointer.sh" ] || { say "Shield pointer: $HH/shield-pointer.sh is not installed"; return 1; }
    setsid nohup "$HH/shield-pointer.sh" </dev/null >/dev/null 2>&1 &
    i=0
    while [ $i -lt 15 ] && ! shield_pointer_running; do
      sleep 0.1 2>/dev/null || sleep 1
      i=$((i + 1))
    done
  fi
  sleep 0.3 2>/dev/null || sleep 1
  st=$(cat /tmp/shield-pointer.state 2>/dev/null | tr -d ' \n\r')
  if [ "$st" != ok ] && command -v python3 >/dev/null 2>&1 && [ -f "$HH/shield-pointer.py" ]; then
    out=$(python3 "$HH/shield-pointer.py" --bootstrap-only 2>&1)
    [ -n "$out" ] && say "$out"
    sleep 0.2 2>/dev/null || true
  fi
  say "Shield pointer on ($(shield_pointer_link_state))"
  return 0
}

shield_pointer_off () {
  rm -f "$HH/shield-pointer"
  pids=$(all_pointer_pids)
  [ -n "$pids" ] && kill -TERM $pids 2>/dev/null
  i=0
  while [ $i -lt 15 ] && [ -n "$(all_pointer_pids)" ]; do
    sleep 0.2 2>/dev/null || sleep 1
    i=$((i + 1))
  done
  pids=$(all_pointer_pids)
  [ -n "$pids" ] && kill -KILL $pids 2>/dev/null
  rm -f /tmp/shield-pointer.state
  say "Shield pointer off"
}

shield_pointer_reconnect () {
  command -v python3 >/dev/null 2>&1 || { echo "Shield ADB failed: python3 not found"; return 1; }
  [ -f "$HH/shield-pointer.py" ] || { echo "Shield ADB failed: shield-pointer.py not installed"; return 1; }
  out=$(python3 "$HH/shield-pointer.py" --bootstrap-only 2>&1)
  rc=$?
  if [ -n "$out" ]; then echo "$out"; log "shield-pointer: $out"; fi
  return $rc
}

lghome_pids () {   # LG's own Home: the Flutter runner given its id (webOS 25), or its own program on older firmware
  for p in /proc/[0-9]*; do
    case "$({ tr '\0' ' ' < "$p/cmdline"; } 2>/dev/null)" in
      "/usr/bin/flutter-client -i $LGHOME"*|"/usr/bin/$LGHOME"*) echo "${p#/proc/}" ;;
    esac
  done
}

# the app manager reads an appinfo.json only when it scans: blocking and releasing one app ($1, else LG Home) makes it read that app
# again, without a restart
reread () {
  a="${1:-$LGHOME}"
  f=; grep -q forceBlockSystemApp "$BLOCK_SCHEMA" 2>/dev/null && f=',"forceBlockSystemApp":false'
  $LUNA -n 1 -w 8000 luna://com.webos.applicationManager/blockSystemApp "{\"id\":\"$a\"$f}" </dev/null >/dev/null 2>&1
  # always released, even after a refused block: an app left blocked cannot launch
  for i in 1 2 3; do
    if $LUNA -n 1 -w 8000 luna://com.webos.applicationManager/releaseBlockSystemApp "{\"id\":\"$a\"}" </dev/null 2>/dev/null | grep -q '"returnValue": *true'; then
      return 0
    fi
    sleep 1
  done
  return 1
}

# input apps (hdmi1..4, livetv) sit in listLaunchPoints, so blockSystemApp requires forceBlockSystemApp:true; callers restore launchPoints right after
reread_force () {
  a="$1"
  f=; grep -q forceBlockSystemApp "$BLOCK_SCHEMA" 2>/dev/null && f=',"forceBlockSystemApp":true'
  $LUNA -n 1 -w 8000 luna://com.webos.applicationManager/blockSystemApp "{\"id\":\"$a\"$f}" </dev/null >/dev/null 2>&1
  for i in 1 2 3; do
    if $LUNA -n 1 -w 8000 luna://com.webos.applicationManager/releaseBlockSystemApp "{\"id\":\"$a\"}" </dev/null 2>/dev/null | grep -q '"returnValue": *true'; then
      return 0
    fi
    sleep 1
  done
  return 1
}
sam_type () { $LUNA -n 1 -w 8000 luna://com.webos.applicationManager/getAppInfo "{\"id\":\"${1:-$LGHOME}\"}" 2>/dev/null | tr -d '\n ' | sed -n 's/.*"type":"\([^"]*\)".*/\1/p'; }

# the stand-in: a blank page under LG Home's id that opens Lumen whenever it is shown, so Lumen stays one app
stage () {
  mkdir -p "$STAND_IN" || return 1
  [ -f "$STAND_IN/icon.png" ] || cp "$LGHOME_DIR/icon.png" "$STAND_IN/icon.png" 2>/dev/null
  cat > "$STAND_IN/appinfo.json" <<EOF
{
  "id": "$LGHOME",
  "version": "1.0.0",
  "vendor": "Lumen",
  "type": "web",
  "main": "index.html",
  "title": "Home",
  "icon": "icon.png",
  "iconColor": "#000000",
  "bgColor": "#000000",
  "resolution": "1920x1080",
  "visible": false,
  "disableBackHistoryAPI": true,
  "noSplashOnLaunch": true,
  "spinnerOnLaunch": false,
  "appCategory": ["home"],
  "requiredPermissions": ["applications", "applications.launcher", "applications.operation", "applications.internal"]
}
EOF
  cat > "$STAND_IN/index.html" <<EOF
<!doctype html><html><head><meta charset="utf-8"><style>html,body{margin:0;background:#000}</style></head><body><script>
function lumen () { try { var b = new PalmServiceBridge(); b.onservicecallback = function () {}; b.call("luna://com.webos.applicationManager/launch", JSON.stringify({id: "$1"})); } catch (e) {} }
// a hidden launch opens nothing; the preload manager's launches of Home still show, so watch.sh keeps Home off its list
// Home over Lumen: the first launch lands before this window shows, so it covers Lumen; ask again while still on top
var tries = 0, timer = 0;
function again () { timer = 0; if (document.hidden || ++tries > 6) return; lumen(); timer = setTimeout(again, 500); }
function shown () { if (document.hidden) return; lumen(); tries = 0; if (!timer) timer = setTimeout(again, 500); }
shown(); document.addEventListener("webOSRelaunch", shown, true); document.addEventListener("visibilitychange", shown);
</script></body></html>
EOF
}

# mount the stand-in, have the app manager read it, then stop LG's Home so the next Home opens the stand-in
take () {
  stage "$1" || { say "native-home: could not write the stand-in"; return 1; }
  mounted || mount --bind "$STAND_IN" "$LGHOME_DIR" || { say "native-home: the mount failed"; return 1; }
  reread
  if [ "$(sam_type)" != web ]; then give_back; say "native-home: the app manager did not take the stand-in; LG Home is back"; return 1; fi
  for pid in $(lghome_pids); do kill "$pid" 2>/dev/null; done
  return 0
}

give_back () {
  if mounted; then umount "$LGHOME_DIR" 2>/dev/null || umount -l "$LGHOME_DIR" 2>/dev/null; fi
  reread
  $LUNA -n 1 luna://com.palm.webappmanager/killApp "{\"appId\":\"$LGHOME\"}" >/dev/null 2>&1   # the stand-in's page, if it runs
}

native_on () {
  t=$(target "$1") || { say "native-home: no Lumen build installed${1:+ as $1}"; return 1; }
  [ -f "$BLOCK_SCHEMA" ] || { say "native-home: this TV has no blockSystemApp, so the app manager cannot be made to read the stand-in"; return 1; }
  [ -d "$LGHOME_DIR" ] || { say "native-home: no $LGHOME_DIR on this TV"; return 1; }
  take "$t" || return 1
  echo "$t" > "$TAKEOVER"; sync
  say "native-home on ($t): Home, Exit and Back out of an app open $t"
}

native_off () {
  rm -f "$TAKEOVER"; sync
  give_back
  # the earlier method (general.defaultApps.home) did nothing on this TV; clear it if a build of ours still has it
  case " $ME " in *" $(home_app) "*)
    $LUNA -n 1 luna://com.webos.settingsservice/setSystemSettings "{\"category\":\"general\",\"settings\":{\"defaultApps\":{\"home\":\"$LGHOME\"}}}" >/dev/null 2>&1 ;;
  esac
  say "native-home off: LG Home is back ($(sam_type))"
}

foreground () { $LUNA -n 1 luna://com.webos.applicationManager/getForegroundAppInfo '{}' </dev/null 2>/dev/null | sed -n 's/.*"appId": *"\([^"]*\)".*/\1/p'; }

lg_home () {
  if mounted; then
    touch /tmp/allow_lg_home
    give_back
    if [ "$(sam_type)" = web ]; then take "$(target "$(cat "$TAKEOVER")" || target)"; say "lg-home: the app manager kept the stand-in, so LG Home cannot open"; return 1; fi
    setsid sh "$0" lg-home-return </dev/null >/dev/null 2>&1 &
  fi
  $LUNA -n 1 luna://com.webos.applicationManager/launch "{\"id\":\"$LGHOME\"}" >/dev/null 2>&1
  say "lg-home: LG Home opened"
}

lg_home_return () {
  seen=0
  while [ -f "$TAKEOVER" ] && ! mounted; do
    app=$(foreground)
    [ "$app" = "$LGHOME" ] && seen=1
    [ "$seen" = 1 ] && [ -n "$app" ] && [ "$app" != "$LGHOME" ] && break
    sleep 2
  done
  [ -f "$TAKEOVER" ] && ! mounted && t=$(target "$(cat "$TAKEOVER")" || target) && take "$t" && log "lg-home: left LG Home, so the Home takeover is mounted again ($t)"
}

# ---- Lumen Screensaver in LG's screensaver's place (docs/plans/side-apps.md section 4) ----

saver_mounted () { [ -d "$SAVER_COPY" ] && [ "$(stat -c %d:%i "$LGSAVER_DIR" 2>/dev/null)" = "$(stat -c %d:%i "$SAVER_COPY" 2>/dev/null)" ]; }
saver_up () { $LUNA -n 1 -w 4000 luna://com.webos.service.tvpower/power/getPowerState '{}' 2>/dev/null | grep -q '"Screen Saver"'; }
# the files a staged copy carries besides the side app's: Lumen's bundled wallpaper pictures (not their -bg copies; local:<n> is
# photos/default-<n>.jpg) and the SF fonts, which the screensaver's jail cannot read where they are
saver_extras () {
  lt=$(target) && for f in "$APPS/$lt"/wallpapers/default-*.jpg; do case "$f" in *-bg.jpg) ;; *) [ -f "$f" ] && echo "$f" ;; esac; done
  for f in "$HH"/fonts/sf*.ttf; do [ -f "$f" ] && echo "$f"; done
}
# one sum over the side app's files (not config/, which watch.sh keeps up to date) and the extras, so the copy is staged again only
# when one of them changed
saver_sum () { { (cd "$APPS/$SAVER" && find . -type f | grep -v '^\./config/' | sort | xargs -r md5sum); saver_extras | xargs -r md5sum; } | md5sum | cut -d ' ' -f 1; }
saver_fresh () { [ "$(saver_sum)" = "$(cat "$SAVER_COPY/.lumen-sum" 2>/dev/null)" ]; }
# the native side app; the old web one has saver.html instead of lumen-saver
saver_native () { [ -f "$APPS/$SAVER/$SAVER_MAIN" ]; }

# $1/config as watch.sh keeps it: Lumen's settings and Immich server (with their mtimes), and tv.json, the TV's language and clock
saver_config () {
  mkdir -p "$1/config" || return 1
  for f in "$HH/lumen-config.json" "$HH/immich.json"; do
    [ -f "$f" ] && cp "$f" "$1/config/" && chmod 644 "$1/config/${f##*/}" && touch -r "$f" "$1/config/${f##*/}"
  done
  loc=$($LUNA -n 1 luna://com.webos.settingsservice/getSystemSettings '{"keys":["localeInfo"]}' 2>/dev/null | sed -n 's/.*"UI": *"\([A-Za-z0-9-]*\)".*/\1/p')
  hh=$($LUNA -n 1 luna://com.webos.service.systemservice/getPreferences '{"keys":["timeFormat"]}' 2>/dev/null | sed -n 's/.*"timeFormat": *"HH\([0-9]*\)".*/\1/p')
  case "$hh" in 12|24) [ -n "$loc" ] && printf '{"locale":"%s","clock":"%sh"}\n' "$loc" "$hh" > "$1/config/tv.json" && chmod 644 "$1/config/tv.json" ;; esac
  return 0
}

# a fresh copy of the side app with LG's screensaver id, its config, Lumen's pictures and the fonts; written aside and moved in, and
# only while it is not mounted
saver_stage () {
  rm -rf "$SAVER_COPY.new"
  cp -r "$APPS/$SAVER" "$SAVER_COPY.new" || { rm -rf "$SAVER_COPY.new"; return 1; }
  cat > "$SAVER_COPY.new/appinfo.json" <<EOF
{
  "id": "$LGSAVER",
  "version": "3.0.0",
  "vendor": "Lumen",
  "type": "native",
  "main": "$SAVER_MAIN",
  "title": "Screen Saver",
  "icon": "",
  "visible": false,
  "transparent": true,
  "supportRollingScreenMode": true,
  "defaultWindowType": "screenSaver",
  "noSplashOnLaunch": true,
  "nativeLifeCycleInterfaceVersion": 2,
  "requiredPermissions": ["all"]
}
EOF
  saver_config "$SAVER_COPY.new" || { rm -rf "$SAVER_COPY.new"; return 1; }
  mkdir -p "$SAVER_COPY.new/photos"
  for f in $(saver_extras); do
    case "$f" in *.ttf) mkdir -p "$SAVER_COPY.new/fonts" && cp "$f" "$SAVER_COPY.new/fonts/" ;; *) cp "$f" "$SAVER_COPY.new/photos/" ;; esac \
      || { rm -rf "$SAVER_COPY.new"; return 1; }
  done
  saver_sum > "$SAVER_COPY.new/.lumen-sum"
  # the screensaver's jail keeps the folder itself bound, so the folder stays and only what is in it is replaced
  mkdir -p "$SAVER_COPY" && find "$SAVER_COPY" -mindepth 1 -maxdepth 1 -exec rm -rf {} + \
    && find "$SAVER_COPY.new" -mindepth 1 -maxdepth 1 -exec mv {} "$SAVER_COPY/" \; && rmdir "$SAVER_COPY.new"
}

saver_give_back () {
  if saver_mounted; then umount "$LGSAVER_DIR" 2>/dev/null || umount -l "$LGSAVER_DIR" 2>/dev/null; fi
  reread "$LGSAVER"
}

# idempotent: stages the copy if the side app changed, mounts it if it is not, and has the app manager read it if it still has LG's
saver_on () {
  installed "$SAVER" || { say "saver-mount: Lumen Screensaver is not installed"; return 1; }
  if ! saver_native; then
    saver_mounted && saver_give_back
    say "saver-mount: the installed Lumen Screensaver is the old web app; it stays an overlay until the native one is installed"; return 1
  fi
  [ -f "$BLOCK_SCHEMA" ] || { say "saver-mount: this TV has no blockSystemApp, so the app manager cannot be made to read the copy"; return 1; }
  [ -d "$LGSAVER_DIR" ] || { say "saver-mount: no $LGSAVER_DIR on this TV"; return 1; }
  if ! saver_fresh; then
    # the copy must not change under a screensaver that is up; the next guard run (boot or TV scripts restart) stages it
    if saver_mounted && saver_up; then say "saver-mount: the screensaver is up; the new copy waits for the next restart of the TV scripts"; return 0; fi
    if saver_mounted; then umount "$LGSAVER_DIR" 2>/dev/null || umount -l "$LGSAVER_DIR" 2>/dev/null; fi
    saver_stage || { say "saver-mount: could not write the copy"; saver_give_back; return 1; }
  fi
  saver_mounted || mount --bind "$SAVER_COPY" "$LGSAVER_DIR" || { say "saver-mount: the mount failed"; return 1; }
  [ "$(sam_type "$LGSAVER")" = native ] || reread "$LGSAVER"
  if [ "$(sam_type "$LGSAVER")" != native ]; then saver_give_back; say "saver-mount: the app manager did not take the copy; LG's screensaver is back"; return 1; fi
  touch "$SAVER_FLAG"; sync
  say "saver-mount on: the TV's screensaver is Lumen Screensaver ($(sed -n 's/.*"version": *"\([0-9.]*\)".*/\1/p' "$APPS/$SAVER/appinfo.json" | head -1))"
}

saver_off () {
  # nothing in place: no block and release, so Lumen can call this at every launch
  [ -f "$SAVER_FLAG" ] || saver_mounted || return 0
  rm -f "$SAVER_FLAG"; sync
  saver_give_back
  say "saver-mount off: LG's screensaver is back ($(sam_type "$LGSAVER"))"
}

# ---- Aerial video screensaver & No HDMI Signal (mounted over LG's screensaver) ----

aerial_mounted () { [ -d "$AERIAL_COPY" ] && [ "$(stat -c %d:%i "$LGSAVER_DIR" 2>/dev/null)" = "$(stat -c %d:%i "$AERIAL_COPY" 2>/dev/null)" ]; }
videoads_mounted () { [ -d "$AERIAL_VIDEOCOPY" ] && [ "$(stat -c %d:%i "$LGVIDEOADS_DIR" 2>/dev/null)" = "$(stat -c %d:%i "$AERIAL_VIDEOCOPY" 2>/dev/null)" ]; }

aerial_config () {
  mkdir -p "$1/config" || return 1
  loc=$($LUNA -n 1 luna://com.webos.settingsservice/getSystemSettings '{"keys":["localeInfo"]}' 2>/dev/null | sed -n 's/.*"UI": *"\([A-Za-z0-9-]*\)".*/\1/p')
  hh=$($LUNA -n 1 luna://com.webos.service.systemservice/getPreferences '{"keys":["timeFormat"]}' 2>/dev/null | sed -n 's/.*"timeFormat": *"HH\([0-9]*\)".*/\1/p')
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$HH/lumen-config.json" "$1/config/aerial.json" "$loc" "$hh" <<'PY' 2>>"$LOG"
import json, os, sys
src, dst, loc, hh = sys.argv[1:5]
c = {}
try:
    raw = json.load(open(src))
    c = raw.get('config', raw) if isinstance(raw, dict) else {}
except Exception:
    c = {}
cf = c.get('clockFormat', 'auto')
clock24 = True if cf == '24h' else (False if cf == '12h' else (hh != '12'))
out = {
    'quality': c.get('aerialQuality', '4k_sdr'),
    'clock': c.get('aerialClock', 'time_date'),
    'opacity': c.get('aerialOpacity', 'normal'),
    'clock24': clock24,
    'locale': loc or '',
}
tmp = dst + '.tmp'
with open(tmp, 'w') as f: json.dump(out, f)
os.chmod(tmp, 0o644)
os.replace(tmp, dst)
PY
  else
    printf '{"quality":"4k_sdr","clock":"time_date","opacity":"dim","clock24":%s,"locale":"%s"}\n' "$([ "$hh" = 12 ] && echo false || echo true)" "$loc" > "$1/config/aerial.json.tmp" \
      && chmod 644 "$1/config/aerial.json.tmp" && mv -f "$1/config/aerial.json.tmp" "$1/config/aerial.json"
  fi
}

aerial_stage_dir () {
  dir="$1"; app_id="$2"
  mkdir -p "$dir/fonts" "$dir/config" || return 1
  cp -f "$HH/aerial.html" "$dir/aerial.html" || return 1
  cp -f "$HH/aerial-videos.json" "$dir/aerial-videos.json" || return 1
  chmod 644 "$dir/aerial.html" "$dir/aerial-videos.json"
  for f in Roboto-Bold.ttf Roboto-Medium.ttf Roboto-Regular.ttf; do
    [ -f "$HH/$f" ] && cp -f "$HH/$f" "$dir/fonts/$f" && chmod 644 "$dir/fonts/$f"
  done
  cat > "$dir/appinfo.json" <<EOF
{
  "id": "$app_id",
  "version": "3.0.2",
  "vendor": "LG Electronics, Inc.",
  "type": "web",
  "main": "aerial.html",
  "title": "Screen Saver",
  "icon": "",
  "visible": false,
  "supportRollingScreenMode": true,
  "defaultWindowType": "screenSaver",
  "noSplashOnLaunch": true,
  "requiredPermissions": ["all"]
}
EOF
  chmod 644 "$dir/appinfo.json"
  aerial_config "$dir"
}

aerial_on () {
  [ -f "$HH/aerial.html" ] && [ -f "$HH/aerial-videos.json" ] || { say "aerial: scripts not installed yet"; return 1; }
  [ -f "$BLOCK_SCHEMA" ] || { say "aerial: this TV has no blockSystemApp"; return 1; }
  [ -d "$LGSAVER_DIR" ] || { say "aerial: no $LGSAVER_DIR on this TV"; return 1; }
  rm -f "$HH/ambient-screensaver" "$HH/no-screensaver" "$SAVER_FLAG"
  $LUNA -n 1 luna://com.webos.applicationManager/closeByAppId "{\"id\":\"$LGSAVER\"}" >/dev/null 2>&1
  if saver_mounted; then umount "$LGSAVER_DIR" 2>/dev/null || umount -l "$LGSAVER_DIR" 2>/dev/null; fi
  aerial_stage_dir "$AERIAL_COPY" "$LGSAVER" || { say "aerial: could not stage screensaver"; return 1; }
  aerial_mounted || mount --bind "$AERIAL_COPY" "$LGSAVER_DIR" || { say "aerial: mount failed"; return 1; }
  reread "$LGSAVER"
  if [ -d "$LGVIDEOADS_DIR" ]; then
    aerial_stage_dir "$AERIAL_VIDEOCOPY" "$LGVIDEOADS" && {
      videoads_mounted || mount --bind "$AERIAL_VIDEOCOPY" "$LGVIDEOADS_DIR" 2>/dev/null
      reread "$LGVIDEOADS"
    }
  fi
  touch "$AERIAL_FLAG"; sync
  say "Aerial screensaver enabled"
}

aerial_off () {
  rm -f "$AERIAL_FLAG" "$NOSIGNAL_FLAG"; sync
  if aerial_mounted; then umount "$LGSAVER_DIR" 2>/dev/null || umount -l "$LGSAVER_DIR" 2>/dev/null; reread "$LGSAVER"; fi
  if videoads_mounted; then umount "$LGVIDEOADS_DIR" 2>/dev/null || umount -l "$LGVIDEOADS_DIR" 2>/dev/null; reread "$LGVIDEOADS"; fi
  say "Aerial screensaver disabled"
}

aerial_nosignal_install () {
  [ -f "$HH/nosignal.pkg" ] || return 1
  if ! installed "$NOSIGNAL_APP"; then
    cp -f "$HH/nosignal.pkg" /tmp/lumen-nosignal.ipk || return 1
    $LUNA -w 60000 -i 'luna://com.webos.appInstallService/dev/install' '{"id":"com.ares.defaultName","ipkUrl":"/tmp/lumen-nosignal.ipk","subscribe":true}' >/dev/null 2>&1 & p=$!
    n=0; while [ $n -lt 45 ] && ! installed "$NOSIGNAL_APP"; do sleep 1; n=$((n+1)); done
    sleep 1; kill $p 2>/dev/null
    rm -f /tmp/lumen-nosignal.ipk
  fi
  installed "$NOSIGNAL_APP"
}

aerial_nosignal () {
  case "$1" in
    on)
      aerial_nosignal_install || { say "aerial-nosignal: could not install No Signal player"; return 1; }
      aerial_sync_config
      touch "$NOSIGNAL_FLAG"; sync
      say "Aerial No HDMI Signal enabled"
      ;;
    off)
      rm -f "$NOSIGNAL_FLAG"; sync
      say "Aerial No HDMI Signal disabled"
      ;;
    *) echo "usage: aerial-nosignal on|off"; return 2 ;;
  esac
}

aerial_sync_config () {
  for d in "$AERIAL_COPY" "$AERIAL_VIDEOCOPY" "$APPS/$NOSIGNAL_APP"; do
    [ -d "$d" ] || continue
    [ -f "$HH/aerial.html" ] && cp -f "$HH/aerial.html" "$d/aerial.html" && chmod 644 "$d/aerial.html"
    [ -f "$HH/aerial-videos.json" ] && cp -f "$HH/aerial-videos.json" "$d/aerial-videos.json" && chmod 644 "$d/aerial-videos.json"
    mkdir -p "$d/fonts"
    for f in Roboto-Bold.ttf Roboto-Medium.ttf Roboto-Regular.ttf; do
      [ -f "$HH/$f" ] && cp -f "$HH/$f" "$d/fonts/$f" && chmod 644 "$d/fonts/$f"
    done
    aerial_config "$d"
  done
}

aerial_test () {
  if ! aerial_mounted; then aerial_on || return 1; fi
  aerial_sync_config
  (sleep 0.6 2>/dev/null || sleep 1; $LUNA -n 1 luna://com.webos.applicationManager/launch "{\"id\":\"$LGSAVER\"}" >/dev/null 2>&1) </dev/null >/dev/null 2>&1 &
  say "Launching Aerial screensaver"
}

power_on () {
  t=$(target "$1") || { say "power-on: no Lumen build installed${1:+ as $1}"; return 1; }
  grep -q "$OVERRIDE" "$BOOTD_BIN" 2>/dev/null || { say "power-on: bootd on this TV does not read $OVERRIDE; nothing changed"; return 1; }
  grep -q firstAppByPowerOnReason "$STOCK" 2>/dev/null || { say "power-on: $STOCK has no firstAppByPowerOnReason table; nothing changed"; return 1; }
  command -v node >/dev/null 2>&1 || { say "power-on: no node on this TV to write the JSON safely; nothing changed"; return 1; }
  if [ -f "$OVERRIDE" ] && ! ours; then say "power-on: $OVERRIDE exists and is not ours; left alone"; return 1; fi
  new="$OVERRIDE.lumen-new"
  # LG's file with the power-on reasons pointed at Lumen; every other reason (casting, HDMI-CEC, timers) stays LG's
  node -e '
    var fs = require("fs"), a = process.argv;
    var o = JSON.parse(fs.readFileSync(a[1], "utf8"));
    if (!o.common || typeof o.common.firstAppByPowerOnReason !== "object") process.exit(3);
    a[4].split(" ").forEach(function (r) { o.common.firstAppByPowerOnReason[r] = a[3]; });
    fs.writeFileSync(a[2], JSON.stringify(o, null, 4) + "\n");
    JSON.parse(fs.readFileSync(a[2], "utf8"));
  ' "$STOCK" "$new" "$t" "$REASONS" 2>>"$LOG" || { rm -f "$new"; say "power-on: could not build the copy; nothing changed"; return 1; }
  # the sums reach storage before the copy is moved, so a power cut never leaves our copy without its sum
  sum "$new" > "$OVR_SUM" && sum "$STOCK" > "$STOCK_SUM" && sync && mv -f "$new" "$OVERRIDE" && sync \
    || { rm -f "$new"; say "power-on: writing the copy failed"; return 1; }
  say "power-on on ($t): written to $OVERRIDE. It starts working after a full restart (reboot)."
}

power_off () {
  rm -f "$OVERRIDE.lumen-new"
  if ours; then rm -f "$OVERRIDE" "$OVR_SUM" "$STOCK_SUM"; sync; say "power-on off: copy removed; the TV opens its last input from the next restart"
  elif [ -f "$OVERRIDE" ]; then say "power-on off: $OVERRIDE is not ours; left alone"
  else rm -f "$OVR_SUM" "$STOCK_SUM"; say "power-on off: nothing in place"; fi
}

do_guard () {
  # old Stadia watcher script from Lumen Native 3.3.0 and earlier
  rm -f "$HH/stadia.sh"
  # once per boot (/tmp is empty after a restart): note what bootd read, so Settings can say when a restart is still needed
  if [ ! -f "$LOADED" ]; then if ours; then override_app > "$LOADED"; else echo off > "$LOADED"; fi; fi
  # an empty copy (a power cut right after writing) is never valid
  if [ -f "$OVERRIDE" ] && [ ! -s "$OVERRIDE" ] && [ -f "$OVR_SUM" ]; then rm -f "$OVERRIDE" "$OVR_SUM" "$STOCK_SUM"; log "guard: empty power-on copy removed"; fi
  if ! any_lumen; then
    sleep 15   # a slow mount must not look like an uninstall
    if ! any_lumen; then
      log "guard: no Lumen build installed"
      ours && { rm -f "$OVERRIDE" "$OVR_SUM" "$STOCK_SUM"; sync; log "guard: power-on copy removed"; }
      { [ -f "$TAKEOVER" ] || mounted; } && native_off
      { [ -f "$SAVER_FLAG" ] || saver_mounted; } && saver_off
      input_banner_mounted && input_banner_off
      hdmi_splash_mounted && hdmi_splash_off
      return 0
    fi
  fi
  # HDMI mounts go up before the slow Home / screensaver loops, so a source is already covered when the TV settles at boot
  if installed "$OVERLAY" && [ ! -f "$HH/overlay-banner-off" ]; then
    input_banner_on >/dev/null 2>&1 || log "guard: input banner mount could not be put back"
    hdmi_splash_on >/dev/null 2>&1 || log "guard: hdmi splash mount could not be put back"
  else
    input_banner_mounted && input_banner_off >/dev/null 2>&1
    hdmi_splash_mounted && hdmi_splash_off >/dev/null 2>&1
  fi
  # the mount does not outlive a restart: put the takeover back once the app manager answers for LG Home (about 20 s into a boot)
  if [ -f "$TAKEOVER" ] && ! mounted; then
    i=0; while [ $i -lt 60 ] && [ -z "$(sam_type)" ]; do sleep 2; i=$((i + 1)); done
    t=$(target "$(cat "$TAKEOVER")") || t=$(target)
    if [ -n "$t" ] && take "$t"; then log "guard: Home takeover mounted again ($t)"; else log "guard: Home takeover could not be mounted again"; fi
  fi
  # the screensaver mount: put back after a restart, staged again after the side app or its extras changed, and undone if the side app is gone
  if [ -f "$SAVER_FLAG" ]; then
    if ! installed "$SAVER"; then saver_off; log "guard: Lumen Screensaver is not installed, so LG's screensaver is back"
    elif ! saver_mounted || ! saver_fresh; then
      i=0; while [ $i -lt 60 ] && [ -z "$(sam_type "$LGSAVER")" ]; do sleep 2; i=$((i + 1)); done
      saver_on >/dev/null || log "guard: the screensaver mount could not be put back"
    fi
  fi
  if installed "$OVERLAY" && old_side_left; then
    i=0; while [ $i -lt 60 ] && [ -z "$(sam_type "$OVERLAY")" ]; do sleep 2; i=$((i + 1)); done
    retire_side >/dev/null || log "guard: the old side apps could not be uninstalled yet"
  fi
  if [ -f "$RETIRE" ] && ! web_named "$(cat "$LOADED")"; then
    i=0; while [ $i -lt 60 ] && [ -z "$(sam_type "$NATIVE")" ]; do sleep 2; i=$((i + 1)); done
    retire_web_now >/dev/null || log "guard: the web Lumen could not be uninstalled yet"
  fi
  if ours && [ "$(sum "$STOCK")" != "$(cat "$STOCK_SUM" 2>/dev/null)" ]; then
    rm -f "$OVERRIDE" "$OVR_SUM" "$STOCK_SUM"; sync
    log "guard: LG's $STOCK changed (firmware update?): power-on copy removed; run power-on on again"
  fi
  if [ -f "$NOSIGNAL_FLAG" ] && ! installed "$NOSIGNAL_APP"; then
    aerial_nosignal_install >/dev/null 2>&1 || log "guard: could not install No Signal player"
  fi
  if [ -f "$AERIAL_FLAG" ]; then
    if ! aerial_mounted; then
      i=0; while [ $i -lt 60 ] && [ -z "$(sam_type "$LGSAVER")" ]; do sleep 2; i=$((i + 1)); done
      aerial_on >/dev/null || log "guard: Aerial screensaver mount could not be put back"
    else
      aerial_sync_config
    fi
  elif [ -f "$NOSIGNAL_FLAG" ]; then
    aerial_sync_config
  fi
  if [ -f "$BT_RECONNECT_FLAG" ]; then clear_bt_last_soundout; fi
  if [ -f "$UNFUCK_MUTE_FLAG" ] || [ -f "$REMOTE_BINDS" ]; then sync_remote_binds >/dev/null 2>&1; fi
}

web_named () { case " $WEB " in *" $1 "*) [ -n "$1" ] ;; *) false ;; esac; }

remove_app () {
  for service in dev/remove remove; do
    installed "$1" || return 0
    $LUNA -n 1 -w 30000 luna://com.webos.appInstallService/$service "{\"id\":\"$1\",\"subscribe\":false}" >/dev/null 2>&1
    i=0; while [ $i -lt 10 ] && installed "$1"; do sleep 1; i=$((i + 1)); done
  done
  ! installed "$1"
}

retire_web_now () {
  left=
  for id in $WEB; do remove_app "$id" || left="$left $id"; done
  [ -z "$left" ] || { say "retire-web: could not uninstall$left"; return 1; }
  rm -f "$RETIRE"; sync
  say "retire-web: the web Lumen, its Guide and its Quick Settings are uninstalled"
}

retire_web () {
  installed "$NATIVE" || { say "retire-web: Lumen Native is not installed, so the web Lumen stays"; return 1; }
  if web_named "$(cat "$TAKEOVER" 2>/dev/null)"; then native_on "$NATIVE" || return 1; fi
  if ours && web_named "$(override_app)"; then power_on "$NATIVE" || return 1; fi
  loaded=$(cat "$LOADED" 2>/dev/null)
  if [ -n "$loaded" ] && ! web_named "$loaded"; then retire_web_now; return; fi
  touch "$RETIRE"; sync
  say "retire-web: switching on opens the web Lumen until the TV restarts, so it is uninstalled at the next restart"
}

old_side_left () { for id in $OLD_SIDE; do installed "$id" && return 0; done; return 1; }

retire_side () {
  installed "$OVERLAY" || { say "retire-side: Lumen Overlay is not installed, so the old side apps stay"; return 1; }
  left=
  for id in $OLD_SIDE; do remove_app "$id" || left="$left $id"; done
  [ -z "$left" ] || { say "retire-side: could not uninstall$left"; return 1; }
  say "retire-side: the old Lumen Guide, Quick Settings and Screensaver are uninstalled; Lumen Overlay does all three"
}

input_banner_mounted () {
  [ -f "$INPUT_BANNER_COPY" ] && [ -f "$INPUT_BANNER_SRC" ] && [ "$(stat -c %d:%i "$INPUT_BANNER_SRC" 2>/dev/null)" = "$(stat -c %d:%i "$INPUT_BANNER_COPY" 2>/dev/null)" ]
}

input_banner_write () {
  INPUT_BANNER_CHANGED=0
  mkdir -p "$(dirname "$INPUT_BANNER_COPY")" || return 1
  if [ ! -f "$INPUT_BANNER_STOCK" ]; then
    if input_banner_mounted; then
      say "input-banner: no stock copy to build from while the banner is mounted"
      return 1
    fi
    cp -f "$INPUT_BANNER_SRC" "$INPUT_BANNER_STOCK" || return 1
    chmod 644 "$INPUT_BANNER_STOCK" 2>/dev/null
  fi
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$INPUT_BANNER_STOCK" "$INPUT_BANNER_COPY.tmp" <<'PY' 2>>"$LOG"
import re, sys
src, dst = sys.argv[1], sys.argv[2]
s = open(src, encoding='utf-8').read()
anchor = 'property var lastFocusButton: null'
idx = s.find(anchor)
if idx < 0:
    sys.stderr.write('input-banner: lastFocusButton anchor not found\n')
    sys.exit(1)
line_start = s.rfind('\n', 0, idx) + 1
ind = re.match(r'[ \t]*', s[line_start:idx]).group(0)
block = '\n'.join([
    ind + 'property string lumenLastKey: ""',
    ind + 'property double lumenLastMs: 0',
    ind + 'function lumenIsReplaced (b) {',
    ind + '    return !!(b && (b.isLaunchingBanner || b.isZappingBanner));',
    ind + '}',
    ind + 'opacity: (!interfaces[C.NAME_INBANNER] || lumenIsReplaced(interfaces[C.NAME_INBANNER]) || !interfaces[C.NAME_INBANNER].isViewVisible) ? 0 : 1',
    ind + 'Component.onCompleted: lumenReplaceBanner()',
    ind + 'Connections {',
    ind + '    target: interfaces[C.NAME_INBANNER]',
    ind + '    onIsLaunchingBannerChanged: lumenReplaceBanner();',
    ind + '    onIsZappingBannerChanged: lumenReplaceBanner();',
    ind + '    onIsViewVisibleChanged: lumenReplaceBanner();',
    ind + '}',
    ind + 'Timer {',
    ind + '    id: lumenHideTimer',
    ind + '    interval: 0',
    ind + '    repeat: false',
    ind + '    onTriggered: {',
    ind + '        let b = interfaces[C.NAME_INBANNER];',
    ind + '        if (lumenIsReplaced(b)) {',
    ind + '            b.hide();',
    ind + '        }',
    ind + '    }',
    ind + '}',
    ind + 'function lumenReplaceBanner () {',
    ind + '    let b = interfaces[C.NAME_INBANNER];',
    ind + '    if (!b || !lumenIsReplaced(b) || !b.isViewVisible) {',
    ind + '        return;',
    ind + '    }',
    ind + '    if (!lumenHideTimer.running) {',
    ind + '        let ext = interfaces[C.NAME_EXTDEVCTRL];',
    ind + '        let label = (ext && ext._inputLabel) ? ext._inputLabel : "";',
    ind + '        let dev = (ext && ext.getDeviceName) ? ext.getDeviceName() : "";',
    ind + '        let text = (label && label !== "") ? label : dev;',
    ind + '        let appId = systemProperties.appId;',
    ind + '        let key = appId + "|" + text;',
    ind + '        let nowMs = Date.now();',
    ind + '        if (!(key === lumenLastKey && (nowMs - lumenLastMs) < 350)) {',
    ind + '            lumenLastKey = key;',
    ind + '            lumenLastMs = nowMs;',
    ind + '            if (text && text !== "" && interfaces[C.NAME_COMMON]) {',
    ind + '                interfaces[C.NAME_COMMON].launchApp({',
    ind + '                    "id": "com.samrenfrew.lumen.native.overlay",',
    ind + '                    "params": {',
    ind + '                        "mode": "banner",',
    ind + '                        "label": text,',
    ind + '                        "appId": appId',
    ind + '                    }',
    ind + '                });',
    ind + '            }',
    ind + '        }',
    ind + '        lumenHideTimer.restart();',
    ind + '    }',
    ind + '}',
])
line_end = s.find('\n', idx)
if line_end < 0:
    line_end = len(s)
s = s[:line_end] + '\n' + block + s[line_end:]
m = re.search(r'onVisibleChanged[ \t]*:[ \t]*\{', s)
if not m:
    sys.stderr.write('input-banner: onVisibleChanged anchor not found\n')
    sys.exit(1)
line_start = s.rfind('\n', 0, m.start()) + 1
ind = re.match(r'[ \t]*', s[line_start:m.start()]).group(0)
s = s[:m.end()] + '\n' + ind + '    if (visible) { lumenReplaceBanner(); }' + s[m.end():]
with open(dst, 'w', encoding='utf-8') as f:
    f.write(s)
PY
  elif command -v node >/dev/null 2>&1; then
    node - "$INPUT_BANNER_STOCK" "$INPUT_BANNER_COPY.tmp" <<'JS' 2>>"$LOG"
const fs = require('fs');
const [src, dst] = process.argv.slice(2);
let s = fs.readFileSync(src, 'utf8');
const anchor = 'property var lastFocusButton: null';
let idx = s.indexOf(anchor);
if (idx < 0) { console.error('input-banner: lastFocusButton anchor not found'); process.exit(1); }
let lineStart = s.lastIndexOf('\n', idx - 1) + 1;
let ind = (s.slice(lineStart, idx).match(/^[ \t]*/) || [''])[0];
let block = [
  'property string lumenLastKey: ""',
  'property double lumenLastMs: 0',
  'function lumenIsReplaced (b) {',
  '    return !!(b && (b.isLaunchingBanner || b.isZappingBanner));',
  '}',
  'opacity: (!interfaces[C.NAME_INBANNER] || lumenIsReplaced(interfaces[C.NAME_INBANNER]) || !interfaces[C.NAME_INBANNER].isViewVisible) ? 0 : 1',
  'Component.onCompleted: lumenReplaceBanner()',
  'Connections {',
  '    target: interfaces[C.NAME_INBANNER]',
  '    onIsLaunchingBannerChanged: lumenReplaceBanner();',
  '    onIsZappingBannerChanged: lumenReplaceBanner();',
  '    onIsViewVisibleChanged: lumenReplaceBanner();',
  '}',
  'Timer {',
  '    id: lumenHideTimer',
  '    interval: 0',
  '    repeat: false',
  '    onTriggered: {',
  '        let b = interfaces[C.NAME_INBANNER];',
  '        if (lumenIsReplaced(b)) {',
  '            b.hide();',
  '        }',
  '    }',
  '}',
  'function lumenReplaceBanner () {',
  '    let b = interfaces[C.NAME_INBANNER];',
  '    if (!b || !lumenIsReplaced(b) || !b.isViewVisible) {',
  '        return;',
  '    }',
  '    if (!lumenHideTimer.running) {',
  '        let ext = interfaces[C.NAME_EXTDEVCTRL];',
  '        let label = (ext && ext._inputLabel) ? ext._inputLabel : "";',
  '        let dev = (ext && ext.getDeviceName) ? ext.getDeviceName() : "";',
  '        let text = (label && label !== "") ? label : dev;',
  '        let appId = systemProperties.appId;',
  '        let key = appId + "|" + text;',
  '        let nowMs = Date.now();',
  '        if (!(key === lumenLastKey && (nowMs - lumenLastMs) < 350)) {',
  '            lumenLastKey = key;',
  '            lumenLastMs = nowMs;',
  '            if (text && text !== "" && interfaces[C.NAME_COMMON]) {',
  '                interfaces[C.NAME_COMMON].launchApp({',
  '                    "id": "com.samrenfrew.lumen.native.overlay",',
  '                    "params": {',
  '                        "mode": "banner",',
  '                        "label": text,',
  '                        "appId": appId',
  '                    }',
  '                });',
  '            }',
  '        }',
  '        lumenHideTimer.restart();',
  '    }',
  '}',
].map(l => ind + l).join('\n');
let lineEnd = s.indexOf('\n', idx);
if (lineEnd < 0) lineEnd = s.length;
s = s.slice(0, lineEnd) + '\n' + block + s.slice(lineEnd);
let m = /onVisibleChanged[ \t]*:[ \t]*\{/.exec(s);
if (!m) { console.error('input-banner: onVisibleChanged anchor not found'); process.exit(1); }
lineStart = s.lastIndexOf('\n', m.index - 1) + 1;
ind = (s.slice(lineStart, m.index).match(/^[ \t]*/) || [''])[0];
s = s.slice(0, m.index + m[0].length) + '\n' + ind + '    if (visible) { lumenReplaceBanner(); }' + s.slice(m.index + m[0].length);
fs.writeFileSync(dst, s);
JS
  else
    say "input-banner: failed (no python3 or node)"
    return 1
  fi
  [ -f "$INPUT_BANNER_COPY.tmp" ] || return 1
  chmod 644 "$INPUT_BANNER_COPY.tmp"
  if [ -f "$INPUT_BANNER_COPY" ] && cmp -s "$INPUT_BANNER_COPY.tmp" "$INPUT_BANNER_COPY"; then
    rm -f "$INPUT_BANNER_COPY.tmp"
    INPUT_BANNER_CHANGED=0
    return 0
  fi
  if input_banner_mounted; then
    cat "$INPUT_BANNER_COPY.tmp" > "$INPUT_BANNER_COPY"
    rm -f "$INPUT_BANNER_COPY.tmp"
  else
    mv -f "$INPUT_BANNER_COPY.tmp" "$INPUT_BANNER_COPY"
  fi
  INPUT_BANNER_CHANGED=1
}

input_banner_reload_bg () {
  fg=$(foreground)
  for id in $EXT_INPUT_APPS; do
    if [ "$id" = "$fg" ]; then
      queue_unique "$STALE_INPUTS" "$id"
    else
      $LUNA -n 1 luna://com.webos.applicationManager/closeByAppId "{\"id\":\"$id\"}" >/dev/null 2>&1
    fi
  done
}

# Stops stale boot-time foreground HDMI processes: any input process older than the current banner mount is replaced or closed
input_banner_check_stale () {
  [ -f "$BANNER_MOUNT_STAMP" ] || return 0
  fg=$(foreground)
  for c in /proc/[0-9]*/cgroup; do
    [ -r "$c" ] || continue
    id=$(grep -oE 'com\.webos\.app\.(hdmi[0-9A-Za-z._-]*|externalinput\.[0-9A-Za-z._-]*)' "$c" 2>/dev/null | head -n 1)
    [ -n "$id" ] || continue
    pid=${c#/proc/}
    pid=${pid%/cgroup}
    [ -d "/proc/$pid" ] || continue
    [ "$BANNER_MOUNT_STAMP" -nt "/proc/$pid" ] || continue
    if [ "$id" = "$fg" ]; then
      queue_unique "$STALE_INPUTS" "$id"
    else
      $LUNA -n 1 luna://com.webos.applicationManager/closeByAppId "{\"id\":\"$id\"}" >/dev/null 2>&1
    fi
  done
}

input_banner_on () {
  if mount | grep -qF "$INPUT_BANNER_OLD"; then
    umount "$INPUT_BANNER_OLD" 2>/dev/null || umount -l "$INPUT_BANNER_OLD" 2>/dev/null || true
  fi
  [ -f "$INPUT_BANNER_SRC" ] || { say "input-banner: no $INPUT_BANNER_SRC on this TV"; return 1; }
  installed "$OVERLAY" || { say "input-banner: Lumen Overlay is not installed"; return 1; }
  was_mounted=0; input_banner_mounted && was_mounted=1
  input_banner_write || { say "input-banner: could not write banner"; return 1; }
  if [ "$was_mounted" = 0 ]; then
    mount --bind "$INPUT_BANNER_COPY" "$INPUT_BANNER_SRC" || { say "input-banner: mount failed"; return 1; }
  fi
  if [ "$was_mounted" = 0 ] || [ "${INPUT_BANNER_CHANGED:-0}" = 1 ] || [ ! -f "$BANNER_MOUNT_STAMP" ]; then
    touch "$BANNER_MOUNT_STAMP"
  fi
  if [ "$was_mounted" = 0 ] || [ "${INPUT_BANNER_CHANGED:-0}" = 1 ]; then
    input_banner_reload_bg
  fi
  input_banner_check_stale
  say "input-banner: on"
}

# ---- Zero grey HDMI splash: bind-mount black, splash-free appinfo over each external input app ----

hdmi_splash_mounted_one () {
  [ -f "/usr/palm/applications/$1/appinfo.json" ] && [ -f "$HDMI_SPLASH_DIR/$1.json" ] \
    && [ "$(stat -c %d:%i "/usr/palm/applications/$1/appinfo.json" 2>/dev/null)" = "$(stat -c %d:%i "$HDMI_SPLASH_DIR/$1.json" 2>/dev/null)" ]
}

hdmi_splash_png_targets () {
  echo "/usr/palm/applications/com.webos.app.livetv/assets/livetv_splash.png"
  for n in 1 2 3 4; do
    echo "/usr/palm/applications/com.webos.app.hdmi$n/assets/HDMI-${n}_splash.png"
  done
}

hdmi_splash_black_png () {
  png="$HDMI_SPLASH_DIR/black.png"
  [ -f "$png" ] && [ "$(stat -c %s "$png" 2>/dev/null)" = 69 ] && return 0
  mkdir -p "$HDMI_SPLASH_DIR" || return 1
  b64="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYGAAAAAEAAH2FzhVAAAAAElFTkSuQmCC"
  tmp="$png.tmp"
  rm -f "$tmp"
  if command -v python3 >/dev/null 2>&1; then
    python3 -c 'import base64,sys; open(sys.argv[2],"wb").write(base64.b64decode(sys.argv[1]))' "$b64" "$tmp" 2>>"$LOG"
  elif command -v node >/dev/null 2>&1; then
    node -e 'require("fs").writeFileSync(process.argv[2], Buffer.from(process.argv[1], "base64"))' "$b64" "$tmp" 2>>"$LOG"
  elif command -v base64 >/dev/null 2>&1; then
    printf '%s' "$b64" | base64 -d > "$tmp" 2>>"$LOG"
  else
    rm -f "$tmp"
    log "hdmi-splash: failed to write black.png (no python3, node or base64)"
    return 1
  fi
  [ -s "$tmp" ] || { rm -f "$tmp"; return 1; }
  chmod 644 "$tmp" 2>/dev/null
  mv -f "$tmp" "$png"
}

hdmi_splash_png_mounted () {
  [ -f "$1" ] && [ -f "$HDMI_SPLASH_DIR/black.png" ] \
    && [ "$(stat -c %d:%i "$1" 2>/dev/null)" = "$(stat -c %d:%i "$HDMI_SPLASH_DIR/black.png" 2>/dev/null)" ]
}

hdmi_splash_mount_png () {
  [ -f "$1" ] || return 0
  hdmi_splash_black_png || return 1
  hdmi_splash_png_mounted "$1" && return 0
  mount --bind "$HDMI_SPLASH_DIR/black.png" "$1" 2>/dev/null || { log "hdmi-splash: mount failed for $1"; return 1; }
}

hdmi_splash_unmount_png () {
  hdmi_splash_png_mounted "$1" || return 1
  umount "$1" 2>/dev/null || umount -l "$1" 2>/dev/null
}

hdmi_splash_mounted () {
  for id in $EXT_INPUT_APPS; do hdmi_splash_mounted_one "$id" && return 0; done
  for t in $(hdmi_splash_png_targets); do hdmi_splash_png_mounted "$t" && return 0; done
  return 1
}

hdmi_splash_write_one () {
  id="$1"
  src="/usr/palm/applications/$id/appinfo.json"
  [ -f "$src" ] || return 0
  mkdir -p "$HDMI_SPLASH_DIR" || return 1
  stock="$HDMI_SPLASH_DIR/$id.stock.json"
  dst="$HDMI_SPLASH_DIR/$id.json"
  if ! hdmi_splash_mounted_one "$id" && [ ! -f "$stock" ]; then
    cp -f "$src" "$stock" || return 1
    chmod 644 "$stock" 2>/dev/null
  fi
  [ -f "$stock" ] || return 1
  tmp="$dst.tmp"
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$stock" "$tmp" <<'PY' 2>>"$LOG"
import json, sys
src, dst = sys.argv[1], sys.argv[2]
with open(src, encoding='utf-8') as f:
    d = json.load(f)
d['noSplashOnLaunch'] = True
d['spinnerOnLaunch'] = False
d['splashColor'] = '#000000'
d['bgColor'] = '#000000'
with open(dst, 'w', encoding='utf-8') as f:
    json.dump(d, f, indent=2)
    f.write('\n')
PY
  elif command -v node >/dev/null 2>&1; then
    node - "$stock" "$tmp" <<'JS' 2>>"$LOG"
const fs = require('fs');
const [src, dst] = process.argv.slice(2);
const d = JSON.parse(fs.readFileSync(src, 'utf8'));
d.noSplashOnLaunch = true;
d.spinnerOnLaunch = false;
d.splashColor = '#000000';
d.bgColor = '#000000';
fs.writeFileSync(dst, JSON.stringify(d, null, 2) + '\n');
JS
  else
    log "hdmi-splash: failed (no python3 or node)"
    return 1
  fi
  [ -f "$tmp" ] || return 1
  chmod 644 "$tmp" 2>/dev/null
  if [ -f "$dst" ] && cmp -s "$tmp" "$dst"; then
    rm -f "$tmp"
    return 0
  fi
  if hdmi_splash_mounted_one "$id"; then
    cat "$tmp" > "$dst"
    rm -f "$tmp"
  else
    mv -f "$tmp" "$dst" || { rm -f "$tmp"; return 1; }
  fi
  HDMI_SPLASH_CHANGED=1
}

hdmi_splash_cached_ok () {
  $LUNA -n 1 -w 4000 -a com.webos.surfacemanager luna://com.webos.applicationManager/getAppInfo "{\"id\":\"$1\"}" </dev/null 2>/dev/null \
    | tr -d '\n ' | grep -q '"noSplashOnLaunch":true'
}

# Snapshot the launch points before a reread so restore_input_launch_points can put back visible:false entries (Live TV) too
snapshot_launch_points () {
  $LUNA -n 1 -w 4000 -a com.webos.surfacemanager luna://com.webos.applicationManager/listLaunchPoints '{}' </dev/null > /tmp/homehook-lp-snapshot.json 2>/dev/null
  grep -q '"launchPoints"' /tmp/homehook-lp-snapshot.json 2>/dev/null || rm -f /tmp/homehook-lp-snapshot.json
}

# blockSystemApp/releaseBlockSystemApp clears EIM's dynamic launch points for visible:false HDMI apps; put any missing ones back
restore_input_launch_points () {
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$LUNA" "$EXT_INPUT_APPS" <<'PY' 2>>"$LOG"
import json, os, subprocess, sys
luna_bin = sys.argv[1]
ext_apps = set((sys.argv[2] if len(sys.argv) > 2 else "").split())
snapshot_path = "/tmp/homehook-lp-snapshot.json"
def call(uri, payload, app):
    out = subprocess.check_output(
        [luna_bin, "-n", "1", "-w", "4000", "-a", app, uri, json.dumps(payload)],
        stdin=subprocess.DEVNULL, stderr=subprocess.DEVNULL, text=True,
    )
    return json.loads(out)
try:
    eim = call("luna://com.webos.service.eim/getAllInputStatus", {}, "com.webos.surfacemanager")
    lps = call("luna://com.webos.applicationManager/listLaunchPoints", {}, "com.webos.surfacemanager")
except Exception:
    sys.exit(0)
try:
    snap = json.load(open(snapshot_path, encoding="utf-8"))
except Exception:
    snap = {}
have = {lp.get("id") for lp in lps.get("launchPoints", []) if isinstance(lp, dict)}
for dev in eim.get("devices", []):
    app_id = dev.get("appId") or ""
    if not app_id or app_id in have:
        continue
    title = dev.get("label") or dev.get("id") or app_id
    icon_name = dev.get("icon") or ""
    small_prefix = dev.get("iconPrefix") or "/usr/palm/plugins/inputapps/assets/small/"
    large = f"/usr/palm/plugins/inputapps/assets/home/largeIcon/{icon_name}" if icon_name else ""
    med = f"/usr/palm/plugins/inputapps/assets/home/mediumLargeIcon/{icon_name}" if icon_name else ""
    mini = f"/usr/palm/plugins/inputapps/assets/home/miniicon/{icon_name}" if icon_name else ""
    if not large or not os.path.isfile(large):
        large = (small_prefix + icon_name) if icon_name else ""
    if not med or not os.path.isfile(med):
        med = large
    if not mini or not os.path.isfile(mini):
        mini = (small_prefix + icon_name) if icon_name else ""
    payload = {
        "id": app_id,
        "title": title,
        "icon": mini,
        "largeIcon": large,
        "mediumLargeIcon": med,
        "iconColor": "#6d757f",
        "removable": False,
    }
    try:
        call("luna://com.webos.applicationManager/addLaunchPoint", payload, "com.webos.service.eim")
        have.add(app_id)
    except Exception:
        pass
snap_lps = snap.get("launchPoints", []) if isinstance(snap, dict) else []
for lp in snap_lps:
    if not isinstance(lp, dict):
        continue
    app_id = lp.get("id") or ""
    if not app_id or app_id not in ext_apps or app_id in have:
        continue
    payload = {
        "id": app_id,
        "title": lp.get("title") or app_id,
        "icon": lp.get("icon") or "",
        "largeIcon": lp.get("largeIcon") or "",
        "mediumLargeIcon": lp.get("mediumLargeIcon") or "",
        "iconColor": lp.get("iconColor") or "#6d757f",
        "removable": bool(lp.get("removable", False)),
    }
    try:
        call("luna://com.webos.applicationManager/addLaunchPoint", payload, "com.webos.surfacemanager")
        have.add(app_id)
    except Exception:
        pass
PY
  elif command -v node >/dev/null 2>&1; then
    node - "$LUNA" "$EXT_INPUT_APPS" <<'JS' 2>>"$LOG"
const fs = require('fs');
const { execFileSync } = require('child_process');
const lunaBin = process.argv[2];
const extApps = new Set((process.argv[3] || '').split(/\s+/).filter(Boolean));
const snapshotPath = '/tmp/homehook-lp-snapshot.json';
function call(uri, payload, app) {
  const out = execFileSync(lunaBin, ['-n', '1', '-w', '4000', '-a', app, uri, JSON.stringify(payload)], { stdio: ['ignore', 'pipe', 'ignore'], encoding: 'utf8' });
  return JSON.parse(out);
}
let eim, lps;
try {
  eim = call('luna://com.webos.service.eim/getAllInputStatus', {}, 'com.webos.surfacemanager');
  lps = call('luna://com.webos.applicationManager/listLaunchPoints', {}, 'com.webos.surfacemanager');
} catch (e) { process.exit(0); }
const have = new Set((lps.launchPoints || []).filter(lp => lp && typeof lp === 'object').map(lp => lp.id));
for (const dev of (eim.devices || [])) {
  const appId = dev.appId || '';
  if (!appId || have.has(appId)) continue;
  const title = dev.label || dev.id || appId;
  const iconName = dev.icon || '';
  const smallPrefix = dev.iconPrefix || '/usr/palm/plugins/inputapps/assets/small/';
  let large = iconName ? '/usr/palm/plugins/inputapps/assets/home/largeIcon/' + iconName : '';
  let med = iconName ? '/usr/palm/plugins/inputapps/assets/home/mediumLargeIcon/' + iconName : '';
  let mini = iconName ? '/usr/palm/plugins/inputapps/assets/home/miniicon/' + iconName : '';
  if (!large || !fs.existsSync(large)) large = iconName ? smallPrefix + iconName : '';
  if (!med || !fs.existsSync(med)) med = large;
  if (!mini || !fs.existsSync(mini)) mini = iconName ? smallPrefix + iconName : '';
  try {
    call('luna://com.webos.applicationManager/addLaunchPoint', {
      id: appId, title, icon: mini, largeIcon: large, mediumLargeIcon: med, iconColor: '#6d757f', removable: false,
    }, 'com.webos.service.eim');
    have.add(appId);
  } catch (e) {}
}
let snap = {};
try { snap = JSON.parse(fs.readFileSync(snapshotPath, 'utf8')); } catch (e) {}
for (const lp of (Array.isArray(snap.launchPoints) ? snap.launchPoints : [])) {
  if (!lp || typeof lp !== 'object') continue;
  const appId = lp.id || '';
  if (!appId || !extApps.has(appId) || have.has(appId)) continue;
  try {
    call('luna://com.webos.applicationManager/addLaunchPoint', {
      id: appId,
      title: lp.title || appId,
      icon: lp.icon || '',
      largeIcon: lp.largeIcon || '',
      mediumLargeIcon: lp.mediumLargeIcon || '',
      iconColor: lp.iconColor || '#6d757f',
      removable: !!lp.removable,
    }, 'com.webos.surfacemanager');
    have.add(appId);
  } catch (e) {}
}
JS
  fi
}

hdmi_splash_on () {
  snapshot_launch_points
  fg=$(foreground)
  any=0
  hdmi_splash_black_png || log "hdmi-splash: could not write black.png"
  for t in $(hdmi_splash_png_targets); do
    if [ -f "$t" ]; then hdmi_splash_mount_png "$t" || true; fi
  done
  for id in $EXT_INPUT_APPS; do
    [ -f "/usr/palm/applications/$id/appinfo.json" ] || continue
    was_mounted=0; hdmi_splash_mounted_one "$id" && was_mounted=1
    HDMI_SPLASH_CHANGED=0
    hdmi_splash_write_one "$id" || { log "hdmi-splash: could not write $id"; continue; }
    changed="$HDMI_SPLASH_CHANGED"
    if [ "$was_mounted" = 0 ]; then
      mount --bind "$HDMI_SPLASH_DIR/$id.json" "/usr/palm/applications/$id/appinfo.json" || { log "hdmi-splash: mount failed for $id"; continue; }
    fi
    if [ "$was_mounted" = 0 ] || [ "$changed" = 1 ] || ! hdmi_splash_cached_ok "$id"; then
      any=1
      if [ "$id" = "$fg" ]; then
        queue_unique "$STALE_REREAD" "$id"
      else
        if ! reread_force "$id" || ! hdmi_splash_cached_ok "$id"; then
          queue_unique "$STALE_REREAD" "$id"
        fi
      fi
    fi
  done
  restore_input_launch_points
  [ "$any" = 1 ] && say "hdmi-splash: on"
  return 0
}

hdmi_splash_off () {
  snapshot_launch_points
  fg=$(foreground)
  any=0
  for t in $(hdmi_splash_png_targets); do
    hdmi_splash_unmount_png "$t" && any=1
  done
  for id in $EXT_INPUT_APPS; do
    if hdmi_splash_mounted_one "$id"; then
      umount "/usr/palm/applications/$id/appinfo.json" 2>/dev/null || umount -l "/usr/palm/applications/$id/appinfo.json" 2>/dev/null
      any=1
      if [ "$id" = "$fg" ]; then
        queue_unique "$STALE_REREAD" "$id"
      else
        reread_force "$id" || queue_unique "$STALE_REREAD" "$id"
      fi
    fi
  done
  restore_input_launch_points
  [ "$any" = 1 ] && say "hdmi-splash: off"
  return 0
}

input_banner_off () {
  was_mounted=0
  if input_banner_mounted; then
    umount "$INPUT_BANNER_SRC" 2>/dev/null || umount -l "$INPUT_BANNER_SRC" 2>/dev/null
    was_mounted=1
  fi
  if mount | grep -qF "$INPUT_BANNER_OLD"; then
    umount "$INPUT_BANNER_OLD" 2>/dev/null || umount -l "$INPUT_BANNER_OLD" 2>/dev/null || true
    was_mounted=1
  fi
  [ "$was_mounted" = 1 ] && input_banner_reload_bg
  say "input-banner: off"
}

overlay_feature () {
  case " $OVERLAY_FEATURES " in *" $1 "*) [ -n "$1" ] ;; *) false ;; esac || { echo "usage: overlay guide|quick|saver|dock|banner on|off"; return 2; }
  case "$2" in
    on)
      rm -f "$HH/overlay-$1-off"
      [ "$1" = banner ] && { input_banner_on || return 1; hdmi_splash_on; sync_remote_binds; }
      ;;
    off)
      touch "$HH/overlay-$1-off"
      [ "$1" = banner ] && { input_banner_off; hdmi_splash_off; sync_remote_binds; }
      ;;
    *) echo "usage: overlay guide|quick|saver|dock|banner on|off"; return 2 ;;
  esac
  sync
  say "overlay $1: $2"
}

clear_bt_last_soundout () {
  [ -f "$BT_AUDIO_DB" ] || return 0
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

bt_reconnect_suppress () {
  case "$1" in
    on)
      touch "$BT_RECONNECT_FLAG"
      clear_bt_last_soundout
      sync
      say "Bluetooth reconnect prompt suppressed"
      ;;
    off)
      rm -f "$BT_RECONNECT_FLAG"
      sync
      say "Bluetooth reconnect prompt restored"
      ;;
    *) echo "usage: bt-reconnect-suppress on|off"; return 2 ;;
  esac
}

sync_remote_binds () {
  nomute=0; installed "$NOMUTE_APP" && nomute=1
  kb="$KEYBINDS"
  if [ -z "$kb" ]; then
    if [ "$nomute" = 1 ]; then kb=/home/root/.config/lginputhook-nomute/keybinds.json
    else kb=/home/root/.config/lginputhook/keybinds.json; fi
  fi
  mkdir -p "$(dirname "$kb")" 2>/dev/null
  unfuck=0; [ -f "$UNFUCK_MUTE_FLAG" ] && unfuck=1
  USE_SWITCH=0
  if installed "$OVERLAY" && [ ! -f "$HH/overlay-banner-off" ]; then USE_SWITCH=1; fi
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$kb" "$REMOTE_BINDS" "$unfuck" "$MUTE_SCRIPT" "$nomute" "$USE_SWITCH" <<'PY' 2>>"$LOG"
import json, os, re, sys
kb_path, rb_path, unfuck, mute_sh, nomute = sys.argv[1], sys.argv[2], sys.argv[3] == '1', sys.argv[4], sys.argv[5] == '1'
use_switch = sys.argv[6] == '1'
APP_KEYS = ('1037', '1038', '1042', '1044', '1043', '1086')
try:
    with open(kb_path) as f: binds = json.load(f)
    if not isinstance(binds, dict): binds = {}
except Exception:
    binds = {}
want = dict(binds)
if unfuck:
    if want.get('113') in ({'action': 'disable'}, {'action': 'ignore'}):
        want.pop('113', None)
    if nomute:
        want['114'] = {'action': 'tap', 'states': [2]}
        want['428'] = {'action': 'replace', 'keycode': 113, 'asTap': True}
    else:
        if isinstance(want.get('114'), dict) and ('com.webos.audio/volumeDown' in str(want['114'].get('command', '')) or want['114'].get('action') == 'tap'):
            want.pop('114', None)
        want['428'] = {'action': 'exec', 'command': 'sh ' + mute_sh}
else:
    if want.get('113') in ({'action': 'disable'}, {'action': 'ignore'}):
        want.pop('113', None)
    if isinstance(want.get('114'), dict) and ('com.webos.audio/volumeDown' in str(want['114'].get('command', '')) or want['114'].get('action') == 'tap'):
        want.pop('114', None)
    if isinstance(want.get('428'), dict) and (mute_sh in str(want['428'].get('command', '')) or (want['428'].get('action') == 'replace' and want['428'].get('keycode') == 113)):
        want.pop('428', None)
try:
    with open(rb_path) as f: app_binds = json.load(f)
    if not isinstance(app_binds, dict): app_binds = {}
except Exception:
    app_binds = {}
for k in APP_KEYS:
    t = app_binds.get(k)
    if t == 'disable':
        want[k] = {'action': 'ignore'}
    elif isinstance(t, str) and re.match(r'^[A-Za-z0-9._-]+$', t) and t != 'default':
        excluded = t.startswith('com.samrenfrew.lumen') or t in ('com.palm.app.settings', 'com.webos.app.volume')
        if use_switch and not excluded:
            want[k] = {'action': 'launch', 'id': 'com.samrenfrew.lumen.native.overlay', 'params': {'mode': 'switch', 'target': t}}
        else:
            want[k] = {'action': 'launch', 'id': t}
    else:
        want.pop(k, None)
if want != binds or not os.path.exists(kb_path):
    tmp = kb_path + '.tmp'
    with open(tmp, 'w') as f:
        json.dump(want, f, indent=2)
    os.replace(tmp, kb_path)
PY
  elif command -v node >/dev/null 2>&1; then
    node -e '
      var fs = require("fs");
      var kbPath = process.argv[1], rbPath = process.argv[2], unfuck = process.argv[3] === "1", muteSh = process.argv[4], nomute = process.argv[5] === "1", useSwitch = process.argv[6] === "1";
      var APP_KEYS = ["1037", "1038", "1042", "1044", "1043", "1086"];
      var binds = {};
      try { var parsed = JSON.parse(fs.readFileSync(kbPath, "utf8")); if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) binds = parsed; } catch (e) {}
      var want = Object.assign({}, binds);
      if (unfuck) {
        if (want["113"] && (want["113"].action === "disable" || want["113"].action === "ignore") && Object.keys(want["113"]).length === 1) delete want["113"];
        if (nomute) {
          want["114"] = { action: "tap", states: [2] };
          want["428"] = { action: "replace", keycode: 113, asTap: true };
        } else {
          if (want["114"] && (String(want["114"].command || "").indexOf("com.webos.audio/volumeDown") !== -1 || want["114"].action === "tap")) delete want["114"];
          want["428"] = { action: "exec", command: "sh " + muteSh };
        }
      } else {
        if (want["113"] && (want["113"].action === "disable" || want["113"].action === "ignore") && Object.keys(want["113"]).length === 1) delete want["113"];
        if (want["114"] && (String(want["114"].command || "").indexOf("com.webos.audio/volumeDown") !== -1 || want["114"].action === "tap")) delete want["114"];
        if (want["428"] && (String(want["428"].command || "").indexOf(muteSh) !== -1 || (want["428"].action === "replace" && want["428"].keycode === 113))) delete want["428"];
      }
      var appBinds = {};
      try { var rp = JSON.parse(fs.readFileSync(rbPath, "utf8")); if (rp && typeof rp === "object" && !Array.isArray(rp)) appBinds = rp; } catch (e) {}
      APP_KEYS.forEach(function(k) {
        var t = appBinds[k];
        if (t === "disable") {
          want[k] = { action: "ignore" };
        } else if (typeof t === "string" && /^[A-Za-z0-9._-]+$/.test(t) && t !== "default") {
          var excluded = t.indexOf("com.samrenfrew.lumen") === 0 || t === "com.palm.app.settings" || t === "com.webos.app.volume";
          if (useSwitch && !excluded) want[k] = { action: "launch", id: "com.samrenfrew.lumen.native.overlay", params: { mode: "switch", target: t } };
          else want[k] = { action: "launch", id: t };
        } else {
          delete want[k];
        }
      });
      if (JSON.stringify(want) !== JSON.stringify(binds) || !fs.existsSync(kbPath)) {
        fs.writeFileSync(kbPath + ".tmp", JSON.stringify(want, null, 2) + "\n");
        fs.renameSync(kbPath + ".tmp", kbPath);
      }
    ' "$kb" "$REMOTE_BINDS" "$unfuck" "$MUTE_SCRIPT" "$nomute" "$USE_SWITCH" 2>>"$LOG"
  else
    say "remote-binds: failed (no python3 or node)"
    return 1
  fi
}

unfuck_mute () {
  case "$1" in
    on)
      touch "$UNFUCK_MUTE_FLAG"
      sync_remote_binds || return 1
      sync
      say "Unfuck Mute enabled: AI button toggles mute"
      ;;
    off)
      rm -f "$UNFUCK_MUTE_FLAG"
      sync_remote_binds || return 1
      sync
      say "Unfuck Mute disabled"
      ;;
    *) echo "usage: unfuck-mute on|off"; return 2 ;;
  esac
}

remote_binds () {
  sync_remote_binds || return 1
  sync
  say "Remote app buttons updated"
}

case "$1" in
  check) do_check ;;
  status) do_status ;;
  state) do_state ;;
  native-home) case "$2" in on) native_on "$3" ;; off) native_off ;; *) echo "usage: native-home on [app-id] | off"; exit 2 ;; esac ;;
  power-on) case "$2" in on) power_on "$3" ;; off) power_off ;; *) echo "usage: power-on on [app-id] | off"; exit 2 ;; esac ;;
  saver-mount) case "$2" in on) saver_on ;; off) saver_off ;; *) echo "usage: saver-mount on | off"; exit 2 ;; esac ;;
  aerial-saver) case "$2" in on) aerial_on ;; off) aerial_off ;; test) aerial_test ;; sync) aerial_sync_config ;; *) echo "usage: aerial-saver on|off|test|sync"; exit 2 ;; esac ;;
  aerial-nosignal) aerial_nosignal "$2" ;;
  retire-web) retire_web ;;
  retire-side) retire_side ;;
  overlay) overlay_feature "$2" "$3" ;;
  bt-reconnect-suppress) bt_reconnect_suppress "$2" ;;
  unfuck-mute) unfuck_mute "$2" ;;
  remote-binds) remote_binds ;;
  shield-pointer) case "$2" in on) shield_pointer_on ;; off) shield_pointer_off ;; reconnect) shield_pointer_reconnect ;; *) echo "usage: shield-pointer on|off|reconnect"; exit 2 ;; esac ;;
  lg-home) lg_home ;;
  lg-home-return) lg_home_return ;;
  reread-input) case "$2" in com.webos.app.hdmi*|com.webos.app.externalinput.*) snapshot_launch_points; reread_force "$2"; restore_input_launch_points ;; *) echo "usage: reread-input com.webos.app.hdmi* | com.webos.app.externalinput.*"; exit 2 ;; esac ;;
  hdmi-splash-on) hdmi_splash_on ;;
  hdmi-splash-off) hdmi_splash_off ;;
  guard) do_guard ;;
  *) sed -n '2,34p' "$0"; exit 2 ;;
esac
