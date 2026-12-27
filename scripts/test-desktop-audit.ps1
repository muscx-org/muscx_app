# Verify fail-closed policy behavior using a synthetic auditor and isolated copies.
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$fixture = Join-Path $repo ('outputs/audit-policy-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path (Join-Path $fixture 'scripts'), (Join-Path $fixture 'docs') -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $repo 'scripts/audit-desktop.ps1') -Destination (Join-Path $fixture 'scripts/audit-desktop.ps1')
Copy-Item -LiteralPath (Join-Path $repo 'docs/desktop-audit-policy.json') -Destination (Join-Path $fixture 'docs/desktop-audit-policy.json')
Copy-Item -LiteralPath (Join-Path $repo 'Cargo.lock') -Destination (Join-Path $fixture 'Cargo.lock')
$fake = Join-Path $fixture 'auditor.ps1'
$fakeCargo = Join-Path $fixture 'metadata.ps1'
@'
Get-Content -LiteralPath (Join-Path $PSScriptRoot 'input.json') -Raw
$global:LASTEXITCODE = 0
'@ | Set-Content -LiteralPath $fake
@'
Get-Content -LiteralPath (Join-Path $PSScriptRoot 'metadata.json') -Raw
$global:LASTEXITCODE = 0
'@ | Set-Content -LiteralPath $fakeCargo
$policy = Get-Content -LiteralPath (Join-Path $fixture 'docs/desktop-audit-policy.json') -Raw | ConvertFrom-Json
$clean = @{database = @{'advisory-count'=1}; vulnerabilities = @{found=$false; list=@()}; warnings=@{}}
function Invoke-Case([string]$Name, $Data, [string]$ExpectedError) {
    $Data | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $fixture 'input.json')
    $caught = $null
    try { & (Join-Path $fixture 'scripts/audit-desktop.ps1') -AuditTool $fake -CargoTool $fakeCargo -Report (Join-Path $fixture 'result.json') | Out-Null }
    catch { $caught = $_.Exception.Message }
    if ($ExpectedError) {
        if (!$caught -or !$caught.Contains($ExpectedError)) { throw "$Name failed: expected '$ExpectedError', got '$caught'" }
    } elseif ($caught) { throw "$Name failed: $caught" }
    Write-Output "$Name passed"
}
Invoke-Case 'Clean report' $clean
$approved = $policy.approvedMaintenanceWarnings[0]
$clean.warnings = @{unmaintained=@(@{advisory=@{id=$approved.id};package=@{name=$approved.name;version=$approved.version}})}
Invoke-Case 'Exact approved warning' $clean
$clean.warnings.unmaintained[0].advisory.id = 'RUSTSEC-UNAPPROVED'
Invoke-Case 'New advisory rejected' $clean 'New dependency warning requires review'
Invoke-Case 'Incomplete report rejected' @{} 'Invalid or incomplete'
$clean.vulnerabilities.found = $true
Invoke-Case 'Vulnerability rejected' $clean 'reported a vulnerability'
$entry = $policy.reviewedNonShippingAdvisories[0]
$reviewed = @{database=@{'advisory-count'=1}; vulnerabilities=@{found=$true;list=@(@{advisory=@{id=$entry.id};package=@{name=$entry.name;version=$entry.version}})};warnings=@{}}
$metadata = @{version=1;packages=@(@{id='app';name='muscx_app';version='0.1.0'});workspace_members=@('app');resolve=@{nodes=@(@{id='app'})}}
$metadata | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $fixture 'metadata.json')
Invoke-Case 'Exact non-shipping finding with verified Windows graph' $reviewed
$metadata.packages += @{id='zbus';name=$entry.name;version=$entry.version}
$metadata.resolve.nodes += @{id='zbus'}
$metadata | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $fixture 'metadata.json')
Invoke-Case 'Finding rejected when it enters Windows graph' $reviewed 'present in the Windows graph'
@{} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $fixture 'metadata.json')
Invoke-Case 'Invalid Windows graph rejected' $reviewed 'Windows dependency graph verification failed'
Add-Content -LiteralPath (Join-Path $fixture 'Cargo.lock') -Value '# synthetic lockfile change'
Invoke-Case 'Changed lockfile rejected' $clean 'Lockfile changed'
