# Drives the real app on a real Windows desktop: hold Caps Lock, "speak" a recording, look at what other windows received.
param($Exe, $Models, $Out, $Setup)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot/../.."
New-Item -Force -ItemType Directory $Out | Out-Null
$Out = Resolve-Path $Out
$data = Join-Path $Out 'data'; Remove-Item -Recurse -Force $data -ErrorAction Ignore; New-Item -ItemType Directory $data | Out-Null
'{"ui":"vi","welcomed":true,"lang":"vi","auto_update":false}' | Set-Content "$data/settings.json" -Encoding ascii
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  public static void Key(byte k, bool up) { keybd_event(k, 0, up ? 2u : 0u, UIntPtr.Zero); }
  public static string Title() { var b = new StringBuilder(200); GetWindowText(GetForegroundWindow(), b, 200); return b.ToString(); }
  public static void Front(string t) { var h = FindWindow(null, t); Key(0x87, false); Key(0x87, true); SetForegroundWindow(h); }
  /// Every visible window of a process: the window, all of it, and the part of it that is there for the eye. The small button's window is cut to shape.
  static void Each(uint pid, Action<IntPtr, R, R> f) { EnumWindows((h, _) => { uint p; GetWindowThreadProcessId(h, out p); R r, b; if (p == pid && IsWindowVisible(h) && GetWindowRect(h, out r) && r.Rt > r.L) { var s = r; if (GetWindowRgnBox(h, out b) > 1) { s.L = r.L + b.L; s.T = r.T + b.T; s.Rt = r.L + b.Rt; s.B = r.T + b.B; } f(h, r, s); } return true; }, IntPtr.Zero); }
  /// What can be seen of them, as "width x height at left,top".
  public static List<string> Of(uint pid) { var l = new List<string>(); Each(pid, (h, r, s) => l.Add((s.Rt - s.L) + "x" + (s.B - s.T) + " at " + s.L + "," + s.T)); return l; }
  static bool Hit(IntPtr h, int x, int y) { return GetAncestor(WindowFromPoint(new P { X = x, Y = y }), 2) == h; }
  /// Who gets a click on the small button, and who gets one above it, inside its window.
  public static string Reach(uint pid) { var a = "no button"; Each(pid, (h, r, s) => { if (s.T - r.T > 40) a = "button " + Hit(h, (s.L + s.Rt) / 2, (s.T + s.B) / 2) + ", above " + Hit(h, (s.L + s.Rt) / 2, s.T - 20); }); return a; }
  /// Every size in which the main window was on the screen during this time.
  public static string Sizes(uint pid, int ms) { var l = new List<string>(); var t = System.Diagnostics.Stopwatch.StartNew(); while (t.ElapsedMilliseconds < ms) { Each(pid, (h, r, s) => { var z = (s.Rt - s.L) + "x" + (s.B - s.T); if (s.Rt - s.L > 380 && !l.Contains(z)) l.Add(z); }); System.Threading.Thread.Sleep(2); } return string.Join(" then ", l); }
}
'@
$bad = 0
function Check($name, $ok, $got) { if ($ok) { Write-Host "ok   $name" } else { $script:bad++; Write-Host "FAIL $name"; Write-Host "     got: $got" } }
function Shot($n) { $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object Drawing.Bitmap $b.Width, $b.Height; $g = [Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$Out/$n.png"); $g.Dispose() }
function Target($name, $kind, $x) { Start-Process pwsh -ArgumentList '-STA', '-NoProfile', '-WindowStyle', 'Hidden', '-File', "$PSScriptRoot/target.ps1", $name, $kind, "$Out/$name.txt", $x | Out-Null; for ($i = 0; $i -lt 60 -and [W]::FindWindow($null, $name) -eq 0; $i++) { Start-Sleep -Milliseconds 250 }; Start-Sleep -Milliseconds 500; [W]::Front($name); Start-Sleep -Milliseconds 400 }
function Text($name) { if (Test-Path "$Out/$name.txt") { [IO.File]::ReadAllText("$Out/$name.txt") } else { '' } }
function Hist { @(Get-Content "$data/history.jsonl" -Encoding utf8 -ErrorAction Ignore | ForEach-Object { $_ | ConvertFrom-Json }) }
function Until($secs, $f) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $secs) { if (& $f) { return $t.Elapsed.TotalSeconds }; Start-Sleep -Milliseconds 40 }; -1 }

$env:BLITZFLOW_DATA = $data; $env:BLITZFLOW_MODELS = $Models; $env:BLITZFLOW_TEST_WAV = "$root/tests/audio/vi.wav"; $env:BLITZFLOW_TEST_PORT = '9222'; $env:BLITZFLOW_TEST_FILE = "$root/tests/audio/vi.m4a"
$app = Start-Process $Exe -PassThru -RedirectStandardError "$Out/stderr.txt"
$t = Until 40 { [W]::Of($app.Id) -match '^4[23]\dx7' -or [W]::Of($app.Id) -match '^\d{3}x\d{3} ' }
# settings from before 0.1.3, when Vietnamese came with the app: it is fetched once more by itself
$got = Until 90 { Test-Path "$data/models/vi.tzf" }
Start-Sleep 3; Shot '1-main'
Check 'Vietnamese is fetched for somebody who had it' ($got -ge 0 -and -not (Test-Path "$Models/vi.tzf")) (Get-Content "$data/settings.json" -Raw)
Write-Host "     took $([Math]::Round($got)) s"
Check 'the main window opens' ($t -ge 0) ([W]::Of($app.Id) -join '; ')
Write-Host "     windows: $([W]::Of($app.Id) -join '; ')"

# 1: hold, speak, let go: the text lands in the other app and the clipboard is as before
Target 'TargetA' 'text' 100
[Windows.Forms.Clipboard]::SetText('KEEP ME')
Check 'the test window is in front' ([W]::Title() -eq 'TargetA') ([W]::Title())
$caps = [Console]::CapsLock
[W]::Key(0x14, $false); Start-Sleep 6; Shot '2-listening'; Start-Sleep 5; [W]::Key(0x14, $true)
$t = Until 12 { (Text 'TargetA').Length -gt 0 }
Write-Host "     release to paste: $([Math]::Round($t, 2)) s"; Start-Sleep -Milliseconds 700; Shot '3-pasted'
$said = Text 'TargetA'
Check 'the words are pasted' ($said.Split(' ').Count -ge 8) $said
Write-Host "     text: $said"
Check 'the clipboard is given back' ([Windows.Forms.Clipboard]::GetText() -eq 'KEEP ME') ([Windows.Forms.Clipboard]::GetText())
Check 'Caps Lock did not switch on' ([Console]::CapsLock -eq $caps) ([Console]::CapsLock)
Check 'history has it' ((Hist).Count -eq 1 -and -not (Hist)[0].loose) (Get-Content "$data/history.jsonl" -ErrorAction Ignore)

node "$PSScriptRoot/pages.cjs" $Out; if ($LASTEXITCODE) { $bad++ }

# the last page closed the window, and the app went on behind the scenes: opened again, it must not show up in another size first
Check 'closing the window leaves the app running' (-not ([W]::Of($app.Id) -match '^4\d\dx7\d\d at') -and -not $app.HasExited) ([W]::Of($app.Id) -join '; ')
Start-Process $Exe; $seen = [W]::Sizes($app.Id, 6000)
Check 'opened again it has its size from the start' ($seen -match '^4\d\dx7\d\d$') $seen

# 2: a short tap is still Caps Lock
Start-Sleep 5; [W]::Key(0x14, $false); Start-Sleep -Milliseconds 60; [W]::Key(0x14, $true); Start-Sleep -Milliseconds 900
Check 'a tap still toggles Caps Lock' ([Console]::CapsLock -ne $caps) ([Console]::CapsLock)
[W]::Key(0x14, $false); Start-Sleep -Milliseconds 60; [W]::Key(0x14, $true); Start-Sleep -Milliseconds 900

# 3: another app comes to the front while speaking: nothing is pasted there, a panel shows the text
Target 'TargetB' 'text' 560; [W]::Front('TargetA'); Start-Sleep -Milliseconds 400
[W]::Key(0x14, $false); Start-Sleep 5; [W]::Front('TargetB'); Start-Sleep 1; [W]::Key(0x14, $true)
$t = Until 12 { (Hist).Count -eq 2 }; Start-Sleep 1; Shot '4-moved'
Check 'nothing lands in the other app' ((Text 'TargetB') -eq '' -and (Text 'TargetA') -eq $said) (Text 'TargetB')
Check 'it is kept as not pasted' ((Hist)[-1].loose) ((Hist)[-1] | ConvertTo-Json -Compress)
Check 'the panel is on screen' ([bool]([W]::Of($app.Id) -match '^3\d\dx[12]\d\d at')) ([W]::Of($app.Id) -join '; ')
Check 'the panel did not steal the cursor' ([W]::Title() -eq 'TargetB') ([W]::Title())

# 4: nothing there takes text
Target 'TargetC' 'button' 100
[W]::Key(0x14, $false); Start-Sleep 5; [W]::Key(0x14, $true); $t = Until 12 { (Hist).Count -eq 3 }; Start-Sleep 1; Shot '5-nowhere'
Check 'a button is not a field' ((Hist)[-1].loose) ((Hist)[-1] | ConvertTo-Json -Compress)
Check 'the clipboard survived all of it' ([Windows.Forms.Clipboard]::GetText() -eq 'KEEP ME') ([Windows.Forms.Clipboard]::GetText())

# 5: Alt+Shift+Z puts the last text where the cursor is
[W]::Front('TargetB'); Start-Sleep -Milliseconds 500
0x12, 0x10, 0x5A | ForEach-Object { [W]::Key($_, $false) }; Start-Sleep -Milliseconds 80; 0x5A, 0x10, 0x12 | ForEach-Object { [W]::Key($_, $true) }
$t = Until 6 { (Text 'TargetB').Length -gt 0 }; Check 'paste the last one again' ($t -ge 0) (Text 'TargetB')

# 5b: two quick presses listen with no key held, one more ends it, and Caps Lock is as it was
function Tap { [W]::Key(0x14, $false); Start-Sleep -Milliseconds 60; [W]::Key(0x14, $true) }
Start-Sleep 2; $had = (Text 'TargetB').Length; $caps = [Console]::CapsLock
Tap; Start-Sleep -Milliseconds 120; Tap; Start-Sleep 5; Shot '5b-twice'
Check 'nothing is pasted while it still listens' ((Text 'TargetB').Length -eq $had) (Text 'TargetB')
Tap; $t = Until 12 { (Text 'TargetB').Length -gt $had }
Check 'two presses to talk, one more to paste' ($t -ge 0) (Text 'TargetB'); Start-Sleep 1
Check 'Caps Lock is as it was' ([Console]::CapsLock -eq $caps) ([Console]::CapsLock)

# 6: the button hides, and comes out only when the pointer is at its edge
$a = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea; $small = '^(7\d|8\d|9\d|1[0-3]\d)x[4-9]\d at'
[W]::SetCursorPos(300, 300) | Out-Null; $t = Until 20 { -not ([W]::Of($app.Id) -notmatch '^(16x16|4\d\dx7\d\d) at') }
Check 'the button hides by itself' ($t -ge 0) ([W]::Of($app.Id) -join '; ')
[W]::SetCursorPos($a.Width / 2, $a.Bottom - 2) | Out-Null; $t = Until 4 { [bool]([W]::Of($app.Id) -match $small) }; Start-Sleep -Milliseconds 400; Shot '6-dock'
Check 'the button comes out at its edge' ($t -ge 0) ([W]::Of($app.Id) -join '; ')
$to = [W]::Reach($app.Id); Check 'beside the button the mouse reaches the app underneath' ($to -eq 'button True, above False') $to

# 7: drag it to the left edge
$w = [W]::Of($app.Id) -match $small | Select-Object -First 1
if ($w -match '(\d+)x(\d+) at (-?\d+),(-?\d+)') {
  $x = [int]$Matches[3] + 30; $y = [int]$Matches[4] + 24
  [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120
  1..12 | ForEach-Object { [W]::SetCursorPos([int]($x + (12 - $x) * $_ / 12), [int]($y + (300 - $y) * $_ / 12)) | Out-Null; Start-Sleep -Milliseconds 40 }
  Start-Sleep -Milliseconds 300; [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1; Shot '7-dragged'
}
$d = (Get-Content "$data/settings.json" -Raw | ConvertFrom-Json).dock
Check 'dragging moves it to the left edge' ($d.edge -eq 'left') ($d | ConvertTo-Json -Compress)

# 8: click the button to start, click the square to stop; the text still goes to the window behind it
function Click($x, $y) { [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 250; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
[W]::Front('TargetB'); $before = (Text 'TargetB').Length
[W]::SetCursorPos(3, [int](([W]::Of($app.Id) -match $small | Select-Object -First 1) -replace '.*,(-?\d+)$', '$1') + 26) | Out-Null; $t = Until 4 { [bool]([W]::Of($app.Id) -match $small) }
if ((([W]::Of($app.Id) -match $small) | Select-Object -First 1) -match '(\d+)x(\d+) at (-?\d+),(-?\d+)') { Click ([int]$Matches[3] + 38) ([int]$Matches[4] + 26) }
Start-Sleep 5; Shot '8-free'
$w = [W]::Of($app.Id) -notmatch '^(16x16|4\d\dx7\d\d) at' | Select-Object -First 1
if ($w -match '(\d+)x(\d+) at (-?\d+),(-?\d+)') { Click ([int]$Matches[3] + [int]$Matches[1] - 36) ([int]$Matches[4] + 32) }
$t = Until 10 { (Text 'TargetB').Length -gt $before }; Shot '9-free-pasted'
Check 'clicking the button to talk and to stop' ($t -ge 0) "$w; $(Text 'TargetB')"

$all = Get-CimInstance Win32_Process; $ids = @($app.Id); do { $n = $ids.Count; $ids += @($all | Where-Object { $_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids } | ForEach-Object ProcessId) } while ($ids.Count -gt $n)
$ids | ForEach-Object { Get-Process -Id $_ -ErrorAction Ignore } | ForEach-Object { Write-Host ("     memory {0}: {1:n0} MB" -f $_.Name, ($_.PrivateMemorySize64 / 1MB)) }
Check 'the app is still running' (-not $app.HasExited) $app.ExitCode
Get-Content "$Out/stderr.txt" -ErrorAction Ignore | ForEach-Object { "     stderr: $_" }
Stop-Process -Id $app.Id -ErrorAction Ignore

# 8b: with larger text chosen in Windows the windows grow with their pages
$acc = 'HKCU:\Software\Microsoft\Accessibility'; New-Item -Force $acc | Out-Null; Set-ItemProperty $acc TextScaleFactor 115 -Type DWord
Start-Sleep 2
# what was not written down when the app was closed goes on by itself: a file still in line, and one with some words already
$d = Get-Content "$data/data.json" -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable; $was = @($d.meetings)
$d.meetings = @(@{ id = 7001; title = 'cho'; from = 'cho.m4a'; room = $true; file = $true; busy = $true }, @{ id = 7002; title = 'do'; from = 'do.wav'; secs = 4.9; room = $true; file = $true; busy = $true }) + $was
[IO.File]::WriteAllText("$data/data.json", (ConvertTo-Json $d -Depth 20 -Compress))
Copy-Item "$PSScriptRoot/../audio/vi.m4a" "$data/audio/m7001-src"; Copy-Item "$PSScriptRoot/../audio/vi.wav" "$data/audio/m7002-me.wav"; [IO.File]::WriteAllText("$data/audio/m7002-me.json", '[0,[{"t":"truoc","s":0,"e":0.1}]]')
$app = Start-Process $Exe -PassThru -RedirectStandardError "$Out/stderr2.txt"; $seen = [W]::Sizes($app.Id, 8000)
Check 'the window has its size from the start, with larger text too' ($seen -match '^4\d\dx[78]\d\d$') $seen
$left = { @((Get-Content "$data/data.json" -Raw -Encoding utf8 | ConvertFrom-Json).meetings | Where-Object { $_.id -in 7001, 7002 }) }
$t = Until 60 { -not (& $left | Where-Object busy) }; $l = & $left; $l | ForEach-Object { "     $($_.id): $($_.lines.text) $($_.error)" }
Check 'files go on after the app was closed' ($t -ge 0 -and $l.Count -eq 2 -and -not ($l | Where-Object { "$($_.lines.text)" -notlike '*thi*' }) -and "$(($l | Where-Object id -eq 7002).lines.text)" -like 'truoc *' -and -not (Test-Path "$data/audio/m700?-*") -and (Test-Path "$data/audio/m7001.opus") -and (Test-Path "$data/audio/m7002.opus")) "$t; $(Get-ChildItem "$data/audio" -Name); $(ConvertTo-Json $l -Depth 5 -Compress)"
[W]::Front('TargetB'); Start-Sleep 1; Write-Host "     in front: $([W]::Title())"
Tap; Start-Sleep -Milliseconds 120; Tap; Start-Sleep 3; Shot '8b-large-text'
Write-Host "     windows: $([W]::Of($app.Id) -join '; ')"
node "$PSScriptRoot/fits.cjs"; if ($LASTEXITCODE) { $bad++ }
Tap; Start-Sleep 4
# the same inside its own window
[W]::Front('BlitzFlow'); Start-Sleep 1; Write-Host "     in front: $([W]::Title()); $((Hist).Count) in the history"
Tap; Start-Sleep -Milliseconds 120; Tap; Start-Sleep 3; Shot '8c-own-window'; node "$PSScriptRoot/fits.cjs" own; if ($LASTEXITCODE) { $bad++ }
Tap; Start-Sleep 4; Get-Content "$Out/stderr2.txt" -ErrorAction Ignore | ForEach-Object { "     stderr: $_" }
Stop-Process -Id $app.Id -ErrorAction Ignore; Remove-ItemProperty $acc TextScaleFactor; Start-Sleep 2

# 9: a newer version on the (local) release page is fetched, checked and installed by itself, and the app comes back
if ($Setup) {
  $env:BLITZFLOW_TEST_UPDATE = 'http://127.0.0.1:8123/list.json'
  $srv = Start-Process node -ArgumentList "`"$PSScriptRoot/release.cjs`"", "`"$Setup`"" -PassThru -WindowStyle Hidden
  Set-Content "$data/settings.json" '{"ui":"vi","welcomed":true,"lang":"vi"}' -Encoding ascii
  # the installer has to put this back
  $gone = Join-Path (Split-Path $Exe) 'models/get.sh'; Remove-Item $gone
  Start-Sleep 2; $old = Start-Process $Exe -ArgumentList '--hidden' -PassThru
  $t = Until 90 { $old.HasExited -and (Test-Path $gone) -and (Get-Process blitzflow -ErrorAction Ignore) }
  Check 'installs an update by itself and comes back' ($t -ge 0) "exited $($old.HasExited), file $(Test-Path $gone), running $(@(Get-Process blitzflow -ErrorAction Ignore).Count); $(Get-Content "$data/settings.json" -Raw)"
  Write-Host "     took $([Math]::Round($t)) s"
  Check 'it came back without its window' ((Get-CimInstance Win32_Process -Filter "Name='blitzflow.exe'").CommandLine -match '--hidden') (Get-CimInstance Win32_Process -Filter "Name='blitzflow.exe'").CommandLine
  Check 'it will not try the same version twice' ((Get-Content "$data/settings.json" -Raw | ConvertFrom-Json).tried -eq '99.0.0') ''
  Stop-Process -Id $srv.Id -ErrorAction Ignore; Get-Process blitzflow -ErrorAction Ignore | Stop-Process
}
Get-Process pwsh | Where-Object { $_.MainWindowTitle -like 'Target?' } | Stop-Process
exit $bad
