[CmdletBinding()]
param(
    [string] $ToolchainRoot,
    [switch] $ReleaseTests,
    [switch] $SkipLints
)

$ErrorActionPreference = "Stop"
$keys = @("RUSTUP_HOME", "CARGO_HOME", "CARGO_TARGET_DIR", "CARGO_PROFILE_DEV_DEBUG",
          "CARGO_PROFILE_TEST_DEBUG", "CARGO_BUILD_JOBS", "PATH")
$saved = @{}
foreach ($key in $keys) {
    $saved[$key] = [Environment]::GetEnvironmentVariable($key, "Process")
}
$previousEncoding = [Console]::OutputEncoding
function Invoke-VaultCargo {
    param([string[]] $CargoArgs)
    Write-Host ("  cargo " + ($CargoArgs -join " "))
    & cargo @CargoArgs
    if ($LASTEXITCODE -ne 0) {
        throw ("Cargo returned exit code " + $LASTEXITCODE)
    }
}

Push-Location -LiteralPath $PSScriptRoot
try {
    if ([Environment]::OSVersion.Platform -ne "Win32NT" -or
        -not [Environment]::Is64BitOperatingSystem) {
        throw "This script packages the Windows x64 build only."
    }
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    if ($ToolchainRoot) {
        $root = (Resolve-Path -LiteralPath $ToolchainRoot).Path
        $env:RUSTUP_HOME = Join-Path $root "rustup"
        $env:CARGO_HOME = Join-Path $root "cargo"
        $env:CARGO_TARGET_DIR = Join-Path $root "target"
        $env:CARGO_PROFILE_DEV_DEBUG = "0"
        $env:CARGO_PROFILE_TEST_DEBUG = "0"
        $env:CARGO_BUILD_JOBS = "4"
        $env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
    }
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        throw "Install Rust for x86_64-pc-windows-msvc or pass -ToolchainRoot."
    }
    Invoke-VaultCargo @("--version")
    if (-not $SkipLints) {
        Invoke-VaultCargo @("fmt", "--all", "--", "--check")
        Invoke-VaultCargo @("clippy", "--all-targets", "--locked", "--", "-D", "warnings")
    }
    Invoke-VaultCargo @("check", "--all-targets", "--locked")
    Invoke-VaultCargo @("test", "--locked")
    if ($ReleaseTests) {
        Invoke-VaultCargo @("test", "--release", "--locked")
    }
    Invoke-VaultCargo @("build", "--release", "--locked")
    $metadata = & cargo metadata --format-version 1 --no-deps --locked
    if ($LASTEXITCODE -ne 0) { throw "Could not locate the target directory." }
    $target = ($metadata | ConvertFrom-Json).target_directory
    $release = Join-Path $target "release"
    $exe = Join-Path $release "local-paper-vault.exe"
    if (-not (Test-Path -LiteralPath $exe)) {
        throw "Expected a native x64 release build. Check CARGO_BUILD_TARGET."
    }
    $runtime = Join-Path $PSScriptRoot "runtime\windows-x64"
    foreach ($name in @("pdfium.dll","version.json","LICENSES","BUILD_LICENSES")) {
        Copy-Item -LiteralPath (Join-Path $runtime $name) -Destination $release -Recurse -Force
    }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot "runtime\RUST-NOTICES.txt") -Destination $release -Force
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot "runtime\README.md") -Destination (Join-Path $release "PDFIUM.md") -Force
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot "tools\start-demo.cmd") -Destination $release -Force
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot "tests\fixtures\two-pages.pdf") -Destination (Join-Path $release "sample.pdf") -Force
    $dll = Join-Path $release "pdfium.dll"
    if ((Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash -ne
        (Get-FileHash -LiteralPath (Join-Path $runtime "pdfium.dll") -Algorithm SHA256).Hash) {
        throw "PDFium copy verification failed."
    }
    Write-Host "Verified build: $exe"
}
finally {
    Pop-Location
    [Console]::OutputEncoding = $previousEncoding
    foreach ($key in $keys) {
        [Environment]::SetEnvironmentVariable($key, $saved[$key], "Process")
    }
}
