# Magic Notch installer for Windows 10/11 (x64). No admin needed (per-user), SHA256 verified, HTTPS only.
#   Install:   irm https://raw.githubusercontent.com/phumagic/magic-notch/main/install.ps1 | iex
#   Uninstall: & ([scriptblock]::Create((irm https://raw.githubusercontent.com/phumagic/magic-notch/main/install.ps1))) -Uninstall
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Repo = 'phumagic/magic-notch'
$AppName = 'Magic Notch'
$BundleId = 'com.phumagic.magicnotch'
$Asset = 'magic-notch_x64-setup.exe'
$Base = "https://github.com/$Repo/releases/latest/download"

function Info($m) { Write-Host "==> $m" -ForegroundColor Cyan }
$InstallDir = Join-Path $env:LOCALAPPDATA $AppName
function Stop-App {
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($InstallDir, 'OrdinalIgnoreCase') } | Stop-Process -Force
}

if (-not [Environment]::Is64BitOperatingSystem) { throw 'Only 64-bit Windows is supported.' }

if ($Uninstall) {
    Info "Uninstalling $AppName"
    Stop-App
    $un = Join-Path $InstallDir 'uninstall.exe'
    if (Test-Path $un) { Start-Process $un -ArgumentList '/S' -Wait }
    Remove-Item -Recurse -Force (Join-Path $env:APPDATA $BundleId), (Join-Path $env:LOCALAPPDATA $BundleId) -ErrorAction SilentlyContinue
    Info 'Removed the app and its data.'
    return
}

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("magic-notch-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    Info "Downloading $Asset"
    $exe = Join-Path $tmp $Asset
    Invoke-WebRequest "$Base/$Asset" -OutFile $exe -UseBasicParsing
    $sums = [Text.Encoding]::UTF8.GetString((Invoke-WebRequest "$Base/SHA256SUMS" -UseBasicParsing).Content)
    $line = ($sums -split "`n") | Where-Object { $_.Trim() -match ([regex]::Escape($Asset) + '$') } | Select-Object -First 1
    if (-not $line) { throw "No checksum found for $Asset" }
    $want = ($line.Trim() -split '\s+')[0].ToLower()
    Info 'Verifying SHA256'
    $got = (Get-FileHash $exe -Algorithm SHA256).Hash.ToLower()
    if ($got -ne $want) { throw "SHA256 mismatch (got $got, want $want)" }

    Stop-App
    Info 'Installing (per-user, no admin)'
    Start-Process $exe -ArgumentList '/S' -Wait
    Info "Installed $AppName. SmartScreen may warn because the installer is not code-signed."
    $app = Get-ChildItem $InstallDir -Filter *.exe -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike 'uninstall*' } | Select-Object -First 1
    if ($app) { Start-Process $app.FullName }
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
