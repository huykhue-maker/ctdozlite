#Requires -Version 5.1
<#
.SYNOPSIS
Measure a Windows desktop client and its observed process tree without elevation.
.EXAMPLE
.\benchmark-windows.ps1 -Executable 'C:\Apps\ctdozlite.exe' -Label upstream -Scenario Startup
.EXAMPLE
.\benchmark-windows.ps1 -ProcessId 1234 -Label upstream -Scenario Call -DurationSeconds 900
Press C in the collector console just before connecting and E after ending the call.
#>
[CmdletBinding(DefaultParameterSetName = 'Attach')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Launch')]
    [string] $Executable,

    [Parameter(ParameterSetName = 'Launch')]
    [string] $ArgumentString,

    [Parameter(Mandatory, ParameterSetName = 'Attach')]
    [Alias('ProcessId')]
    [ValidateRange(1, [int]::MaxValue)]
    [int] $RootProcessId,

    [Parameter(Mandatory)]
    [ValidatePattern('^[A-Za-z0-9][A-Za-z0-9_-]{0,39}$')]
    [string] $Label,

    [ValidateSet('Startup', 'Idle', 'Tray', 'Call', 'Workload')]
    [string] $Scenario = 'Idle',

    [ValidateRange(2, 86400)]
    [int] $DurationSeconds = 60,

    [ValidateRange(1, 60)]
    [int] $IntervalSeconds = 2,

    [ValidateRange(1, 120)]
    [int] $StartupTimeoutSeconds = 30,

    [string] $OutputDirectory = 'benchmark-results'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) { throw 'Run this collector on Windows.' }
if ($Scenario -eq 'Startup' -and $PSCmdlet.ParameterSetName -ne 'Launch') { throw 'Use -Executable for startup.' }
if ($IntervalSeconds -gt $DurationSeconds) { throw 'IntervalSeconds must not exceed DurationSeconds.' }
if ($Scenario -eq 'Call') {
    try { $null = [Console]::KeyAvailable } catch { throw 'Call mode requires an interactive console.' }
}

function Get-ProcessTree {
    param([int] $RootId, [datetime] $RootStartUtc, [hashtable] $Known)
    $properties = 'ProcessId','ParentProcessId','CreationDate','ReadTransferCount','WriteTransferCount'
    $rows = Get-CimInstance -ClassName Win32_Process -Property $properties
    $live = @{}
    $tree = @{}
    foreach ($row in $rows) {
        $id = [int] $row.ProcessId
        if (!$row.CreationDate) { continue }
        $started = $row.CreationDate.ToUniversalTime()
        $entry = [pscustomobject]@{ Row = $row; StartUtc = $started }
        $live[$id] = $entry
        # WMI timestamps have less precision than the kernel Process timestamps.
        $rootMatch = $id -eq $RootId -and [Math]::Abs(($started - $RootStartUtc).TotalMilliseconds) -lt 2
        if ($rootMatch -or ($Known.ContainsKey($id) -and $Known[$id].StartUtc -eq $started)) {
            $tree[$id] = $entry
        }
    }
    do {
        $oldCount = $tree.Count
        foreach ($id in $live.Keys) {
            if ($tree.ContainsKey($id)) { continue }
            $entry = $live[$id]
            $parentId = [int] $entry.Row.ParentProcessId
            if ($tree.ContainsKey($parentId) -and $entry.StartUtc -ge $tree[$parentId].StartUtc) {
                $tree[$id] = $entry
            }
        }
    } while ($tree.Count -gt $oldCount)
    return $tree
}

function Get-PhysicalDiskSample {
    $params = @{
        ClassName = 'Win32_PerfRawData_PerfDisk_PhysicalDisk'
        Filter = "Name='_Total'"
        Property = 'DiskReadBytesPersec','DiskWriteBytesPersec'
    }
    $disk = Get-CimInstance @params
    if (!$disk -or $null -eq $disk.DiskReadBytesPersec -or $null -eq $disk.DiskWriteBytesPersec) {
        return $null
    }
    [pscustomobject]@{ Read = [decimal] $disk.DiskReadBytesPersec; Write = [decimal] $disk.DiskWriteBytesPersec }
}

function Measure-RootWindow {
    param([Diagnostics.Process] $Process, [Diagnostics.Stopwatch] $Clock, [int] $Timeout)
    while ($Clock.Elapsed.TotalSeconds -lt $Timeout -and !$Process.HasExited) {
        $Process.Refresh()
        if ($Process.MainWindowHandle -ne [IntPtr]::Zero) {
            return [Math]::Round($Clock.Elapsed.TotalMilliseconds, 1)
        }
        Start-Sleep -Milliseconds 20
    }
    return $null
}

$computer = Get-CimInstance -ClassName Win32_ComputerSystem -Property NumberOfLogicalProcessors -ErrorAction SilentlyContinue
$logicalCpu = if ($computer -and $computer.NumberOfLogicalProcessors -gt 0) {
    [int] $computer.NumberOfLogicalProcessors
} else {
    [Environment]::ProcessorCount
}
$rootWindowMs = $null
if ($PSCmdlet.ParameterSetName -eq 'Launch') {
    $exe = Get-Item -LiteralPath $Executable
    if ($exe.PSIsContainer -or $exe.Extension -ine '.exe') { throw 'Executable must be an EXE file.' }
    $launch = @{ FilePath = $exe.FullName; WorkingDirectory = $exe.DirectoryName; PassThru = $true }
    if ($ArgumentString) { $launch.ArgumentList = $ArgumentString }
    $startupClock = [Diagnostics.Stopwatch]::StartNew()
    $root = Start-Process @launch
    $rootStartUtc = $root.StartTime.ToUniversalTime()
    $rootWindowMs = Measure-RootWindow $root $startupClock $StartupTimeoutSeconds
} else {
    $root = Get-Process -Id $RootProcessId
    $rootStartUtc = $root.StartTime.ToUniversalTime()
}
$rootId = $root.Id
$root.Dispose()

$stamp = [datetime]::UtcNow.ToString('yyyyMMdd-HHmmss')
$runName = '{0}-{1}-{2}-{3}' -f $Label, $Scenario, $stamp, [Guid]::NewGuid().ToString('N').Substring(0, 8)
$runDir = (New-Item -ItemType Directory -Path (Join-Path $OutputDirectory $runName) -Force).FullName
$samplesFile = Join-Path $runDir 'samples.csv'
$summaryFile = Join-Path $runDir 'summary.json'
$phase = if ($Scenario -eq 'Call') { 'PreCall' } else { $Scenario }
$events = [Collections.Generic.List[object]]::new()
if ($Scenario -eq 'Call') { Write-Host 'Press C just before connecting. Press E after ending the call.' }
$phases = [ordered]@{}
$known = @{}
$previous = @{}
$lastDisk = $null
$previousPhase = $null
$previousElapsed = 0.0
$previousUtc = [datetime]::UtcNow
$diskAvailable = $true
$endedReason = 'interrupted'
$clock = [Diagnostics.Stopwatch]::StartNew()
$timeZero = [datetime]::UtcNow
$nextSample = 0.0

try {
    while ($true) {
        $elapsed = $clock.Elapsed.TotalSeconds
        if ($Scenario -eq 'Call') {
            while ([Console]::KeyAvailable) {
                $key = [Console]::ReadKey($true).Key
                if ($key -eq 'C' -and $phase -eq 'PreCall') {
                    $phase = 'Call'
                } elseif ($key -eq 'E' -and $phase -eq 'Call') {
                    $phase = 'PostCall'
                } else {
                    continue
                }
                $events.Add([ordered]@{ phase = $phase; elapsedSeconds = [Math]::Round($elapsed, 3) })
                Write-Host "Recording $phase"
            }
        }

        $tree = Get-ProcessTree $rootId $rootStartUtc $known
        $known = $tree
        $nowUtc = [datetime]::UtcNow
        $elapsed = $clock.Elapsed.TotalSeconds
        $samePhase = $phase -eq $previousPhase -and $elapsed -gt $previousElapsed
        $now = @{}
        $ws = $private = $threads = $handles = $maxHistoricalWs = 0L
        $cpuDelta = 0.0
        $ioReadDelta = $ioWriteDelta = [decimal] 0
        $cpuPairs = $ioPairs = 0
        foreach ($id in $tree.Keys) {
            $entry = $tree[$id]
            $proc = $null
            try {
                $proc = Get-Process -Id $id -ErrorAction Stop
                if ([Math]::Abs(($proc.StartTime.ToUniversalTime() - $entry.StartUtc).TotalMilliseconds) -ge 2) {
                    continue
                }
                $values = @{
                    WorkingSet = $proc.WorkingSet64; Private = $proc.PrivateMemorySize64
                    Peak = $proc.PeakWorkingSet64; Threads = $proc.Threads.Count; Handles = $proc.HandleCount
                    StartUtc = $entry.StartUtc; Cpu = $proc.TotalProcessorTime.TotalSeconds
                    Read = $entry.Row.ReadTransferCount; Write = $entry.Row.WriteTransferCount
                }
            } catch {
                # The process may have exited between WMI and the process query.
                continue
            } finally {
                if ($proc) { $proc.Dispose() }
            }
            $now[$id] = $values
            $ws += $values.WorkingSet
            $private += $values.Private
            $threads += $values.Threads
            $handles += $values.Handles
            $maxHistoricalWs = [Math]::Max($maxHistoricalWs, $values.Peak)

            if (!$samePhase) { continue }
            $old = $previous[$id]
            if (!$old -or $old.StartUtc -ne $values.StartUtc) {
                if ($values.StartUtc -lt $previousUtc -or $values.StartUtc -gt $nowUtc) { continue }
                $old = @{ Cpu = 0.0; Read = 0; Write = 0 }
            }
            if ($values.Cpu -ge $old.Cpu) {
                $cpuDelta += $values.Cpu - $old.Cpu
                $cpuPairs++
            }
            if ($null -ne $values.Read -and $null -ne $values.Write -and
                $null -ne $old.Read -and $null -ne $old.Write -and
                $values.Read -ge $old.Read -and $values.Write -ge $old.Write) {
                $ioReadDelta += [decimal] $values.Read - [decimal] $old.Read
                $ioWriteDelta += [decimal] $values.Write - [decimal] $old.Write
                $ioPairs++
            }
        }
        if (!$now.Count) {
            $endedReason = 'no observable process'
            break
        }

        $disk = $null
        if ($diskAvailable) {
            try { $disk = Get-PhysicalDiskSample } catch { $diskAvailable = $false }
        }
        $diskGood = $samePhase -and $disk -and $lastDisk -and
            $disk.Read -ge $lastDisk.Read -and $disk.Write -ge $lastDisk.Write
        $dt = $elapsed - $previousElapsed
        $stats = $phases[$phase]
        if (!$stats) {
            $stats = @{
                Samples = 0; WorkingSetSumBytes = 0L; PrivateBytesSum = 0L
                PeakWorkingSetBytes = 0L; PeakPrivateBytes = 0L
                LargestLifetimePeakWorkingSetBytes = 0L; PeakThreads = 0L; PeakHandles = 0L
                PeakProcesses = 0; CpuSeconds = 0.0; CpuObservedSeconds = 0.0
                DiskIntervals = 0; DiskReadBytes = [decimal] 0; DiskWriteBytes = [decimal] 0
            }
            $phases[$phase] = $stats
        }
        $stats.Samples++
        $stats.WorkingSetSumBytes += $ws
        $stats.PrivateBytesSum += $private
        $stats.PeakWorkingSetBytes = [Math]::Max($stats.PeakWorkingSetBytes, $ws)
        $stats.PeakPrivateBytes = [Math]::Max($stats.PeakPrivateBytes, $private)
        $stats.LargestLifetimePeakWorkingSetBytes = [Math]::Max($stats.LargestLifetimePeakWorkingSetBytes, $maxHistoricalWs)
        $stats.PeakThreads = [Math]::Max($stats.PeakThreads, $threads)
        $stats.PeakHandles = [Math]::Max($stats.PeakHandles, $handles)
        $stats.PeakProcesses = [Math]::Max($stats.PeakProcesses, $now.Count)
        if ($cpuPairs -gt 0) {
            $stats.CpuSeconds += $cpuDelta
            $stats.CpuObservedSeconds += $dt
        }
        if ($diskGood) {
            $stats.DiskIntervals++
            $stats.DiskReadBytes += $disk.Read - $lastDisk.Read
            $stats.DiskWriteBytes += $disk.Write - $lastDisk.Write
        }

        [pscustomobject][ordered]@{
            TimestampUtc = $nowUtc.ToString('o')
            ElapsedSeconds = [Math]::Round($elapsed, 3)
            Phase = $phase
            ProcessCount = $now.Count
            WorkingSetBytes = $ws
            PrivateBytes = $private
            LargestLifetimePeakWorkingSetBytes = $maxHistoricalWs
            CpuPercentMachine = $(if ($cpuPairs) { [Math]::Round(100 * $cpuDelta / ($dt * $logicalCpu), 4) })
            Threads = $threads
            Handles = $handles
            ProcessIoReadBytesDelta = $(if ($ioPairs) { $ioReadDelta })
            ProcessIoWriteBytesDelta = $(if ($ioPairs) { $ioWriteDelta })
            SystemDiskReadBytesDelta = $(if ($diskGood) { $disk.Read - $lastDisk.Read })
            SystemDiskWriteBytesDelta = $(if ($diskGood) { $disk.Write - $lastDisk.Write })
            CpuProcessCount = $cpuPairs
            ProcessIoCount = $ioPairs
        } | Export-Csv -LiteralPath $samplesFile -Append -NoTypeInformation -Encoding UTF8

        $previous = $now
        $lastDisk = $disk
        $previousPhase = $phase
        $previousElapsed = $elapsed
        $previousUtc = $nowUtc
        if ($elapsed -ge $DurationSeconds) {
            $endedReason = 'duration'
            break
        }
        $nextSample = [Math]::Min($DurationSeconds, $nextSample + $IntervalSeconds)
        while ($nextSample -le $elapsed -and $nextSample -lt $DurationSeconds) {
            $nextSample = [Math]::Min($DurationSeconds, $nextSample + $IntervalSeconds)
        }
        $sleepMs = [int] [Math]::Max(0, 1000 * ($nextSample - $clock.Elapsed.TotalSeconds))
        if ($sleepMs) { Start-Sleep -Milliseconds $sleepMs }
    }
} catch {
    $endedReason = 'collector error'
    throw
} finally {
    $phaseReports = foreach ($phaseName in $phases.Keys) {
        $stats = $phases[$phaseName]
        [pscustomobject][ordered]@{
            Phase = $phaseName
            Samples = $stats.Samples
            AverageWorkingSetBytes = [long] ($stats.WorkingSetSumBytes / $stats.Samples)
            AveragePrivateBytes = [long] ($stats.PrivateBytesSum / $stats.Samples)
            PeakWorkingSetBytes = $stats.PeakWorkingSetBytes
            PeakPrivateBytes = $stats.PeakPrivateBytes
            LargestLifetimePeakWorkingSetBytes = $stats.LargestLifetimePeakWorkingSetBytes
            AverageCpuPercentMachine = $(if ($stats.CpuObservedSeconds -gt 0) {
                [Math]::Round(100 * $stats.CpuSeconds / ($stats.CpuObservedSeconds * $logicalCpu), 4)
            })
            CpuObservedSeconds = [Math]::Round($stats.CpuObservedSeconds, 3)
            PeakThreads = $stats.PeakThreads
            PeakHandles = $stats.PeakHandles
            PeakProcesses = $stats.PeakProcesses
            DiskIntervals = $stats.DiskIntervals
            SystemDiskReadBytes = $(if ($stats.DiskIntervals) { $stats.DiskReadBytes })
            SystemDiskWriteBytes = $(if ($stats.DiskIntervals) { $stats.DiskWriteBytes })
        }
    }
    [ordered]@{
        SchemaVersion = 1
        Client = $Label
        Scenario = $Scenario
        StartUtc = $timeZero.ToString('o')
        LogicalProcessors = $logicalCpu
        IntervalSeconds = $IntervalSeconds
        RequestedDurationSeconds = $DurationSeconds
        StartupMs = $rootWindowMs
        StartupKind = 'launch to first detected main window on root process'
        Complete = $endedReason -eq 'duration' -and $phases.Count -gt 0
        EndReason = $endedReason
        CallMarkersComplete = $(if ($Scenario -eq 'Call') { $events.Count -eq 2 })
        CallMarkers = @($events.ToArray())
        Phases = @($phaseReports | Where-Object { $null -ne $_ })
        DiskScope = 'PhysicalDisk _Total, entire machine'
        ProcessIoScope = 'Win32_Process transfer counters, not disk-only'
    } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $summaryFile -Encoding UTF8
}
if (!$phases.Count) { throw 'No process samples captured. Attach to the actual client PID and retry.' }
Write-Host "Benchmark saved to $runDir"
