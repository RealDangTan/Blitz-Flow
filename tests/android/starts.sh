#!/bin/bash
# Opens the app again and again as on its first day, with Vietnamese being fetched, and says how it ended whenever it is gone.
# Rare deaths do not show in e2e.sh, which starts like this only once.
set -u
APK=$1; N=$2; P=vn.blitz.flow; bad=0; . "$(dirname "$0")/why.sh"
adb() { timeout 120 adb "$@"; }
adb root >/dev/null; sleep 3; adb wait-for-device; adb logcat -G 4M; no_fonts
for i in $(seq "$N"); do
  # every second time the file is put in again as well, as in e2e.sh; otherwise only its data goes
  if [ $((i % 2)) = 1 ]; then how=installed; adb uninstall $P >/dev/null 2>&1; adb install -r "$APK" >/dev/null || { echo "FAIL $i could not install"; bad=1; continue; }
  # (Android is still putting the old window away for a moment, and would take the new one along)
  else how=cleared; adb shell pm clear $P >/dev/null; sleep 3; fi
  adb shell pm grant $P android.permission.RECORD_AUDIO
  adb shell "mkdir -p /data/data/$P/files; echo '{\"welcomed\":true,\"auto_update\":true}' > /data/data/$P/files/settings.json; chown -R \$(stat -c %u:%g /data/data/$P) /data/data/$P/files; restorecon -R /data/data/$P" 2>/dev/null
  adb logcat -b all -c; adb shell am start -W -n $P/.MainActivity >/dev/null; A=$(adb shell pidof $P | tr -d '\r')
  # Google Play services starts anew, as when it updates itself: whoever is just using something of it goes down with it
  for _ in 1 2 3 4 5 6; do adb shell 'kill -9 $(pidof com.google.android.gms.persistent)' 2>/dev/null; sleep 1; done
  sleep 5; B=$(adb shell pidof $P | tr -d '\r'); V=$(adb shell "ls -l /data/data/$P/files/models 2>/dev/null" | awk '/vi.tzf/{print $NF, $5}' | tr '\n' ' ')
  if [ -n "$A" ] && [ "$A" = "$B" ]; then echo "ok   $i $how, process $A, $V"; else echo "FAIL $i $how, process ${A:-none} then ${B:-none}, $V"; bad=1; why; fi
done
exit $bad
