# Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
# SPDX-License-Identifier: BSD-3-Clause

# Installs the latest binary release of this fork on Windows (x86_64 or ARM64).
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$manifestUrl = $env:HERDR_FORK_MANIFEST_URL
if ([string]::IsNullOrWhiteSpace($manifestUrl)) {
    $manifestUrl = "https://github.com/taketnt/herdr/releases/latest/download/fork-release.json"
}

$work = Join-Path ([System.IO.Path]::GetTempPath()) ("herdr-fork-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    function Get-File {
        param([string]$Url, [string]$Path)
        & curl.exe -fsSL --retry 3 -o $Path $Url
        if ($LASTEXITCODE -ne 0) { throw "failed to download $Url" }
    }

    $manifestPath = Join-Path $work "fork-release.json"
    Get-File $manifestUrl $manifestPath
    $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
    $arm = [System.Runtime.InteropServices.RuntimeInformation,mscorlib]::OSArchitecture.ToString() -eq "Arm64"
    $name = if ($arm) { "windows-aarch64" } else { "windows-x86_64" }
    $asset = $manifest.assets.$name
    $package = Join-Path $work "herdr-windows.zip"
    Get-File $asset.url $package

    # The installer of the same commit verifies the checksum and the package.
    $installer = Join-Path $work "install.ps1"
    Get-File "https://raw.githubusercontent.com/taketnt/herdr/$($manifest.commit)/distribution/install.ps1" $installer
    & $installer -Channel stable -LocalPackagePath $package -LocalPackageFormat zip `
        -LocalPackageIdentity $manifest.version -LocalPackageSha256 $asset.sha256
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
