# Android remembers how an app's process ended: by itself, by a crash, or stopped by the system, and then why.
why() {
  echo "     how its last processes ended:"; adb shell dumpsys activity exit-info $P | grep -E 'timestamp=|reason=|description=' | sed 's/^ */       /' | head -${1:-9}
  adb logcat -b crash -d -t 70 | cut -c1-220
  adb logcat -b main,system,events -d | grep -E "$P|ActivityManager: (Killing|Force)|F libc|lowmemorykiller|RustStdoutStderr|AndroidRuntime" | grep -vE 'uiautomator|AppsFilter' | tail -40 | cut -c1-260
}
