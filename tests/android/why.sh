# Android remembers how an app's process ended: by itself, by a crash, or stopped by the system, and then why.
why() {
  echo "     how its last processes ended:"; adb shell dumpsys activity exit-info $P | grep -E 'timestamp=|reason=|description=' | sed 's/^ */       /' | head -${1:-9}
  adb logcat -b crash -d -t 70 | cut -c1-220
  adb logcat -b main,system,events -d | grep -E "$P|ActivityManager: (Killing|Force)|F libc|lowmemorykiller|RustStdoutStderr|AndroidRuntime" | grep -vE 'uiautomator|AppsFilter' | tail -40 | cut -c1-260
}

# The emulator's web view is from 2023. In every app it fetches fonts from Google Play services and keeps hold of them, so that Android ends
# the app whenever Play services restarts, which it does often on a new phone. Later web views, which phones get by themselves, let go.
# Seen as "depends on provider com.google.android.gms/.fonts.provider.FontsProvider in dying proc". Here it is told not to fetch them.
no_fonts() { adb shell "echo 'webview --disable-features=AndroidDownloadableFontsMatching,PrefetchAndroidFonts' > /data/local/tmp/webview-command-line; chmod 644 /data/local/tmp/webview-command-line"; }

# Android's home screen sometimes hangs on a busy machine, and the message about it then lies over every app and takes their taps. No such messages;
# whether BlitzFlow itself crashed or hung is asked at the end instead.
no_messages() { adb shell settings put global hide_error_dialogs 1; }
broke() { adb shell dumpsys activity exit-info vn.blitz.flow | grep -E "reason=(4|5|6) " -B2 -A2; }
