param([string]$Exe = 'desktop/target/release/burnout-desktop.exe')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class BurnoutDesktop {
  [StructLayout(LayoutKind.Sequential)] public struct Point { public int X,Y; }
  [DllImport("user32.dll", SetLastError=true)] public static extern bool GetClientRect(IntPtr handle, out Bounds bounds);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr handle);
  [DllImport("user32.dll", SetLastError=true)] public static extern bool ClientToScreen(IntPtr handle, ref Point point);
  [StructLayout(LayoutKind.Sequential)] public struct Bounds { public int Left,Top,Right,Bottom; }
  [DllImport("user32.dll", SetLastError=true)] public static extern bool GetWindowRect(IntPtr handle, out Bounds bounds);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr handle, int attribute, out Bounds bounds, int size);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr handle);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr handle,int mode);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr handle);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr handle);
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr handle);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr handle, IntPtr after, int x, int y, int w, int h, uint flags);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags,int dx,int dy,uint data,UIntPtr extra);
}
'@
[void][BurnoutDesktop]::SetProcessDPIAware()
$output = Join-Path $PWD 'desktop-screenshots'
$fixture = Join-Path $env:RUNNER_TEMP ('burnout-fixture-' + [guid]::NewGuid())
$dir = New-Item -ItemType Directory -Path (Join-Path $fixture 'sessions') -Force
[void](New-Item -ItemType Directory -Path $output -Force)
$env:CODEX_HOME = $fixture
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $fixture 'webview'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--force-renderer-accessibility'
$utf8 = [Text.UTF8Encoding]::new($false)
$data = @(
    @('Paperroom','58e31901',0,'gpt-5.2',1483100),
    @('Paperroom','58e31902',1,'gpt-5.2-codex',882938),
    @('Paperroom','58e31903',4,'gpt-5.2',423578),
    @('Faultpath','93ec5011',2,'gpt-5.2-codex',927437),
    @('Faultpath','93ec5012',5,'gpt-5.2',1172435)
)
foreach($row in $data) {
    $timestamp = (Get-Date).Date.AddHours(12).AddDays(-$row[2]).ToString('yyyy-MM-ddTHH:mm:ssZ')
    $records = @(
        @{type='session_meta';timestamp=$timestamp;payload=@{id=$row[1];cwd=('C:\Projects\'+$row[0]);timestamp=$timestamp}},
        @{type='turn_context';payload=@{model=$row[3];effort='medium'}},
        @{type='event_msg';payload=@{type='token_count';info=@{total_token_usage=@{total_tokens=$row[4]}}}}
    )
    $lines = foreach($record in $records) { $record | ConvertTo-Json -Compress -Depth 9 }
    [IO.File]::WriteAllText((Join-Path $dir.FullName ($row[1]+'.jsonl')),($lines -join "`n")+"`n",$utf8)
}
$corruptPrefs = $null
$corruptFixture = '{"approved":["C:/unapproved"]'
if ($env:GITHUB_ACTIONS -eq 'true') {
    $appId = (Get-Content 'desktop/tauri.conf.json' -Raw | ConvertFrom-Json).identifier
    $prefsDir = Join-Path $env:LOCALAPPDATA $appId
    $corruptPrefs = Join-Path $prefsDir 'preferences.json'
    if (Test-Path -LiteralPath $corruptPrefs) { throw 'Refusing to overwrite existing Burnout test preferences.' }
    [void](New-Item -ItemType Directory -Path $prefsDir -Force)
    [IO.File]::WriteAllText($corruptPrefs,$corruptFixture,$utf8)
}
$app = Start-Process (Resolve-Path $Exe).Path -PassThru
$shell = New-Object -ComObject WScript.Shell
function Wait-For([scriptblock]$Probe,[string]$Label) {
    for($i=0;$i -lt 120;$i++){
        $app.Refresh()
        if($app.HasExited) { throw "Burnout exited before ${Label}: $($app.ExitCode)" }
        $value = & $Probe
        if($value){return $value}
        Start-Sleep -Milliseconds 250
    }
    throw "Timed out waiting for $Label."
}
function Find-Name([string]$Name,[Windows.Automation.ControlType]$ControlType) {
    try {
        $handle = $app.MainWindowHandle
        if ($handle -eq [IntPtr]::Zero) { return }
        $root = [Windows.Automation.AutomationElement]::FromHandle($handle)
        $cond = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,$Name)
        $found = $root.FindAll([Windows.Automation.TreeScope]::Descendants,$cond)
        foreach($el in $found) {
            if (-not $el.Current.IsOffscreen -and (-not $ControlType -or $el.Current.ControlType -eq $ControlType)) { return $el }
        }
    } catch [Windows.Automation.ElementNotAvailableException] {}
}
function Invoke-Element($el, [string]$Label) {
    $pattern=$null
    if ($el.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        $pattern.Invoke()
        return
    }
    $bounds = $el.Current.BoundingRectangle
    if ($bounds.IsEmpty) { throw "$Label did not expose an invokable control." }
    if ([BurnoutDesktop]::GetForegroundWindow() -ne $app.MainWindowHandle) { throw 'Burnout must be focused for native input.' }
    Click-ScreenPoint ([int]($bounds.Left + $bounds.Width / 2)) ([int]($bounds.Top + $bounds.Height / 2))
}
function Invoke-Control([string]$Name) {
    $el = Wait-For { Find-Name $Name } $Name
    Invoke-Element $el $Name
}
function Find-Prefix([string]$Prefix) {
    try {
        $handle = $app.MainWindowHandle
        if ($handle -eq [IntPtr]::Zero) { return }
        $root = [Windows.Automation.AutomationElement]::FromHandle($handle)
        $found = $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
        foreach($el in $found) {
            if (-not $el.Current.IsOffscreen -and $el.Current.Name.StartsWith($Prefix)) { return $el }
        }
    } catch [Windows.Automation.ElementNotAvailableException] {}
}
function Invoke-Prefix([string]$Prefix) {
    $el = Wait-For { Find-Prefix $Prefix } $Prefix
    Invoke-Element $el $Prefix
}
function Click-ClientPoint([double]$X,[double]$Y,[switch]$FromRight) {
    $handle = $app.MainWindowHandle
    if ([BurnoutDesktop]::GetForegroundWindow() -ne $handle) { throw 'Burnout must be focused for native input.' }
    $scale = [BurnoutDesktop]::GetDpiForWindow($handle) / 96.0
    if ($scale -le 0) { throw 'Could not read the Burnout window DPI.' }
    $center = [BurnoutDesktop+Point]::new()
    $center.X = [int][Math]::Round($X * $scale)
    $center.Y = [int][Math]::Round($Y * $scale)
    if ($FromRight) {
        $client = [BurnoutDesktop+Bounds]::new()
        if (-not [BurnoutDesktop]::GetClientRect($handle,[ref]$client)) { throw 'Could not read the Burnout client bounds.' }
        $center.X = $client.Right - $center.X
    }
    if (-not [BurnoutDesktop]::ClientToScreen($handle,[ref]$center)) { throw 'Could not locate the native control.' }
    Click-ScreenPoint $center.X $center.Y
}
function Click-ScreenPoint([int]$X,[int]$Y) {
    if (-not [BurnoutDesktop]::SetCursorPos($X,$Y)) { throw 'Could not move the pointer to the native control.' }
    [BurnoutDesktop]::mouse_event(0x0002,0,0,0,[UIntPtr]::Zero)
    [BurnoutDesktop]::mouse_event(0x0004,0,0,0,[UIntPtr]::Zero)
}
function Enter-ProfileName([string]$Name) {
    $nameField = Wait-For { Find-Name 'Your name' ([Windows.Automation.ControlType]::Edit) } 'editable name input'
    $nameBounds = $nameField.Current.BoundingRectangle
    if ($nameBounds.IsEmpty) { throw 'The name input has no visible bounds.' }
    Click-ScreenPoint ([int]($nameBounds.Left + $nameBounds.Width / 2)) ([int]($nameBounds.Top + $nameBounds.Height / 2))
    [void](Wait-For {
        $focused = [Windows.Automation.AutomationElement]::FocusedElement
        $focused -and $focused.Current.ControlType -eq [Windows.Automation.ControlType]::Edit -and $focused.Current.Name -eq 'Your name'
    } 'keyboard focus in the name input')
    $shell.SendKeys('^a')
    $shell.SendKeys($Name)
    Invoke-Control 'Save name'
    [void](Wait-For { (Find-Name 'Name saved.') -or (Find-Name $Name) } 'saved profile')
}
function Click-SidebarToggle([string]$Before,[string]$After) {
    [void](Wait-For { Find-Name $Before } $Before)
    Click-ClientPoint 30.5 24.5
    [void](Wait-For { Find-Name $After } $After)
}
function Save-Window([string]$Filename,[string]$Ready) {
    [void](Wait-For { Find-Name $Ready } $Ready)
    [void]$shell.AppActivate($app.Id)
    [void][BurnoutDesktop]::SetForegroundWindow($app.MainWindowHandle)
    [void](Wait-For { [BurnoutDesktop]::GetForegroundWindow() -eq $app.MainWindowHandle } 'foreground Burnout window')
    Start-Sleep -Milliseconds 300
    if ([BurnoutDesktop]::GetForegroundWindow() -ne $app.MainWindowHandle) { throw 'Burnout is no longer the foreground window.' }
    $bounds = [BurnoutDesktop+Bounds]::new()
    # Extended frame bounds exclude the invisible Windows resize margins.
    $frameSize = [Runtime.InteropServices.Marshal]::SizeOf([type][BurnoutDesktop+Bounds])
    if ([BurnoutDesktop]::DwmGetWindowAttribute($app.MainWindowHandle,9,[ref]$bounds,$frameSize) -ne 0) {
        if(-not [BurnoutDesktop]::GetWindowRect($app.MainWindowHandle,[ref]$bounds)) { throw 'Could not find window bounds.' }
    }
    $w = $bounds.Right-$bounds.Left; $h = $bounds.Bottom-$bounds.Top
    if($w -lt 820 -or $h -lt 480) { throw "Unexpected native bounds: ${w}x${h}" }
    $bitmap = [Drawing.Bitmap]::new($w,$h)
    try {
        $g = [Drawing.Graphics]::FromImage($bitmap)
        try { $g.CopyFromScreen($bounds.Left,$bounds.Top,0,0,[Drawing.Size]::new($w,$h)) }
        finally { $g.Dispose() }
        $colors = [Collections.Generic.HashSet[int]]::new()
        for($x=20;$x -lt $w-20;$x+=17){
            for($y=35;$y -lt $h-20;$y+=17){ [void]$colors.Add($bitmap.GetPixel($x,$y).ToArgb()) }
        }
        if($colors.Count -lt 10){ throw 'Desktop capture is blank or locked.' }
        $bitmap.Save((Join-Path $output $Filename),[Drawing.Imaging.ImageFormat]::Png)
        Write-Host "Captured ${Filename}: ${w}x${h} in process $($app.Id)."
    } finally { $bitmap.Dispose() }
}
try {
    [void](Wait-For { $app.MainWindowHandle -ne [IntPtr]::Zero } 'Burnout native window')
    [void](Wait-For { Find-Name 'Set up Burnout' } 'visible first-run screen')
    $startup = [BurnoutDesktop+Bounds]::new()
    $startupSize = [Runtime.InteropServices.Marshal]::SizeOf([type][BurnoutDesktop+Bounds])
    if ([BurnoutDesktop]::DwmGetWindowAttribute($app.MainWindowHandle,9,[ref]$startup,$startupSize) -ne 0) {
        throw 'Could not measure Burnout startup bounds.'
    }
    $work = [Windows.Forms.Screen]::FromHandle($app.MainWindowHandle).WorkingArea
    if ($startup.Left -lt $work.Left -or $startup.Top -lt $work.Top -or $startup.Right -gt $work.Right -or $startup.Bottom -gt $work.Bottom) {
        throw 'Burnout startup window exceeds the usable monitor area.'
    }
    Write-Host "Verified startup window stays within the usable desktop before maximizing: $($startup.Right-$startup.Left)x$($startup.Bottom-$startup.Top)."
    [void][BurnoutDesktop]::ShowWindow($app.MainWindowHandle,3)
    $declaredVersion = (Get-Content 'desktop/tauri.conf.json' -Raw | ConvertFrom-Json).version
    $fileInfo = (Get-Item (Resolve-Path $Exe).Path).VersionInfo
    $embeddedVersion = "$($fileInfo.ProductMajorPart).$($fileInfo.ProductMinorPart).$($fileInfo.ProductBuildPart)"
    if ($embeddedVersion -ne $declaredVersion) { throw "Executable reports $embeddedVersion, expected $declaredVersion." }
    if (Find-Name "v$declaredVersion") { throw "Version label is still visible outside Settings." }
    Save-Window '01-first-launch.png' 'Set up Burnout'
    if ($corruptPrefs) {
        $backup = @(Get-ChildItem -LiteralPath $prefsDir -Filter 'preferences.corrupt-*')
        if ((Test-Path -LiteralPath $corruptPrefs) -or $backup.Count -ne 1 -or
            [IO.File]::ReadAllText($backup[0].FullName) -cne $corruptFixture) {
            throw 'Burnout did not preserve the corrupt settings exactly before opening setup.'
        }
        Write-Host 'Verified clean startup and byte-preserving backup from corrupt preferences.'
    }
    Enter-ProfileName 'Burnout Test User'
    if ($corruptPrefs -and (Get-Content -LiteralPath $corruptPrefs -Raw | ConvertFrom-Json).display_name -cne 'Burnout Test User') {
        throw 'The profile did not reach the preferences file.'
    }
    Invoke-Control 'Start monitoring'
    for($i=0;$i -lt 2;$i++){
        Invoke-Control ("Notifications, " + (2 - $i) + " pending")
        Invoke-Prefix 'Allow monitoring for'
        Invoke-Control 'Allow monitoring'
        Start-Sleep -Milliseconds 1200
    }
    Save-Window '02-projects.png' 'Projects'
    Click-ClientPoint 156 24.5 -FromRight
    Save-Window '08-notifications.png' "You're all caught up!"
    Click-ClientPoint 156 24.5 -FromRight
    Click-ClientPoint 196 24.5 -FromRight
    Save-Window '06-theme-menu.png' 'Choose theme'
    Click-ClientPoint 196 24.5 -FromRight
    Write-Host 'Verified the appearance menu opens from the top toolbar.'
    Click-SidebarToggle 'Collapse sidebar' 'Expand sidebar'
    Save-Window '05-collapsed.png' 'Expand sidebar'
    Click-SidebarToggle 'Expand sidebar' 'Collapse sidebar'
    Write-Host 'Verified sidebar collapse and expand in the Windows executable.'
    Invoke-Control 'Overview'
    Save-Window '03-overview.png' 'Usage over time'
    # Chromium exposes this popover trigger without InvokePattern in WebView2.
    # Click the center verified in the native Overview capture instead.
    Click-ClientPoint 230 24.5 -FromRight
    [void](Wait-For { Find-Name 'Complete sample' } 'native Burnout and WebView2 memory counters')
    Save-Window '11-ram-usage.png' 'Complete sample'
    Click-ClientPoint 230 24.5 -FromRight
    [void](Wait-For { -not (Find-Name 'Complete sample') } 'closed RAM popover')
    Write-Host 'Verified Burnout and WebView2 private resident memory from the Windows process counters.'
    Click-ClientPoint 81.5 24.5
    Save-Window '07-account.png' 'Burnout Test User'
    if (Find-Name 'Your name' ([Windows.Automation.ControlType]::Edit)) { throw 'Account showed the name form before Edit name.' }
    Invoke-Control 'Edit name'
    Enter-ProfileName 'Burnout Edited User'
    [void](Wait-For { Find-Name 'Burnout Edited User' } 'updated account name')
    Write-Host 'Verified the pencil opens an inline name editor and saves the change.'
    Invoke-Control 'Settings'
    [void](Wait-For { Find-Name "v$declaredVersion" } 'version in Settings')
    Write-Host "Verified that the Windows executable and Settings both report v$declaredVersion."
    Save-Window '04-settings.png' 'Monitoring'
    Invoke-Control 'Manage projects'
    [void](Wait-For { Find-Name 'Monitoring permissions' } 'real monitoring permissions')
    Invoke-Control 'Stop monitoring'
    [void](Wait-For { Find-Name 'Stopped' } 'persisted stopped state')
    if ($corruptPrefs) {
        $stored = Get-Content -LiteralPath $corruptPrefs -Raw | ConvertFrom-Json
        $pausedProjects = @($stored.stopped.PSObject.Properties)
        if ($pausedProjects.Count -ne 1 -or @($pausedProjects[0].Value).Count -eq 0) {
            throw 'Stopping monitoring did not preserve the project session totals.'
        }
    }
    Invoke-Control 'Allow monitoring'
    [void](Wait-For { (Find-Name 'Stop monitoring') -and -not (Find-Name 'Stopped') } 'permission restored')
    Save-Window '09-monitoring-permissions.png' 'Monitoring permissions'
    Write-Host 'Verified stop/resume permissions and preserved session usage with real Windows IPC.'
    Invoke-Control 'Back to Projects'
    [void](Wait-For { Find-Name 'Search projects' } 'return from permissions')
    Click-ClientPoint 81.5 24.5
    Invoke-Control 'Settings'
    Invoke-Control 'Tray controls'
    [void](Wait-For { Find-Name 'System tray' } 'tray controls')
    Invoke-Control 'Pause monitoring'
    [void](Wait-For { Find-Name 'Resume monitoring' } 'pause from tray controls')
    if ($corruptPrefs) {
        $stored = Get-Content -LiteralPath $corruptPrefs -Raw | ConvertFrom-Json
        if (-not $stored.paused -or @($stored.paused_usage.PSObject.Properties).Count -lt 1) {
            throw 'Tray pause did not persist the last usage snapshot.'
        }
    }
    Invoke-Control 'Resume monitoring'
    [void](Wait-For { Find-Name 'Pause monitoring' } 'resume from tray controls')
    Save-Window '10-tray-controls.png' 'System tray'
    Invoke-Control 'Settings'
    [void](Wait-For { Find-Name "v$declaredVersion" } 'return from tray controls')
    $handle = $app.MainWindowHandle
    # The captures start maximized. Restoring a minimized maximized window
    # returns it to maximized, so normalize the state before testing the toggle.
    if ([BurnoutDesktop]::IsZoomed($handle)) {
        Invoke-Control 'Restore'
        [void](Wait-For { -not [BurnoutDesktop]::IsZoomed($handle) } 'restore from the capture state')
    }
    [void][BurnoutDesktop]::SetWindowPos($handle,[IntPtr]::Zero,44,44,900,600,0x40)
    Invoke-Control 'Maximize'
    [void](Wait-For { [BurnoutDesktop]::IsZoomed($handle) } 'in-app maximize')
    Invoke-Control 'Restore'
    [void](Wait-For { -not [BurnoutDesktop]::IsZoomed($handle) } 'in-app restore')
    Invoke-Control 'Minimize'
    [void](Wait-For { [BurnoutDesktop]::IsIconic($handle) } 'in-app minimize')
    [void][BurnoutDesktop]::ShowWindow($handle,9)
    [void](Wait-For {
        -not [BurnoutDesktop]::IsIconic($handle) -and -not [BurnoutDesktop]::IsZoomed($handle)
    } 'restored normal window')
    Write-Host 'Verified Windows minimize, maximize, and restore from the in-app buttons.'

    [void]$shell.AppActivate($app.Id)
    [void](Wait-For { [BurnoutDesktop]::GetForegroundWindow() -eq $handle } 'foreground Burnout titlebar')
    $from = [BurnoutDesktop+Bounds]::new()
    if(-not [BurnoutDesktop]::GetWindowRect($handle,[ref]$from)) { throw 'Could not locate the Burnout drag region.' }
    # The leading toolbar now includes Refresh. Start in the empty caption,
    # at the client midpoint and halfway down the 49 CSS px title bar.
    $client = [BurnoutDesktop+Bounds]::new()
    if (-not [BurnoutDesktop]::GetClientRect($handle,[ref]$client)) { throw 'Could not read the Burnout client bounds.' }
    $caption = [BurnoutDesktop+Point]::new()
    $caption.X = [int](($client.Right - $client.Left) / 2)
    $caption.Y = [int](24 * [BurnoutDesktop]::GetDpiForWindow($handle) / 96.0)
    if (-not [BurnoutDesktop]::ClientToScreen($handle,[ref]$caption)) { throw 'Could not locate the Burnout drag region.' }
    $x=$caption.X; $y=$caption.Y
    [void][BurnoutDesktop]::SetCursorPos($x,$y)
    [BurnoutDesktop]::mouse_event(0x0002,0,0,0,[UIntPtr]::Zero)
    try {
        Start-Sleep -Milliseconds 200
        [void][BurnoutDesktop]::SetCursorPos(($x+24),($y+15))
        Start-Sleep -Milliseconds 200
        [void][BurnoutDesktop]::SetCursorPos(($x+51),($y+32))
        Start-Sleep -Milliseconds 200
    } finally { [BurnoutDesktop]::mouse_event(0x0004,0,0,0,[UIntPtr]::Zero) }
    [void](Wait-For {
        $moved = [BurnoutDesktop+Bounds]::new()
        [void][BurnoutDesktop]::GetWindowRect($handle,[ref]$moved)
        ([Math]::Abs($moved.Left-$from.Left) -ge 12)
    } 'movement from dragging the in-app titlebar')
    Write-Host 'Verified Windows repositioning by dragging the in-app titlebar.'

    Invoke-Control 'Close'
    for($i=0;$i -lt 48 -and [BurnoutDesktop]::IsWindow($handle);$i++) { Start-Sleep -Milliseconds 250 }
    if([BurnoutDesktop]::IsWindow($handle)){ throw 'The in-app close button did not close the window.' }
    Write-Host 'Verified Windows close from the in-app button.'
    if (-not $app.WaitForExit(15000)) { throw 'Burnout did not exit when Keep running in the tray was off.' }
    Write-Host 'Verified the Burnout process exited without being killed by the test.'
    # A fresh WebView profile proves the name is restored from the native preferences.
    $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $fixture 'webview-restart'
    $app = Start-Process (Resolve-Path $Exe).Path -PassThru
    [void](Wait-For { $app.MainWindowHandle -ne [IntPtr]::Zero } 'native window after restart')
    [void](Wait-For { Find-Name 'Search projects' ([Windows.Automation.ControlType]::Edit) } 'Projects screen after restart')
    [void]$shell.AppActivate($app.Id)
    [void][BurnoutDesktop]::SetForegroundWindow($app.MainWindowHandle)
    [void](Wait-For { [BurnoutDesktop]::GetForegroundWindow() -eq $app.MainWindowHandle } 'foreground after restart')
    Click-ClientPoint 81.5 24.5
    [void](Wait-For { Find-Name 'Burnout Edited User' } 'saved account name after restart')
    Write-Host 'Verified that the display name survives an actual Windows app restart with fresh WebView storage.'

} finally {
    @('Actual Burnout Windows application window on a hosted runner.', 'Sample projects and telemetry only. Switzer is not installed on this runner.') | Set-Content (Join-Path $output 'capture-notes.txt')
    if(-not $app.HasExited) { Stop-Process -Id $app.Id }
}
