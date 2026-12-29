# Run from PowerShell on Windows. No upload, certificate import, or trust store changes.
[CmdletBinding()]
param(
    [ValidateSet('Sign','PrepareUnsigned','Verify','VerifySigned')]
    [string]$Mode = 'VerifySigned',
    [string]$Thumbprint,
    [ValidateSet('CurrentUser','LocalMachine')]
    [string]$Store = 'CurrentUser',
    [string]$TimestampUrl = 'http://timestamp.digicert.com',
    [string]$Directory
)
$ErrorActionPreference = 'Stop'
$manifest = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'Cargo.toml') -Raw
if ($manifest -notmatch '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"') { throw 'Missing package version' }
$version = $Matches[1]
if (!$Directory) { $Directory = Join-Path $PSScriptRoot "target/v$version" }
$Directory = (Resolve-Path -LiteralPath $Directory).Path
$exe = Join-Path $Directory 'FolioLab.exe'
$bundle = Join-Path $Directory "FolioLab-server-$version-source.zip"
$list = Join-Path $Directory 'SHA256SUMS.txt'
if (!(Test-Path -LiteralPath $bundle -PathType Leaf)) { throw "Missing $bundle" }
if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $version) { throw 'EXE version mismatch' }

if ($Mode -in 'Sign','VerifySigned') {
    $sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin\*\x64\signtool.exe'
    $tool = Get-ChildItem -Path $sdk | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
    if (!$tool) { throw 'Install the Windows SDK signing tools.' }
    $tool = $tool.FullName
}

function Test-FolioSignature([string]$Path) {
    & $tool verify /pa /tw $Path
    if ($LASTEXITCODE -ne 0) { throw 'Authenticode verification failed.' }
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate) { throw 'Missing trusted timestamp or valid signature.' }
    if ($Thumbprint -and $signature.SignerCertificate.Thumbprint -ne $Thumbprint) { throw 'Unexpected signer.' }
    Write-Output "Verified publisher $($signature.SignerCertificate.Subject)"
}

if ($Mode -eq 'Sign') {
    $certs = @(Get-ChildItem -Path "Cert:\$Store\My" -CodeSigningCert |
        Where-Object { $_.HasPrivateKey -and $_.NotBefore -le (Get-Date) -and $_.NotAfter -gt (Get-Date) })
    if (!$certs.Count) { throw "No usable code signing certificate in $Store\My. Release unchanged." }
    if ($Thumbprint -notmatch '^[a-fA-F0-9]{40}$' -or $Thumbprint -notin $certs.Thumbprint) {
        throw 'Specify -Thumbprint for an installed code signing certificate with private key.'
    }
    $staging = Join-Path $Directory ("sign-" + [guid]::NewGuid().ToString('N') + '.exe')
    $options = @('sign','/s','My','/sha1',$Thumbprint,'/fd','SHA256','/tr',$TimestampUrl,'/td','SHA256')
    if ($Store -eq 'LocalMachine') { $options += '/sm' }
    try {
        Copy-Item -LiteralPath $exe -Destination $staging
        & $tool @options $staging
        if ($LASTEXITCODE -ne 0) { throw 'Signing failed. Original unchanged.' }
        Test-FolioSignature $staging
        $backup = "$staging.bak"
        [IO.File]::Replace($staging,$exe,$backup)
        Remove-Item -LiteralPath $backup
    } finally {
        if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging }
    }
}

$lines = foreach ($file in $exe,$bundle) {
    $digest = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    "$digest  $([IO.Path]::GetFileName($file))"
}
if ($Mode -in 'Sign','PrepareUnsigned') {
    [IO.File]::WriteAllLines($list,[string[]]$lines,[Text.Encoding]::ASCII)
}
$expected = [IO.File]::ReadAllLines($list)
if (($expected -join "`n") -cne ($lines -join "`n")) { throw 'SHA-256 mismatch. Do not use this package.' }
if ($Mode -eq 'VerifySigned') { Test-FolioSignature $exe }
if ($Mode -in 'PrepareUnsigned','Verify') { Write-Warning 'Checksums only. Publisher identity not verified.' }
Write-Output $lines
