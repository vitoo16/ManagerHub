[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateRange(1, 2147483647)][int] $ProcessId,
    [Parameter(Mandatory)][string] $Executable,
    [Parameter(Mandatory)][string] $OutputFile,
    [ValidateRange(1, 3600)][int] $Seconds = 30,
    [ValidateRange(50, 10000)][int] $IntervalMs = 250
)

$ErrorActionPreference = 'Stop'
$expected = (Resolve-Path -LiteralPath $Executable).ProviderPath
$process = Get-Process -Id $ProcessId
if ($process.Path -ne $expected) { throw "PID $ProcessId does not belong to $expected" }
$started = $process.StartTime.ToUniversalTime()
$clock = [Diagnostics.Stopwatch]::StartNew()
$file = [IO.File]::Open($OutputFile, 'CreateNew', 'Write', 'Read')
$writer = [IO.StreamWriter]::new($file)

try {
    while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
        $process.Refresh()
        if ($process.HasExited) { break }
        $writer.WriteLine(([ordered]@{
            timestamp = [DateTime]::UtcNow.ToString('o')
            elapsedMs = $clock.Elapsed.TotalMilliseconds
            pid = $process.Id
            processStarted = $started.ToString('o')
            privateBytes = $process.PrivateMemorySize64
            workingSetBytes = $process.WorkingSet64
            cpuSeconds = $process.TotalProcessorTime.TotalSeconds
        } | ConvertTo-Json -Compress))
        $writer.Flush()
        Start-Sleep -Milliseconds $IntervalMs
    }
} finally {
    $writer.Dispose()
    $process.Dispose()
}
