<#
.SYNOPSIS
Measures the desktop application with every WebView2 process it starts.
Takes about a minute and opens its window.
.DESCRIPTION
Memory is the private working set, the figure of Task Manager. Adding whole
working sets would count shared pages several times.
#>
param(
    [string] $Binary = (Join-Path $PSScriptRoot '..\target\release\optimizer-desktop.exe'),
    [int] $Seconds = 15
)
$ErrorActionPreference = 'Stop'
$Binary = (Resolve-Path $Binary).Path
$env:OPTIMIZER_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) "optimizer-measure-$PID"

function Get-Tree([int] $Root) {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate
    $start = ($all | Where-Object ProcessId -eq $Root).CreationDate
    $found = @($Root)
    do {
        $count = $found.Count
        # The date discards processes whose real parent had a reused number.
        $found = @($found) + @($all | Where-Object {
            $_.ParentProcessId -in $found -and $_.ProcessId -notin $found -and $_.CreationDate -ge $start
        } | ForEach-Object { [int] $_.ProcessId })
    } while ($found.Count -gt $count)
    $found
}

function Get-CpuTime([int[]] $Ids) {
    (Get-Process -Id $Ids -ErrorAction SilentlyContinue |
        ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
}

function Measure-Use([string] $Label, [int] $Root) {
    $ids = Get-Tree $Root
    $before = Get-CpuTime $ids
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $Seconds
    $cpu = (Get-CpuTime $ids) - $before
    $elapsed = $clock.Elapsed.TotalMilliseconds
    $memory = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process |
        Where-Object { $_.IDProcess -in $ids }
    $own = ($memory | Where-Object IDProcess -eq $Root).WorkingSetPrivate / 1MB
    $total = ($memory | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
    '{0,-10} {1} processes   memory {2:n0} MiB (own process {3:n0} MiB)   CPU {4:n2} % of the machine' -f `
        $Label, $ids.Count, $total, $own, ($cpu / $elapsed / [Environment]::ProcessorCount * 100)
}

Add-Type -Namespace Native -Name Window -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string type, string title);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int command);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr first, IntPtr second);
'@

# MainWindowHandle can return a temporary window of the start.
function Get-AppWindow([Diagnostics.Process] $App) {
    $window = [Native.Window]::FindWindow('Tauri Window', 'Optimizer')
    [uint32] $owner = 0
    [void] [Native.Window]::GetWindowThreadProcessId($window, [ref] $owner)
    if ($owner -eq $App.Id -and [Native.Window]::IsWindowVisible($window)) { $window }
}

function Close-App([Diagnostics.Process] $App) {
    [void] [Native.Window]::PostMessage((Get-AppWindow $App), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    if (-not $App.WaitForExit(5000)) {
        $App.Kill()
        throw 'the application does not end when its window closes'
    }
    # WebView2 ends a little later, and a new instance would share it.
    Start-Sleep -Seconds 2
}

$starts = foreach ($run in 1..5) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process $Binary -PassThru
    while (-not (Get-AppWindow $process)) {
        if ($process.HasExited) { throw "exited with code $($process.ExitCode)" }
        if ($clock.Elapsed.TotalSeconds -gt 20) { $process.Kill(); throw 'no window' }
        Start-Sleep -Milliseconds 20
    }
    $clock.ElapsedMilliseconds
    # Also covers closing at different moments of the start.
    Start-Sleep -Milliseconds (400 * $run)
    if ($run -lt 5) { Close-App $process }
}
"window visible after $($starts -join ', ') ms"
try {
    Start-Sleep -Seconds 5
    Measure-Use 'visible' $process.Id
    [void] [Native.Window]::ShowWindow((Get-AppWindow $process), 6)
    Start-Sleep -Seconds 3
    Measure-Use 'minimized' $process.Id
}
finally {
    Close-App $process
}
