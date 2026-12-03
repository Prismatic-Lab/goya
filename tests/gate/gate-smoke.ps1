# Real-Windows smoke tests of the editable-target gate (Goya 0.1.2). Windows PowerShell 5.1.
#   gate-smoke.ps1 -Exe path\Goya.exe -Part shell|notepad|browser
# Writes gate-<part>.txt (UTF-16); throws on failure. ASCII-only on purpose (Persian built from char codes).
param([string]$Exe, [string]$Part)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class G {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool f);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, StringBuilder l);
  public static string Cls(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
  public static void Focus(IntPtr h) {
    IntPtr fg = GetForegroundWindow(); uint pid;
    uint t = GetWindowThreadProcessId(fg, out pid); uint me = GetCurrentThreadId();
    AttachThreadInput(me, t, true); ShowWindow(h, 5); BringWindowToTop(h); SetForegroundWindow(h); AttachThreadInput(me, t, false);
  }
  public static void Click(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(150); mouse_event(2,0,0,0,UIntPtr.Zero); System.Threading.Thread.Sleep(60); mouse_event(4,0,0,0,UIntPtr.Zero); }
  public static string Text(IntPtr h) { var s = new StringBuilder(4096); SendMessage(h, 0x000D, (IntPtr)4096, s); return s.ToString(); }
}
"@
[G]::SetProcessDPIAware() | Out-Null
$out = "gate-$Part.txt"
function Say($s) { $s | Tee-Object -Append -FilePath $out | Out-Host }
$salam = -join ([char[]](0x0633, 0x0644, 0x0627, 0x0645))        # سلام
$donya = -join ([char[]](0x062F, 0x0646, 0x06CC, 0x0627))        # دنیا

function WindowedProcs { @(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.ProcessName -ne 'Goya' } | ForEach-Object { "$($_.Id):$($_.ProcessName)" }) }

function RunType([string]$text, [int]$delay = 300) {
  $r = "tt-$Part-$([Guid]::NewGuid().ToString('N').Substring(0,6)).txt"
  # one quoted argument string: Windows PowerShell does not quote list items that contain spaces
  $p = Start-Process $Exe -ArgumentList "--test-type `"$text`" --delay $delay --out `"$r`"" -PassThru
  return @{ p = $p; out = $r }
}
function Finish($run) {
  $run.p.WaitForExit(20000) | Out-Null
  if (-not $run.p.HasExited) { $run.p.Kill(); throw "Goya --test-type hung" }
  $txt = Get-Content $run.out -Encoding UTF8 -Raw
  Say ("  exit=" + $run.p.ExitCode); Say ($txt.Trim() -replace '(?m)^', '  | ')
  return @{ code = $run.p.ExitCode; text = $txt }
}

function ExpectBlocked([string]$name, [IntPtr]$h, [scriptblock]$focus) {
  Say "== $name"
  & $focus
  Start-Sleep -Milliseconds 700
  $fg = [G]::GetForegroundWindow()
  Say ("  foreground: " + [G]::Cls($fg) + " ($fg); wanted " + [G]::Cls($h))
  $ok = ($fg -eq $h) -or ([G]::Cls($fg) -eq [G]::Cls($h)) -or ([G]::Cls($h) -eq 'Progman' -and [G]::Cls($fg) -eq 'WorkerW')
  if (-not $ok) { Say "  SKIP: could not put the focus there"; return $false }
  Set-Clipboard -Value 'before'
  $before = WindowedProcs
  $r = Finish (RunType $salam)
  Start-Sleep -Seconds 2
  $after = WindowedProcs
  $new = @($after | Where-Object { $before -notcontains $_ })
  $fg2 = [G]::GetForegroundWindow()
  $clip = Get-Clipboard -Raw
  Say ("  new windowed processes: " + ($new -join ', ')); Say ("  foreground after: " + [G]::Cls($fg2) + " ($fg2)"); Say ("  clipboard == salam: " + ($clip -eq $salam))
  if ($r.code -ne 3) { throw "$name : expected blocked (3), got $($r.code)" }
  if ($r.text -notmatch 'gate: BLOCKED') { throw "$name : no BLOCKED gate line" }
  if ($new.Count -gt 0) { throw "$name : new window(s) appeared: $($new -join ', ')" }
  if ($fg2 -ne $fg) { throw "$name : foreground changed" }
  if ($clip -ne $salam) { throw "$name : text was not copied to the clipboard" }
  Say "  PASS"
  return $true
}

if ($Part -eq 'shell') {
  $tray = [G]::FindWindow('Shell_TrayWnd', $null)
  $prog = [G]::FindWindow('Progman', $null)
  Say "taskbar=$tray desktop=$prog"
  $n = 0
  if ($tray -ne [IntPtr]::Zero) {
    if (ExpectBlocked 'taskbar (Shell_TrayWnd)' $tray { [G]::Focus($tray) }) { $n++ }
  } else { Say "no taskbar on this machine: skipped" }
  if ($prog -ne [IntPtr]::Zero) {
    if (ExpectBlocked 'desktop (Progman)' $prog { (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep -Milliseconds 800; [G]::Focus($prog) }) { $n++ }
  } else { Say "no desktop window on this machine: skipped" }
  # File Explorer item view
  Start-Process explorer.exe '/e,C:\Windows'
  $cab = [IntPtr]::Zero
  for ($i = 0; $i -lt 60 -and $cab -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 500; $cab = [G]::FindWindow('CabinetWClass', $null) }
  if ($cab -ne [IntPtr]::Zero) {
    if (ExpectBlocked 'File Explorer window (item view)' $cab { [G]::Focus($cab) }) { $n++ }
  } else { Say "Explorer window did not open: skipped" }
  # ordinary programs whose focus is a list view (type-to-select, Enter opens) or a button (space clicks)
  foreach ($what in 'list', 'button') {
    $flog = Join-Path (Get-Location) "form-$what.log"
    $fp = Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\form.ps1`" -Focus $what -Log `"$flog`"" -PassThru
    $fh = [IntPtr]::Zero
    for ($i = 0; $i -lt 40 -and $fh -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 500; $fh = [G]::FindWindow($null, "goya-gate-form-$what") }
    if ($fh -eq [IntPtr]::Zero) { Say "form ($what) did not open: skipped"; continue }
    Start-Sleep -Milliseconds 800
    $res = ExpectBlocked "WinForms window, focus on a $what" $fh { [G]::Focus($fh) }
    Start-Sleep -Milliseconds 500
    $events = @(Get-Content $flog | Where-Object { $_ -ne 'ready' })
    Say ("  events the window received: " + ($events -join '; '))
    Stop-Process -Id $fp.Id -Force -ErrorAction SilentlyContinue
    if ($events.Count -gt 0) { throw "the $what window received keystrokes" }
    if ($res) { $n++ }
  }
  if ($n -eq 0) { throw "no shell target could be tested" }
  Say "RESULT: PASS ($n shell targets blocked)"
}

if ($Part -eq 'notepad') {
  $np = Start-Process notepad.exe -PassThru
  $h = [IntPtr]::Zero
  for ($i = 0; $i -lt 30 -and $h -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 500; $np.Refresh(); $h = $np.MainWindowHandle; if ($h -eq [IntPtr]::Zero) { $h = [G]::FindWindow('Notepad', $null) } }
  if ($h -eq [IntPtr]::Zero) { throw "Notepad did not open" }
  Say ("notepad hwnd=$h class=" + [G]::Cls($h))
  [G]::Focus($h); Start-Sleep -Milliseconds 700
  if ([G]::GetForegroundWindow() -ne $h) {
    $rc = New-Object G+RECT; [G]::GetWindowRect($h, [ref]$rc) | Out-Null
    [G]::Click([int](($rc.L + $rc.R) / 2), [int](($rc.T + $rc.B) / 2)); Start-Sleep -Milliseconds 500
  }
  Say ("foreground: " + [G]::Cls([G]::GetForegroundWindow()))
  Say "== type into Notepad"
  $r = Finish (RunType $salam)
  if ($r.code -ne 0) { throw "Notepad: expected typed (0), got $($r.code)" }
  Say "== hold Ctrl while Goya wants to type: it must wait, not send Ctrl+letters"
  [G]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)
  $run = RunType (' ' + $donya) 100
  Start-Sleep -Milliseconds 1500
  [G]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
  $r2 = Finish $run
  if ($r2.code -ne 0) { throw "Notepad (Ctrl held): expected typed (0), got $($r2.code)" }
  if ($r2.text -notmatch 'waiting for') { throw "Goya did not wait for the held Ctrl" }
  Start-Sleep -Milliseconds 500
  # read the text back: UI Automation first, WM_GETTEXT on the edit control as a fallback
  $t = $null
  try {
    $ae = [System.Windows.Automation.AutomationElement]::FromHandle($h)
    $cond = New-Object System.Windows.Automation.OrCondition(
      (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)),
      (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Document)))
    $ed = $ae.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
    $vp = $null
    if ($ed.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$vp)) { $t = $vp.Current.Value }
    elseif ($ed.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern, [ref]$vp)) { $t = $vp.DocumentRange.GetText(-1) }
  } catch { Say "UIA read failed: $_" }
  if (-not $t) { $e = [G]::FindWindowEx($h, [IntPtr]::Zero, 'Edit', $null); if ($e -ne [IntPtr]::Zero) { $t = [G]::Text($e) } }
  Say ("notepad text: [" + $t + "] codes: " + (($t.ToCharArray() | ForEach-Object { '{0:X4}' -f [int]$_ }) -join ' '))
  Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue
  Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  if ($t -ne ($salam + ' ' + $donya)) { throw "Notepad text is not exactly 'salam donya'" }
  Say "RESULT: PASS"
}

if ($Part -eq 'browser') {
  $html = (Resolve-Path 'tests\gate\textarea.html').Path
  $url = 'file:///' + ($html -replace '\\', '/')
  $cands = @(
    @{ n = 'chrome'; p = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe" },
    @{ n = 'msedge'; p = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe" }
  )
  $ok = 0; $bad = 0
  foreach ($b in $cands) {
    if (-not (Test-Path $b.p)) { Say "$($b.n): not installed"; continue }
    Say "== $($b.n) textarea"
    $ud = Join-Path $env:TEMP ("goya-ud-" + $b.n)
    Start-Process $b.p -ArgumentList "--user-data-dir=$ud", '--no-first-run', '--no-default-browser-check', '--disable-sync', '--new-window', $url
    $h = [IntPtr]::Zero
    for ($i = 0; $i -lt 40 -and $h -eq [IntPtr]::Zero; $i++) {
      Start-Sleep -Milliseconds 500
      $pr = Get-Process $b.n -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -like 'goya-gate-test*' } | Select-Object -First 1
      if ($pr) { $h = $pr.MainWindowHandle }
    }
    if ($h -eq [IntPtr]::Zero) { Say "  window with the test page not found"; continue }
    Start-Sleep -Seconds 2
    [G]::Focus($h); Start-Sleep -Milliseconds 800
    Say ("  foreground: " + [G]::Cls([G]::GetForegroundWindow()))
    # cold: Goya is the first UI Automation client to ask this browser
    $r = Finish (RunType $salam)
    Start-Sleep -Milliseconds 700
    $t = $null
    try {
      $ae = [System.Windows.Automation.AutomationElement]::FromHandle($h)
      $el = $ae.FindFirst([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, 't')))
      $vp = $null
      if ($el -and $el.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$vp)) { $t = $vp.Current.Value }
    } catch { Say "  UIA read failed: $_" }
    Say ("  textarea: [" + $t + "]")
    Get-Process $b.n -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    if ($r.code -eq 0 -and $t -eq $salam) { Say "  PASS"; $ok++ } else { Say "  FAIL (exit $($r.code))"; $bad++ }
  }
  # a page whose focus is a button: must be blocked, the button must not be pressed
  foreach ($b in $cands) {
    if (-not (Test-Path $b.p)) { continue }
    Say "== $($b.n) page focused on a button"
    $ud = Join-Path $env:TEMP ("goya-ud-" + $b.n)
    $burl = 'file:///' + (((Resolve-Path 'tests\gate\button.html').Path) -replace '\\', '/')
    Start-Process $b.p -ArgumentList "--user-data-dir=$ud", '--no-first-run', '--no-default-browser-check', '--disable-sync', '--new-window', $burl
    $pr = $null
    for ($i = 0; $i -lt 40 -and -not $pr; $i++) {
      Start-Sleep -Milliseconds 500
      $pr = Get-Process $b.n -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -like 'goya-gate-*' } | Select-Object -First 1
    }
    if (-not $pr) { Say "  window not found"; continue }
    $h = $pr.MainWindowHandle
    Start-Sleep -Seconds 2
    [G]::Focus($h); Start-Sleep -Milliseconds 800
    $r = Finish (RunType $salam)
    Start-Sleep -Milliseconds 800
    $title = (Get-Process -Id $pr.Id).MainWindowTitle
    Say ("  page title after: " + $title)
    Get-Process $b.n -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    if ($r.code -eq 3 -and $title -like 'goya-gate-button*') { Say "  PASS"; $ok++ } else { Say "  FAIL (exit $($r.code))"; $bad++ }
  }
  if ($ok -eq 0 -or $bad) { throw "browser tests: $ok passed, $bad failed" }
  Say "RESULT: PASS ($ok browser(s))"
}
