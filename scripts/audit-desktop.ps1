param([string]$AuditTool = 'cargo-audit', [string]$Report = 'outputs/desktop-dependency-audit.json', [switch]$Offline, [string]$CargoTool = 'cargo')
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
Push-Location -LiteralPath $repo
try {
    $policy = Get-Content -LiteralPath docs/desktop-audit-policy.json -Raw | ConvertFrom-Json
    $lockHash = (Get-FileHash -LiteralPath Cargo.lock -Algorithm SHA256).Hash
    if ($lockHash -ne $policy.lockSha256) { throw 'Lockfile changed: re-audit and review the exact maintenance-warning policy.' }
    $parent = Split-Path -Parent $Report
    if ($parent -and !(Test-Path -LiteralPath $parent)) { New-Item -ItemType Directory -Path $parent | Out-Null }
    $auditArgs = @('audit','--json')
    if ($Offline) { $auditArgs += '--no-fetch' }
    & $AuditTool @auditArgs | Out-File -LiteralPath $Report -Encoding utf8
    $auditExit = $LASTEXITCODE
    $audit = Get-Content -LiteralPath $Report -Raw | ConvertFrom-Json
    if ($null -eq $audit.database.'advisory-count' -or $audit.database.'advisory-count' -le 0 -or
        $audit.vulnerabilities.found -isnot [bool] -or
        $null -eq $audit.vulnerabilities.list -or
        $null -eq $audit.warnings) {
        throw 'Invalid or incomplete dependency audit report.'
    }
    $findings = @($audit.vulnerabilities.list)
    if ($auditExit -notin @(0,1) -or ($auditExit -ne 0 -and !$findings.Count) -or
        $audit.vulnerabilities.found -ne ($findings.Count -gt 0)) {
        throw 'Dependency audit failed or reported a vulnerability. See the JSON report.'
    }
    $reviewed = @()
    foreach ($finding in $findings) {
        $entry = @($policy.reviewedNonShippingAdvisories | Where-Object {
            $_.id -eq $finding.advisory.id -and $_.name -eq $finding.package.name -and
            $_.version -eq $finding.package.version -and $_.target -eq 'x86_64-pc-windows-msvc'
        })
        if (!$entry.Count) { throw 'Dependency audit failed or reported a vulnerability. See the JSON report.' }
        $reviewed += $entry[0]
    }
    if ($reviewed.Count) {
        $metadataArgs = @('metadata','--format-version','1','--locked','--filter-platform','x86_64-pc-windows-msvc','--all-features')
        if ($Offline) { $metadataArgs += '--offline' }
        $metadata = & $CargoTool @metadataArgs | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $metadata.version -ne 1 -or !$metadata.packages.Count -or
            !$metadata.resolve.nodes.Count -or !$metadata.workspace_members.Count) { throw 'Windows dependency graph verification failed.' }
        $ids = @($metadata.resolve.nodes | ForEach-Object { $_.id })
        foreach ($member in $metadata.workspace_members) {
            if ($member -notin $ids) { throw 'Windows dependency graph verification failed.' }
        }
        foreach ($entry in $reviewed) {
            if (@($metadata.packages | Where-Object { $_.name -eq $entry.name -and $_.version -eq $entry.version -and $_.id -in $ids }).Count) {
                throw "Reviewed non-shipping vulnerability is present in the Windows graph: $($entry.id)"
            }
        }
        $audit | Add-Member -NotePropertyName desktopAssessment -NotePropertyValue @{
            target='x86_64-pc-windows-msvc'; reviewedNonShippingAdvisories=$reviewed;
            resolvedPackageCount=$ids.Count
        } -Force
        $audit | ConvertTo-Json -Depth 30 | Out-File -LiteralPath $Report -Encoding utf8
    }
    foreach ($category in $audit.warnings.PSObject.Properties) {
        foreach ($warning in $category.Value) {
            $approved = @($policy.approvedMaintenanceWarnings | Where-Object { $_.id -eq $warning.advisory.id -and $_.name -eq $warning.package.name -and $_.version -eq $warning.package.version })
            if ($category.Name -ne 'unmaintained' -or !$approved.Count) { throw "New dependency warning requires review: $($warning.package.name) $($warning.package.version) $($warning.advisory.id)" }
        }
    }
    Write-Output "Windows release audit passed: $($reviewed.Count) reviewed non-shipping findings retained in the full report; only the exact approved maintenance warnings remain."
} finally { Pop-Location }
