param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [ValidateRange(2, 60)][int]$Seconds = 15,
    [string]$Scenario = 'paused-visible',
    [string]$OutputPath = 'outputs/ui-ux-profile.json'
)
$ErrorActionPreference = 'Stop'
$targetProcess = Get-Process -Id $ProcessId
if ($targetProcess.ProcessName -ne 'muscx_app') { throw 'Select a running muscx_app process.' }
$cpuStart = $targetProcess.TotalProcessorTime.TotalSeconds
$binaryHash = (Get-FileHash -LiteralPath $targetProcess.Path -Algorithm SHA256).Hash
$watch = [Diagnostics.Stopwatch]::StartNew()
$samples = for ($sample = 0; $sample -lt $Seconds; $sample++) {
    Start-Sleep -Seconds 1
    $targetProcess.Refresh()
    if ($targetProcess.HasExited) { throw 'Muscx exited during the sample.' }
    [pscustomobject]@{
        elapsed_seconds = [Math]::Round($watch.Elapsed.TotalSeconds, 3)
        working_set_bytes = $targetProcess.WorkingSet64
        private_bytes = $targetProcess.PrivateMemorySize64
        cpu_seconds = $targetProcess.TotalProcessorTime.TotalSeconds - $cpuStart
        handles = $targetProcess.HandleCount
    }
}
$last = $samples[-1]
$report = [ordered]@{
    recorded_utc = [DateTime]::UtcNow.ToString('o')
    scenario = $Scenario
    process_id = $ProcessId
    executable_sha256 = $binaryHash
    logical_processors = [Environment]::ProcessorCount
    elapsed_seconds = $last.elapsed_seconds
    cpu_percent_one_core = [Math]::Round(100 * $last.cpu_seconds / $last.elapsed_seconds, 3)
    peak_sampled_working_set_bytes = ($samples | Measure-Object working_set_bytes -Maximum).Maximum
    peak_sampled_private_bytes = ($samples | Measure-Object private_bytes -Maximum).Maximum
    scope = 'Process CPU and sampled memory only. This does not measure frame time, audio quality, GPU memory, or network latency.'
    samples = @($samples)
}
$outputFile = [IO.Path]::GetFullPath($OutputPath)
[IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($outputFile)) | Out-Null
$report | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $outputFile -Encoding utf8
[pscustomobject]$report | Select-Object scenario, elapsed_seconds, cpu_percent_one_core, peak_sampled_working_set_bytes, peak_sampled_private_bytes
