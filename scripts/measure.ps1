<#
.SYNOPSIS
Measures the resources used by the release binary itself. Takes about a minute.
.DESCRIPTION
Reports start-up time, and the processor time and memory of `monitor`.
Processor use is given as a share of the whole machine, like Task Manager.
#>
param(
    [string] $Binary = (Join-Path $PSScriptRoot '..\target\release\optimizer.exe'),
    [int] $Seconds = 20
)
$ErrorActionPreference = 'Stop'
$Binary = (Resolve-Path $Binary).Path
$cores = [Environment]::ProcessorCount
$env:OPTIMIZER_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) "optimizer-measure-$PID"

function Measure-Start([string[]] $Arguments, [int] $Runs) {
    $times = 1..$Runs | ForEach-Object {
        (Measure-Command { & $Binary @Arguments | Out-Null }).TotalMilliseconds
    } | Sort-Object
    '{0,-28} median {1,6:n0} ms   min {2,6:n0}   max {3,6:n0}   ({4} runs)' -f `
        ($Arguments -join ' '), $times[[int][math]::Floor($Runs / 2)], $times[0], $times[-1], $Runs
}

function Measure-Monitor([int] $Interval) {
    $output = [IO.Path]::GetTempFileName()
    $process = Start-Process $Binary -PassThru -WindowStyle Hidden -RedirectStandardOutput $output `
        -ArgumentList 'monitor', '--json', '--interval', $Interval
    try {
        # Leaves start-up and the first samples out of the measurement.
        Start-Sleep -Seconds 3
        $process.Refresh()
        $before = $process.TotalProcessorTime
        $clock = [Diagnostics.Stopwatch]::StartNew()
        Start-Sleep -Seconds $Seconds
        $process.Refresh()
        $cpu = ($process.TotalProcessorTime - $before).TotalMilliseconds
        $elapsed = $clock.Elapsed.TotalMilliseconds
        $samples = (Get-Content $output | Measure-Object -Line).Lines
        'monitor every {0,5} ms        CPU {1:n2} % of the machine ({2:n1} % of a core)   working set {3:n1} MiB   private {4:n1} MiB   {5} samples' -f `
            $Interval, ($cpu / $elapsed / $cores * 100), ($cpu / $elapsed * 100), `
            ($process.WorkingSet64 / 1MB), ($process.PrivateMemorySize64 / 1MB), $samples
    }
    finally {
        if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
        Remove-Item $output
    }
}

"$((Get-CimInstance Win32_Processor).Name), $cores threads, $((Get-Process).Count) processes, binary $([math]::Round((Get-Item $Binary).Length / 1MB, 1)) MiB"
Measure-Start @('config', 'show') 15
Measure-Start @('info') 10
Measure-Monitor 1000
Measure-Monitor 5000
if (Test-Path $env:OPTIMIZER_DATA_DIR) { throw 'read-only commands wrote to the data directory' }
