#!/bin/bash
# Which code of the app asks Google Play services for a font at the start? Android keeps the stack of every call between processes while told to.
set -u
APK=$1; P=vn.blitz.flow; F=com.google.android.gms/.fonts.provider.FontsProvider
adb() { timeout 120 adb "$@"; }
adb root >/dev/null; sleep 3; adb wait-for-device; adb install -r "$APK" >/dev/null
for i in 1 2 3; do
  adb shell pm clear $P >/dev/null; sleep 3; adb logcat -b all -c; adb shell am start -n $P/.MainActivity >/dev/null
  adb shell "for i in 1 2 3 4 5 6 7 8 9 10; do pidof $P >/dev/null && break; sleep 0.1; done; am trace-ipc start"
  for t in 1 2 3 4 5 6 7 8; do echo "     $i, second $t: $(adb shell dumpsys activity provider $F 2>/dev/null | grep -c $P) $(adb shell dumpsys activity providers | grep -A40 'fonts.provider.FontsProvider' | grep -m2 $P | tr -s ' ' | tr '\n' ' ')"; sleep 1; done
  adb shell am trace-ipc stop --dump-file /data/local/tmp/ipc.txt; adb pull /data/local/tmp/ipc.txt ipc.txt >/dev/null
  python3 - <<'PY'
import re
s = open('ipc.txt', errors='replace').read()
for part in re.split(r'(?=Traces for process: )', s):
    if not part.startswith('Traces for process: vn.blitz.flow'): continue
    all = re.split(r'(?=Count: )', part); print('     calls with a stack:', len(all) - 1)
    for t in all:
        if re.search(r'font|ContentProvider', t, re.I): print(t[:3000])
PY
done
exit 0
