param([string]$Executable = "target/release/managerhub-desktop.exe")

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Windows and installed WebView2 are required.' }
if (Get-Process -Name 'managerhub-desktop' -ErrorAction SilentlyContinue) {
    throw 'Close existing ManagerHub desktop instances before isolated smoke testing.'
}
$exe = (Resolve-Path -LiteralPath $Executable).Path
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$smokeProfile = Join-Path ([System.IO.Path]::GetTempPath()) ("managerhub-smoke-" + [guid]::NewGuid().ToString('N'))
$oldProfile = $env:WEBVIEW2_USER_DATA_FOLDER
$root = $null
$clock = [Diagnostics.Stopwatch]::StartNew()
$samples = [System.Collections.Generic.List[object]]::new()
try {
    $env:WEBVIEW2_USER_DATA_FOLDER = $smokeProfile
    $root = Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru
    $env:WEBVIEW2_USER_DATA_FOLDER = $oldProfile

    function Get-ProcessTreeSample {
        $snapshot = @(Get-CimInstance Win32_Process)
        $ids = [System.Collections.Generic.HashSet[int]]::new()
        [void]$ids.Add($root.Id)
        foreach ($item in $snapshot) {
            if ($item.Name -eq 'msedgewebview2.exe' -and ([string]$item.CommandLine).IndexOf($smokeProfile, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                [void]$ids.Add([int]$item.ProcessId)
            }
        }
        do {
            $count = $ids.Count
            foreach ($item in $snapshot) {
                if ($ids.Contains([int]$item.ParentProcessId)) { [void]$ids.Add([int]$item.ProcessId) }
            }
        } while ($ids.Count -ne $count)
        $processes = @(Get-Process -Id @($ids) -ErrorAction SilentlyContinue)
        if ($processes.ProcessName -contains 'node') { throw 'Runtime Node process detected.' }
        $cpu = @{}
        foreach ($process in $processes) { $cpu[$process.Id] = $process.TotalProcessorTime.TotalSeconds }
        [pscustomobject]@{
            elapsedMs = $clock.Elapsed.TotalMilliseconds
            privateMiB = ($processes | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
            workingSetMiB = ($processes | Measure-Object WorkingSet64 -Sum).Sum / 1MB
            webviewCount = @($processes | Where-Object ProcessName -eq 'msedgewebview2').Count
            cpu = $cpu
        }
    }

    $startupMs = $null
    while ($clock.Elapsed.TotalSeconds -lt 30) {
        $root.Refresh()
        if ($root.HasExited) { throw 'Desktop process exited before the UI loaded.' }
        $samples.Add((Get-ProcessTreeSample))
        if ($root.MainWindowHandle -ne [IntPtr]::Zero) {
            $window = [System.Windows.Automation.AutomationElement]::FromHandle($root.MainWindowHandle)
            foreach ($label in @('Open local .fm', 'Mở .fm trên máy')) {
                $condition = [System.Windows.Automation.PropertyCondition]::new(
                    [System.Windows.Automation.AutomationElement]::NameProperty, $label)
                if ($window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
                    $startupMs = $clock.Elapsed.TotalMilliseconds
                    break
                }
            }
            if ($null -ne $startupMs) { break }
        }
        Start-Sleep -Milliseconds 250
    }
    if ($null -eq $startupMs) { throw 'The native renderer did not expose its Open local .fm control.' }

    # Allow the renderer and WebView2 subprocesses to settle, then sample idle CPU and memory.
    $idleStart = $clock.Elapsed.TotalSeconds
    $idle = [System.Collections.Generic.List[object]]::new()
    while (($clock.Elapsed.TotalSeconds - $idleStart) -lt 15) {
        $root.Refresh()
        if ($root.HasExited) { throw 'Desktop process exited during the idle smoke test.' }
        $sample = Get-ProcessTreeSample
        $samples.Add($sample)
        if (($clock.Elapsed.TotalSeconds - $idleStart) -ge 5) { $idle.Add($sample) }
        Start-Sleep -Milliseconds 500
    }
    if ($idle.Count -lt 2 -or $idle[$idle.Count - 1].webviewCount -lt 1) {
        throw 'Could not account for the WebView2 process tree.'
    }
    $ownedIds = $idle[$idle.Count - 1].cpu
    $listeners = @(Get-NetTCPConnection -State Listen | Where-Object { $ownedIds.ContainsKey([int]$_.OwningProcess) })
    if ($listeners.Count -gt 0) { throw 'A packaged ManagerHub process opened a listening TCP socket.' }
    $cpuSeconds = 0.0
    for ($index = 1; $index -lt $idle.Count; $index++) {
        $previous = $idle[$index - 1].cpu
        $current = $idle[$index].cpu
        foreach ($pidKey in $current.Keys) {
            if ($previous.ContainsKey($pidKey)) { $cpuSeconds += [Math]::Max(0, $current[$pidKey] - $previous[$pidKey]) }
        }
    }
    $duration = ($idle[$idle.Count - 1].elapsedMs - $idle[0].elapsedMs) / 1000
    $result = [pscustomobject]@{
        startupMs = [Math]::Round($startupMs, 1)
        stablePrivateMiB = [Math]::Round(($idle | Measure-Object privateMiB -Average).Average, 1)
        sampledPeakPrivateMiB = [Math]::Round(($samples | Measure-Object privateMiB -Maximum).Maximum, 1)
        sampledPeakWorkingSetMiB = [Math]::Round(($samples | Measure-Object workingSetMiB -Maximum).Maximum, 1)
        idleCpuPercent = [Math]::Round(100 * $cpuSeconds / ($duration * [Environment]::ProcessorCount), 2)
        samples = $samples.Count
        webviewProcesses = ($samples | Measure-Object webviewCount -Maximum).Maximum
    }
    $result | ConvertTo-Json -Compress
    if ($result.stablePrivateMiB -gt 200 -or $result.sampledPeakPrivateMiB -gt 350 -or $result.idleCpuPercent -gt 1) {
        throw 'Desktop startup resource budget exceeded.'
    }
} finally {
    $env:WEBVIEW2_USER_DATA_FOLDER = $oldProfile
    if ($null -ne $root) {
        $root.Refresh()
        if (-not $root.HasExited) {
            [void]$root.CloseMainWindow()
            if (-not $root.WaitForExit(10000)) {
                Stop-Process -Id $root.Id -ErrorAction SilentlyContinue
            }
        }
    }
    # Wait for this isolated WebView2 tree to release its profile. Do not kill
    # arbitrary browser or game processes.
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        $remaining = @(Get-CimInstance Win32_Process | Where-Object {
            $_.Name -eq 'msedgewebview2.exe' -and ([string]$_.CommandLine).IndexOf($smokeProfile, [StringComparison]::OrdinalIgnoreCase) -ge 0
        })
        if ($remaining.Count -eq 0) { break }
        Start-Sleep -Milliseconds 500
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($remaining.Count -ne 0) { throw 'Isolated WebView2 subprocesses did not exit.' }
    # This is a disposable test profile, never the user's actual WebView2 data.
    if (Test-Path -LiteralPath $smokeProfile) {
        Remove-Item -LiteralPath $smokeProfile -Recurse -Force
    }
}
