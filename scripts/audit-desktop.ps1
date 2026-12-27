param([string]$AuditTool = 'cargo-audit', [string]$Report = 'outputs/desktop-dependency-audit.json', [switch]$Offline)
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
    if ($auditExit -ne 0 -or $audit.vulnerabilities.found -or @($audit.vulnerabilities.list).Count -gt 0) { throw 'Dependency audit failed or reported a vulnerability. See the JSON report.' }
    foreach ($category in $audit.warnings.PSObject.Properties) {
        foreach ($warning in $category.Value) {
            $approved = @($policy.approvedMaintenanceWarnings | Where-Object { $_.id -eq $warning.advisory.id -and $_.name -eq $warning.package.name -and $_.version -eq $warning.package.version })
            if ($category.Name -ne 'unmaintained' -or !$approved.Count) { throw "New dependency warning requires review: $($warning.package.name) $($warning.package.version) $($warning.advisory.id)" }
        }
    }
    Write-Output 'Audit passed: no reported vulnerabilities or yanked packages; only the exact documented maintenance warnings remain.'
} finally { Pop-Location }
