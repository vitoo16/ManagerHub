[CmdletBinding(DefaultParameterSetName = 'Smoke')]
param(
    [Parameter(Mandatory = $true, ParameterSetName = 'Smoke')][string]$ReleaseDirectory,
    [Parameter(ParameterSetName = 'Smoke')][switch]$Installed,
    [Parameter(ParameterSetName = 'Smoke')][ValidateRange(3, 20)][int]$Runs = 5,
    [Parameter(Mandatory = $true, ParameterSetName = 'Preflight')][switch]$HostPreflight
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'BLOCKED: Windows desktop is required.' }
# The Node runner decodes stdout as UTF-8, including paths from Windows PowerShell 5.1.
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
function Get-SmokeHost {
    $scopes = [ordered]@{}
    foreach ($entry in Get-ExecutionPolicy -List) {
        $scopes[$entry.Scope.ToString()] = $entry.ExecutionPolicy.ToString()
    }
    [pscustomobject]@{
        executablePath = (Get-Process -Id $PID).Path
        version = $PSVersionTable.PSVersion.ToString()
        edition = $PSVersionTable.PSEdition
        executionPolicy = (Get-ExecutionPolicy).ToString()
        executionPolicyScopes = [pscustomobject]$scopes
    }
}
if ($HostPreflight) {
    $hostEvidence = Get-SmokeHost
    if ($hostEvidence.executionPolicy -notin @('AllSigned', 'RemoteSigned', 'Unrestricted')) {
        throw "BLOCKED: unsupported effective smoke execution policy $($hostEvidence.executionPolicy)."
    }
    if ([Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA') {
        throw 'BLOCKED: the native smoke requires a single-threaded apartment.'
    }
    $null = Get-FileHash -LiteralPath $PSCommandPath -Algorithm SHA256
    $null = Get-CimInstance Win32_Process -Filter "ProcessId=$PID" -Property ProcessId,ParentProcessId,Name
    $null = Get-CimInstance Win32_Processor -Property Name
    $null = Get-CimInstance Win32_ComputerSystem -Property TotalPhysicalMemory
    $null = Get-NetTCPConnection -State Listen
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $null = [System.Windows.Automation.AutomationElement], [System.Windows.Automation.PropertyCondition],
        [System.Windows.Automation.TreeScope]
    $hostEvidence | ConvertTo-Json -Depth 3 -Compress
    return
}
if (Get-Process -Name 'managerhub-desktop-native' -ErrorAction SilentlyContinue) {
    throw 'Close existing ManagerHub Native windows before the isolated smoke test.'
}
$stage = (Resolve-Path -LiteralPath $ReleaseDirectory).Path
$receiptPath = Join-Path $stage 'candidate-receipt.json'
$manifestPath = Join-Path $stage 'payload\release-manifest.json'
$receipt = Get-Content -LiteralPath $receiptPath -Raw | ConvertFrom-Json
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
$hostEvidence = Get-SmokeHost
if ($receipt.smokeHost) {
    foreach ($field in @('executablePath', 'version', 'edition', 'executionPolicy')) {
        if ($hostEvidence.$field -ne $receipt.smokeHost.$field) {
            throw "Native smoke host no longer matches preflight: $field"
        }
    }
    foreach ($scope in @('MachinePolicy', 'UserPolicy', 'Process', 'CurrentUser', 'LocalMachine')) {
        if ($hostEvidence.executionPolicyScopes.$scope -ne $receipt.smokeHost.executionPolicyScopes.$scope) {
            throw "Native smoke execution policy no longer matches preflight: $scope"
        }
    }
}
function Get-Sha([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}
if ($receipt.schema -ne 'managerhub.gpui-candidate-receipt.v1' -or
    $manifest.schema -ne 'managerhub.gpui-candidate.v1' -or
    $receipt.productionAccepted -ne $false -or $manifest.productionAccepted -ne $false -or
    $manifest.target -ne 'x86_64-pc-windows-msvc' -or
    $manifest.source.head -ne $receipt.source.head -or
    (Get-Sha $manifestPath) -ne $receipt.manifestSha256 -or
    $receipt.installer.name -ne 'ManagerHub-Native-Setup.exe' -or
    (Get-Sha (Join-Path $stage 'ManagerHub-Native-Setup.exe')) -ne $receipt.installer.sha256) {
    throw 'Native candidate receipt or payload manifest does not match.'
}
$directory = Join-Path $stage 'payload'
if ($Installed) {
    $directory = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\ManagerHub Native\current'
    if ((Get-Sha (Join-Path $directory 'release-manifest.json')) -ne $receipt.manifestSha256) {
        throw 'Installed native version does not match the exact staged manifest.'
    }
}
$allowed = @('managerhub-desktop-native.exe', 'THIRD-PARTY-NOTICES.txt', 'BeVietnamPro-OFL.txt')
if ($manifest.files.Count -ne $allowed.Count) { throw 'Invalid manifest file set.' }
foreach ($name in $allowed) {
    $rows = @($manifest.files | Where-Object { $_.name -ceq $name })
    if ($rows.Count -ne 1 -or (Get-Sha (Join-Path $directory $name)) -ne $rows[0].sha256) {
        throw "Candidate file hash mismatch: $name"
    }
}
$exe = Join-Path $directory 'managerhub-desktop-native.exe'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$results = [System.Collections.Generic.List[object]]::new()

function Get-Sample($Root, $Known, $Clock) {
    $snapshot = @(Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name)
    do {
        $count = $Known.Count
        foreach ($p in $snapshot) {
            if ($Known.Contains([int]$p.ParentProcessId)) { [void]$Known.Add([int]$p.ProcessId) }
        }
    } while ($count -ne $Known.Count)
    $processes = @(Get-Process -Id @($Known) -ErrorAction SilentlyContinue)
    if ($processes.ProcessName -match '^(node|msedgewebview2|electron|chrome|chromium)$') {
        throw 'Browser or Node runtime detected in the native process tree.'
    }
    $cpu = @{}
    foreach ($p in $processes) { $cpu[$p.Id] = $p.TotalProcessorTime.TotalSeconds }
    [pscustomobject]@{
        elapsedMs = $Clock.Elapsed.TotalMilliseconds
        privateMiB = ($processes | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
        workingMiB = ($processes | Measure-Object WorkingSet64 -Sum).Sum / 1MB
        cpu = $cpu
    }
}
function Test-LoadGameControl($Root) {
    $Root.Refresh()
    if ($Root.HasExited) { throw 'Candidate exited before native UI loaded.' }
    if ($Root.MainWindowHandle -eq [IntPtr]::Zero) { return $false }
    $window = [System.Windows.Automation.AutomationElement]::FromHandle($Root.MainWindowHandle)
    foreach ($label in @('Load Game', 'Kết nối game')) {
        $condition = [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::NameProperty, $label)
        $element = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
        if ($element -and $element.Current.IsEnabled -and -not $element.Current.IsOffscreen) { return $true }
    }
    return $false
}

for ($i = 0; $i -lt $Runs; $i++) {
    $root = $null
    $known = [System.Collections.Generic.HashSet[int]]::new()
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $samples = [System.Collections.Generic.List[object]]::new()
    try {
        $root = Start-Process -FilePath $exe -WorkingDirectory $directory -PassThru
        [void]$known.Add($root.Id)
        $startup = $null
        while ($clock.Elapsed.TotalSeconds -lt 30) {
            # Test the enabled accessible control before the expensive tree sample.
            if (Test-LoadGameControl $root) {
                $startup = $clock.Elapsed.TotalMilliseconds
                break
            }
            $samples.Add((Get-Sample $root $known $clock))
            Start-Sleep -Milliseconds 50
        }
        if ($null -eq $startup) {
            throw 'BLOCKED: native Load Game control is not available through Windows UI Automation.'
        }
        # Start-up polling excludes the expensive TCP inventory. Account for
        # the complete observed tree after the UI is interactive and during idle.
        $samples.Add((Get-Sample $root $known $clock))
        $listeners = @(Get-NetTCPConnection -State Listen -ErrorAction Stop | Where-Object { $known.Contains([int]$_.OwningProcess) })
        if ($listeners.Count -ne 0) { throw 'The candidate opened a listening TCP socket.' }
        $idle = [System.Collections.Generic.List[object]]::new()
        $idleStart = $clock.Elapsed.TotalSeconds
        while (($clock.Elapsed.TotalSeconds - $idleStart) -lt 15) {
            $root.Refresh()
            if ($root.HasExited) { throw 'Candidate exited during idle.' }
            $sample = Get-Sample $root $known $clock
            $samples.Add($sample)
            $listeners = @(Get-NetTCPConnection -State Listen -ErrorAction Stop | Where-Object { $known.Contains([int]$_.OwningProcess) })
            if ($listeners.Count -ne 0) { throw 'The candidate opened a listening TCP socket.' }
            if (($clock.Elapsed.TotalSeconds - $idleStart) -ge 5) { $idle.Add($sample) }
            Start-Sleep -Milliseconds 500
        }
        if ($idle.Count -lt 2) { throw 'Insufficient idle samples.' }
        $totalCpu = 0.0
        for ($j = 1; $j -lt $idle.Count; $j++) {
            $prior = $idle[$j - 1].cpu
            $current = $idle[$j].cpu
            foreach ($id in $current.Keys) {
                if ($prior.ContainsKey($id)) { $totalCpu += [Math]::Max(0, $current[$id] - $prior[$id]) }
            }
        }
        $duration = ($idle[$idle.Count - 1].elapsedMs - $idle[0].elapsedMs) / 1000
        $results.Add([pscustomobject]@{
            startupMs = [Math]::Round($startup, 2)
            meanPrivateMiB = [Math]::Round(($idle | Measure-Object privateMiB -Average).Average, 2)
            peakPrivateMiB = [Math]::Round(($samples | Measure-Object privateMiB -Maximum).Maximum, 2)
            peakWorkingMiB = [Math]::Round(($samples | Measure-Object workingMiB -Maximum).Maximum, 2)
            idleCpuPercent = [Math]::Round(100 * $totalCpu / ($duration * [Environment]::ProcessorCount), 3)
        })
        if (-not $root.CloseMainWindow() -or -not $root.WaitForExit(10000)) { throw 'Native window did not close cleanly.' }
        if ($root.ExitCode -ne 0) { throw 'Native candidate returned a nonzero process exit.' }
        $survivors = @(Get-Process -Id @($known) -ErrorAction SilentlyContinue)
        if ($survivors.Count -ne 0) { throw 'Candidate process-tree cleanup failed.' }
    } finally {
        # Only the process launched by this run may be stopped on a failed test.
        if ($root -and -not $root.HasExited) {
            [void]$root.CloseMainWindow()
            if (-not $root.WaitForExit(3000)) { $root.Kill(); $root.WaitForExit() }
        }
    }
}
$ordered = @($results | ForEach-Object startupMs | Sort-Object)
$p95 = $ordered[[Math]::Ceiling($ordered.Count * 0.95) - 1]
$stable = ($results | Measure-Object meanPrivateMiB -Maximum).Maximum
$peak = ($results | Measure-Object peakPrivateMiB -Maximum).Maximum
$cpu = ($results | Measure-Object idleCpuPercent -Average).Average
$passed = $p95 -le 1500 -and $stable -le 200 -and $peak -le 350 -and $cpu -le 1
$report = [pscustomobject]@{
    schema = 'managerhub.gpui-no-save-smoke.v1'
    sourceHead = $manifest.source.head
    binarySha256 = Get-Sha $exe
    installed = [bool]$Installed
    smokeHost = $hostEvidence
    osVersion = [Environment]::OSVersion.Version.ToString()
    logicalProcessors = [Environment]::ProcessorCount
    hardware = [pscustomobject]@{
        cpu = (@(Get-CimInstance Win32_Processor | Select-Object -ExpandProperty Name) -join '; ')
        memoryMiB = [Math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1MB)
    }
    sampleCount = $Runs
    p95StartupMs = $p95
    maxMeanPrivateMiB = $stable
    sampledPeakPrivateMiB = $peak
    meanIdleCpuPercent = $cpu
    passedNoSaveSmoke = $passed
    productionAccepted = $false
    runs = $results.ToArray()
}
$path = Join-Path $stage ("smoke-" + $(if ($Installed) { 'installed' } else { 'portable' }) + "-" + [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssffff') + '.json')
$report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $path -Encoding UTF8
$report | ConvertTo-Json -Depth 6
if (-not $passed) { throw 'Native no-save smoke exceeded the existing resource budget.' }
