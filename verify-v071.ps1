# Run from PowerShell on Windows x64. The parent process's environment is restored.
[CmdletBinding()]
param([string] $ToolchainRoot)

$ErrorActionPreference = 'Stop'
$names = @('RUSTUP_HOME','CARGO_HOME','CARGO_TARGET_DIR','CARGO_BUILD_JOBS',
           'CARGO_PROFILE_TEST_DEBUG','CARGO_PROFILE_DEV_DEBUG','LPV_DATA_DIR',
           'LPV_TEST_PDFIUM','PATH')
$before = @{}
foreach ($n in $names) { $before[$n] = [Environment]::GetEnvironmentVariable($n,'Process') }

function Invoke-FolioCargo {
    param([string[]] $CargoArguments)
    Write-Host ("cargo " + ($CargoArguments -join ' '))
    & cargo @CargoArguments
    if ($LASTEXITCODE -ne 0) { throw "Cargo exited with $LASTEXITCODE" }
}

Push-Location -LiteralPath $PSScriptRoot
try {
    if ([Environment]::OSVersion.Platform -ne 'Win32NT' -or
        -not [Environment]::Is64BitOperatingSystem) {
        throw 'Use a Windows x64 MSVC toolchain for this package.'
    }
    if ($ToolchainRoot) {
        $homePath = (Resolve-Path -LiteralPath $ToolchainRoot).Path
        $env:RUSTUP_HOME = Join-Path $homePath 'rustup'
        $env:CARGO_HOME = Join-Path $homePath 'cargo'
        $env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
        $env:CARGO_PROFILE_TEST_DEBUG = '0'
        $env:CARGO_PROFILE_DEV_DEBUG = '0'
        $env:CARGO_BUILD_JOBS = '4'
    }
    if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target' }
    $env:LPV_DATA_DIR = Join-Path $env:CARGO_TARGET_DIR 'v071-test-profile'
    $env:LPV_TEST_PDFIUM = Join-Path $PSScriptRoot 'runtime\windows-x64\pdfium.dll'
    $dll = Get-FileHash -Algorithm SHA256 -LiteralPath $env:LPV_TEST_PDFIUM
    if ($dll.Hash -ne '8CE04D95762C702E1CA4AD22DC32CB3FBC196DB80D77DFC9B5682059CB127EAA') {
        throw 'Restore the original runtime/windows-x64/pdfium.dll from the source archive.'
    }
    Invoke-FolioCargo @('check','--all-targets','--locked')
    Invoke-FolioCargo @('test','--locked','--','--test-threads=4')
    Invoke-FolioCargo @('test','--locked','--release','--','--test-threads=4')
    Invoke-FolioCargo @('build','--locked','--release')
    $exe = Join-Path $env:CARGO_TARGET_DIR 'release\local-paper-vault.exe'
    $item = Get-Item -LiteralPath $exe
    if ($item.VersionInfo.ProductVersion -notmatch '^0\.7\.1(\.0)?$' -or
        $item.VersionInfo.ProductName -ne 'FolioLab') {
        throw 'Unexpected executable version. Check the architecture and Cargo target directory.'
    }
    $ico = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot 'assets\app.ico'))
    $bin = [IO.File]::ReadAllBytes($item.FullName)
    $pe = [BitConverter]::ToInt32($bin,60)
    if ([BitConverter]::ToUInt16($bin,$pe+4) -ne 0x8664 -or [BitConverter]::ToUInt16($ico,4) -ne 11) {
        throw 'Check x64 target and icon bundle.'
    }
    Write-Host "Verified executable $exe"
    Get-FileHash -LiteralPath $exe -Algorithm SHA256
}
finally {
    Pop-Location
    foreach ($n in $names) { [Environment]::SetEnvironmentVariable($n,$before[$n],'Process') }
}
