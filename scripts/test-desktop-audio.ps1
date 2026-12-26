param([Parameter(Mandatory=$true)][string]$RuntimePath)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$runtime = (Resolve-Path -LiteralPath $RuntimePath).Path
$fixture = Join-Path $repo ('outputs\tls-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $fixture | Out-Null
Push-Location -LiteralPath $repo
try {
    $env:MUSCX_TEST_LIBMPV = $runtime
    & cargo test --workspace --all-features --locked --offline libmpv_plays_pauses_and_seeks -- --ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw 'Paused load/seek/three-occurrence EOF regression failed.' }
    $rsa = [System.Security.Cryptography.RSA]::Create(2048)
    $request = [System.Security.Cryptography.X509Certificates.CertificateRequest]::new('CN=localhost',$rsa,[System.Security.Cryptography.HashAlgorithmName]::SHA256,[System.Security.Cryptography.RSASignaturePadding]::Pkcs1)
    $san = [System.Security.Cryptography.X509Certificates.SubjectAlternativeNameBuilder]::new()
    $san.AddIpAddress([System.Net.IPAddress]::Parse('127.0.0.1'))
    $request.CertificateExtensions.Add($san.Build())
    $cert = $request.CreateSelfSigned([DateTimeOffset]::UtcNow.AddMinutes(-5),[DateTimeOffset]::UtcNow.AddDays(1))
    [System.IO.File]::WriteAllText((Join-Path $fixture 'cert.pem'),[System.Security.Cryptography.PemEncoding]::WriteString('CERTIFICATE',$cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Cert)))
    [System.IO.File]::WriteAllText((Join-Path $fixture 'key.pem'),[System.Security.Cryptography.PemEncoding]::WriteString('PRIVATE KEY',$rsa.ExportPkcs8PrivateKey()))
    & python scripts/dev/test-desktop-tls.py $runtime $fixture
    if ($LASTEXITCODE -ne 0) { throw 'TLS rejection regression failed.' }
} finally {
    if ($cert) { $cert.Dispose() }; if ($rsa) { $rsa.Dispose() }
    foreach ($name in @('cert.pem','key.pem')) { $path=Join-Path $fixture $name; if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path } }
    Pop-Location
}
