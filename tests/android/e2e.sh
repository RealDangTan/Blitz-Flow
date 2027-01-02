#!/bin/bash
# Uses the real app on an emulator: open a search box, tap the button beside the keyboard, "speak", read what the box holds.
set -u
APK=$1; OUT=$2; PHONE=$3; mkdir -p "$OUT"; rm -f "$OUT/lost"; bad=0; P=vn.blitz.flow; . "$(dirname "$0")/why.sh"
# an emulator that stops answering must fail the test, not hang it
adb() { timeout 60 adb "$@"; }
# the emulator program itself sometimes exits; that says nothing about the app, so it is told apart from a failure
alive() { [ "$(timeout 20 adb get-state 2>/dev/null)" = device ] || { echo 'LOST the emulator is gone'; pgrep -af qemu | cut -c1-200; sudo dmesg | grep -iE 'segfault|qemu|trap|oom|killed' | tail -8; free -m; touch "$OUT/lost"; exit 1; }; }
check() { if [ "$2" = 0 ]; then alive; echo "ok   $1"; else alive; echo "FAIL $1"; echo "     got: ${3:-}"; bad=1; fi; }
shot() { adb exec-out screencap -p > "$OUT/$1.png"; }
box() { adb shell dumpsys window windows | awk '/Window #.*BlitzFlow button/{f=1} f&&/[ m]?[fF]rame=\[/{print; exit}' | grep -oE 'frame=\[[-0-9]+,[-0-9]+\]\[[-0-9]+,[-0-9]+\]' | head -1 | grep -oE '[-0-9]+' | tr '\n' ' '; }
tap() { set -- $(box); [ $# -ge 4 ] && adb shell input tap $((($1 * ${T:-1} + $3) / (${T:-1} + 1))) $((($2 + $4) / 2)); }
# the reader sometimes comes back with nothing at all, not even an empty box; it also switches our service off for a moment
field() {
  for _ in 1 2 3 4; do
    adb shell rm -f /sdcard/u.xml; adb shell uiautomator dump /sdcard/u.xml >/dev/null 2>&1
    X=$(adb shell cat /sdcard/u.xml 2>/dev/null | grep -oE '<node[^>]*class="android.widget.(EditText|AutoCompleteTextView)"[^>]*>' | grep -oE ' text="[^"]*"' | head -1)
    [ -n "$X" ] && break; sleep 2
  done
  echo "$X"; for _ in $(seq 10); do [ -n "$(box)" ] && break; sleep 1; done
}

count() { adb shell "cat /data/data/$P/files/history.jsonl 2>/dev/null | wc -l" | tr -d ' \r'; }
open() { adb shell dumpsys input_method | grep -q mInputShown=true; }
again() { adb shell settings put secure enabled_accessibility_services '""'; sleep 2; adb shell settings put secure enabled_accessibility_services $P/$P.FlowService; sleep 4; }

# emulators can be slow: wait until this many texts are in history. Reading the screen with uiautomator would switch our service off meanwhile.
said() { for _ in $(seq 40); do [ "$(count)" -ge "$1" ] && break; sleep 1; done; sleep 2; }

# opens a search box and waits for Android's own keyboard; only then is a missing button our fault
search() { for _ in 1 2 3 4 5 6; do adb shell am start -a android.settings.APP_SEARCH_SETTINGS >/dev/null 2>&1; sleep 6; open && return; adb shell input keyevent HOME; sleep 2; done; }

adb root >/dev/null; sleep 3; adb wait-for-device; no_fonts; no_messages
# the file for real phones: this Android also accepts their kind of processor
echo "     $(adb shell getprop ro.product.cpu.abilist)"; R=$(timeout 180 adb install "$PHONE" 2>&1); echo "$R" | grep -q Success; check "the phone's file installs" $? "$R"
timeout 60 adb uninstall $P >/dev/null
timeout 180 adb install -r "$APK" >/dev/null; check "installs" $?
adb shell pm grant $P android.permission.RECORD_AUDIO
# settings from before 0.1.3, when Vietnamese came with the app: it is fetched once more by itself
adb shell "mkdir -p /data/data/$P/files; echo '{\"welcomed\":true,\"auto_update\":true}' > /data/data/$P/files/settings.json; chown -R \$(stat -c %u:%g /data/data/$P) /data/data/$P/files; restorecon -R /data/data/$P"
adb shell am start -W -n $P/.MainActivity >/dev/null; sleep 12; shot 1-app
for _ in $(seq 60); do adb shell ls /data/data/$P/files/models/vi.tzf >/dev/null 2>&1 && break; sleep 2; done; adb shell ls /data/data/$P/files/models/vi.tzf >/dev/null 2>&1; check "Vietnamese is fetched" $? "$(adb shell "ls -la /data/data/$P/files/models; cat /data/data/$P/files/settings.json")"
adb shell pidof $P >/dev/null; check "the app runs" $? "$(why)"
adb push tests/audio/vi.wav /data/data/$P/files/test.wav >/dev/null; adb shell "chown \$(stat -c %u:%g /data/data/$P/files) /data/data/$P/files/test.wav; restorecon /data/data/$P/files/test.wav"
# a sound file: the small key in the app opens Android's own list, where the file is chosen like a person would
adb push tests/audio/vi.m4a /sdcard/Download/blitztest.m4a >/dev/null; adb shell content call --method scan_volume --uri content://media --arg external_primary >/dev/null 2>&1; sleep 2
spot() { adb shell uiautomator dump /sdcard/u.xml >/dev/null 2>&1; adb shell cat /sdcard/u.xml 2>/dev/null | grep -oE "<node[^>]*(text|content-desc)=\"$1\"[^>]*>" | head -1 | grep -oE 'bounds="[^"]*"' | grep -oE '[0-9]+' | tr '\n' ' '; }
hit() { for _ in 1 2 3 4 5 6; do set -- "$1" $(spot "$1"); [ $# -ge 5 ] && { adb shell input tap $((($2 + $4) / 2)) $((($3 + $5) / 2)); return 0; }; sleep 2; done; return 1; }
hit "Turn an audio file into text"; check "the key for sound files is on the screen" $? "$(adb shell cat /sdcard/u.xml | grep -oE '(text|content-desc)="[^"]+"' | head -40 | tr '\n' ' ')"
# "Recent", where the list begins, leaves sound out: go to Downloads in the menu, or by way of the phone's own storage
sleep 3; hit "Show roots"; sleep 1; shot 2-files-menu; hit "Downloads"; sleep 2; shot 2-files
[ -n "$(spot "blitztest.m4a")" ] || { hit "Show roots"; hit "$(adb shell getprop ro.product.model | tr -d '\r')"; hit "Download"; sleep 2; shot 2-files-storage; }
echo "     the app is process $(adb shell pidof $P)"; hit "blitztest.m4a"; check "Android lists the file" $? "$(adb shell cat /sdcard/u.xml | grep -oE 'text="[^"]+"' | head -40 | tr '\n' ' ')"
for _ in $(seq 30); do adb shell cat /data/data/$P/files/data.json 2>/dev/null | grep -qi "$(cat tests/audio/vi.txt)" && { echo "     its words came after $SECONDS s"; break; }; sleep 2; done; shot 2-file-text; sleep 3; shot 2-file-page; echo "     and now $(adb shell pidof $P)"
adb shell cat /data/data/$P/files/data.json 2>/dev/null | grep -qi "$(cat tests/audio/vi.txt)"; check "a sound file becomes text" $? "$(adb shell cat /data/data/$P/files/data.json | head -c 600)"
# the same file from another app: BlitzFlow stands in Android's own share list, and opens with the file even when it was closed
written() { adb shell cat /data/data/$P/files/data.json 2>/dev/null | grep -oi "$(cat tests/audio/vi.txt)" | wc -l; }
texts() { adb shell cat /sdcard/u.xml | grep -oE '(text|content-desc)="[^"]+"' | head -50 | tr '\n' ' '; }
# a page that was just opened shows the reader only its frame the first time: look again, and say how often it took
see() { for i in 1 2 3 4 5 6; do [ -n "$(spot "$1")" ] && { echo "     seen at look $i"; return 0; }; sleep 2; done; return 1; }
hold() { for _ in 1 2 3 4; do set -- "$1" $(spot "$1"); [ $# -ge 5 ] && { X=$((($2 + $4) / 2)); Y=$((($3 + $5) / 2)); adb shell input swipe $X $Y $X $Y 1500; return 0; }; sleep 2; done; return 1; }
share() {
  adb shell am start -W -a android.intent.action.VIEW -d content://com.android.externalstorage.documents/document/primary%3ADownload -t vnd.android.document/directory >/dev/null 2>&1; sleep 3
  hold "blitztest.m4a"; sleep 1; hit "Share" || { echo "     the file app: $(texts)"; return 1; }
  sleep 3; shot "$1-list"; [ -n "$(spot BlitzFlow)" ] || { adb shell input swipe 540 1900 540 700 300; sleep 2; shot "$1-list-more"; }
  hit "BlitzFlow" || { echo "     the share list: $(texts)"; return 1; }
}
for how in closed open; do
  [ $how = closed ] && { adb shell input keyevent HOME; sleep 1; adb shell am force-stop $P; }
  N=$(written); share "2-share-$how"; check "BlitzFlow is in the share list ($how)" $? "$(adb shell cmd package query-activities --brief -a android.intent.action.SEND -t audio/mp4 | tail -12)"
  for _ in $(seq 30); do [ "$(written)" -gt "$N" ] && break; sleep 2; done; sleep 3; shot "2-share-$how-page"
  [ "$(written)" = $((N + 1)) ]; check "a shared file becomes text once ($how)" $? "$N, then $(written): $(adb logcat -d -t 60 '*:W' | tail -20)"
  see "Delete recording"; check "and its page is open ($how)" $? "$(texts) $(adb shell head -c 1500 /sdcard/u.xml)"
done
# and it can be heard again, by Android's own player, to its end
sounds() { adb shell dumpsys audio | grep "AudioPlaybackConfiguration" | grep "/$(adb shell pidof $P | tr -d '\r') " | grep "state:started"; }
hit "Play the recording"; for _ in $(seq 12); do M=$(sounds) && break; done; echo "     $M"; [ -n "$M" ]; check "a recording plays" $? "$(texts) $(adb shell dumpsys audio | grep AudioPlaybackConfiguration) $(adb logcat -d -t 60 '*:W' | tail -20)"
shot 2-plays; sleep 6; [ -z "$(sounds)" ] && see "Play the recording"; check "and stops at its end" $? "$(sounds) $(texts)"
adb shell settings put secure enabled_accessibility_services $P/$P.FlowService; adb shell settings put secure accessibility_enabled 1; sleep 3
shot 2-app-ready
adb shell input keyevent HOME; sleep 2; [ -z "$(box)" ]; check "no button without a keyboard" $? "$(box)"
search; shot 3-keyboard
[ -n "$(box)" ]; check "the button comes with the keyboard" $? "$(adb shell dumpsys input_method | grep -E 'mInputShown|mImeWindowVis')"
# the system's search screen sometimes closes by itself, before the tap or while we speak. The app then rightly shows a card,
# but that is not what is tested here: begin again with a new box. Everything else that goes wrong still fails.
for _ in 1 2 3; do
  N=$(count); tap; sleep 3; shot 4-listening; sleep 5; T=3 tap; said $((N + 1)); shot 5-written
  open && break
  echo "     the search box went away, once more"; shot 5-gone; again; search
done
F=$(field); echo "     field:$F"; echo "$F" | grep -qi "$(cat tests/audio/vi.txt)"; check "the words are in the box" $? "$F"
# leave while speaking: a card instead
open || search
N=$(count); tap; sleep 6; adb shell input keyevent HOME; sleep 2; T=3 tap; said $((N + 1)); shot 6-card
set -- $(box); [ $# -ge 4 ] && [ $(($4 - $2)) -gt 200 ]; check "a card shows text that found no field" $? "$*"
# the recording above stood in for the microphone; now make sure Android lets the real one through while another app is in front
adb shell rm /data/data/$P/files/test.wav; again
search
adb logcat -c; echo "     button at $(box)"; tap; sleep 1; shot 7-microphone
M=$(adb shell dumpsys audio | grep -E "pack:$P" | tail -1); echo "     $M"
echo "$M" | grep -q "not silenced"; check "the microphone is not muted in the background" $? "$(adb shell dumpsys audio | grep -iE "$P|silenced|RecordActivity" -A3 | tail -12)"
T=3 tap; sleep 7
# every tap must open it, not just the first
n=0; for i in 1 2 3 4 5; do B=$(box); tap; sleep 3; if adb shell appops get $P RECORD_AUDIO | grep -q running; then n=$((n + 1)); else echo "     tap $i at $B did nothing"; shot "8-tap-$i"; fi; T=3 tap; sleep 7; done
[ $n = 5 ]; check "five taps open the microphone five times" $? "$n"
# an update: found on a (local) release page, fetched, handed to Android, confirmed by the user, installed over this one.
# It runs from the service: drawing the app's window a second time makes the emulator program crash.
node "$(dirname "$0")/../windows/release.cjs" "$APK" BlitzFlow-android-arm64.apk 10.0.2.2 > "$OUT/release.txt" & SRV=$!; trap 'kill $SRV 2>/dev/null' EXIT
adb shell appops set $P REQUEST_INSTALL_PACKAGES allow
adb shell settings put secure enabled_accessibility_services '""'; adb shell input keyevent HOME; sleep 2; adb shell am force-stop $P
adb shell "echo http://10.0.2.2:8123/list.json > /data/data/$P/files/test.update; chown \$(stat -c %u:%g /data/data/$P/files) /data/data/$P/files/test.update; restorecon /data/data/$P/files/test.update"
stamp() { adb shell dumpsys package $P | grep -m1 lastUpdateTime; }
W=$(stamp); adb logcat -c
adb shell settings put secure enabled_accessibility_services $P/$P.FlowService; adb shell settings put secure accessibility_enabled 1
press() { adb shell uiautomator dump /sdcard/u.xml >/dev/null 2>&1; set -- $(adb shell cat /sdcard/u.xml | grep -oE "<node[^>]*text=\"($1)\"[^>]*>" | head -1 | grep -oE 'bounds="[^"]*"' | grep -oE '[0-9]+'); [ $# -ge 4 ] && adb shell input tap $((($1 + $3) / 2)) $((($2 + $4) / 2)); }
for _ in $(seq 40); do sleep 2; adb shell dumpsys activity activities | grep -qE "ResumedActivity.*packageinstaller" && break; [ "$(stamp)" != "$W" ] && break; done; sleep 2; shot 9-update-ask
press "Update|UPDATE|Install|INSTALL"; for _ in $(seq 20); do sleep 2; [ "$(stamp)" != "$W" ] && break; done; sleep 2; shot 9-update-done
[ "$(stamp)" != "$W" ]; check "an update installs over the app" $? "$W; $(cat "$OUT/release.txt"); $(adb logcat -d | grep -iE "PackageInstaller|blitz|ActivityTaskManager" | tail -15)"
B=$(broke); [ -z "$B" ]; check "the app never crashed or hung" $? "$B"; echo "     others that did: $(adb shell dumpsys dropbox 2>/dev/null | grep -oE '[a-z_]+_(anr|crash)' | sort | uniq -c | tr '\n' ' ')"
adb shell dumpsys meminfo $P | grep -E 'TOTAL PSS|TOTAL:' | head -1
adb logcat -d | grep -E "AndroidRuntime|RustStdoutStderr|blitz" | tail -30 > "$OUT/log.txt"; grep -A12 "FATAL EXCEPTION" "$OUT/log.txt"
exit $bad
