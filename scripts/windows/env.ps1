# Dot-source me from PowerShell before invoking cargo on Windows.
#
# Discovery order:
#   1. An optional ignored local override: scripts/windows/env.local.ps1
#   2. SWEEPER_MSVC_ROOT / SWEEPER_SDK_ROOT environment variables
#   3. vswhere (Visual Studio / Build Tools) and standard install paths
#
# The project may live in WSL; Windows builds read sources over
# \\wsl.localhost and place target/ on a native volume because Cargo locks do
# not work on UNC.
$ErrorActionPreference = 'Stop'

$local = Join-Path $PSScriptRoot 'env.local.ps1'
if (Test-Path $local) { . $local }

$msvcCandidates = @()
if ($env:SWEEPER_MSVC_ROOT) { $msvcCandidates += $env:SWEEPER_MSVC_ROOT }
$vswhere = 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
if (Test-Path $vswhere) {
  $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
  if ($vsPath) { $msvcCandidates += $vsPath }
}
$msvcCandidates += @(
  'C:\Program Files\Microsoft Visual Studio\2022\BuildTools',
  'C:\Program Files\Microsoft Visual Studio\2022\Community',
  'C:\Program Files\Microsoft Visual Studio\2022\Professional',
  'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools'
) | Where-Object { $_ -and (Test-Path $_) }

$cl = $null
foreach ($root in $msvcCandidates) {
  $found = Get-ChildItem -Path (Join-Path $root 'VC\Tools\MSVC') -Filter cl.exe -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -like '*\bin\Hostx64\x64\cl.exe' } |
    Sort-Object FullName -Descending | Select-Object -First 1
  if ($found) { $cl = $found.FullName; break }
}
if (-not $cl) {
  throw 'MSVC cl.exe not found. Install Visual Studio C++ Build Tools, set SWEEPER_MSVC_ROOT, or create scripts/windows/env.local.ps1 (gitignored).'
}

$msvcBin = Split-Path $cl -Parent
$msvcVer = Split-Path (Split-Path (Split-Path (Split-Path $cl -Parent) -Parent) -Parent) -Parent  # ...\VC\Tools\MSVC\<ver>
if (-not (Test-Path (Join-Path $msvcVer 'include'))) { throw "MSVC include folder not found under $msvcVer" }

$sdkRoot = if ($env:SWEEPER_SDK_ROOT) { $env:SWEEPER_SDK_ROOT } else { 'C:\Program Files (x86)\Windows Kits\10' }
if (-not (Test-Path $sdkRoot)) { throw "Windows SDK not found at $sdkRoot (set SWEEPER_SDK_ROOT)" }
$sdkVer = $env:SWEEPER_SDK_VERSION
if (-not $sdkVer) {
  $sdkVer = Get-ChildItem (Join-Path $sdkRoot 'Include') -Directory |
    Where-Object { Test-Path (Join-Path $_.FullName 'um\Windows.h') } |
    Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty Name
}
if (-not $sdkVer) { throw 'Windows SDK version not found.' }

$env:INCLUDE = "$msvcVer\include;$sdkRoot\Include\$sdkVer\ucrt;$sdkRoot\Include\$sdkVer\um;$sdkRoot\Include\$sdkVer\shared;$sdkRoot\Include\$sdkVer\winrt"
$env:LIB = "$msvcVer\lib\x64;$sdkRoot\Lib\$sdkVer\ucrt\x64;$sdkRoot\Lib\$sdkVer\um\x64"
$env:PATH = "$msvcBin;$sdkRoot\bin\$sdkVer\x64;" + $env:PATH
$env:CARGO_INCREMENTAL = '0'
if (-not $env:CARGO_TARGET_DIR) {
  $env:CARGO_TARGET_DIR = if ($env:SWEEPER_TARGET_DIR) {
    $env:SWEEPER_TARGET_DIR
  } else {
    Join-Path $env:TEMP 'space-sweeper-target'
  }
}
# Never override a proxy supplied by the environment. Set SWEEPER_PROXY in
# env.local.ps1 if the Windows build host needs one.
if ($env:SWEEPER_PROXY -and -not $env:HTTPS_PROXY) {
  $env:HTTPS_PROXY = $env:SWEEPER_PROXY
  $env:HTTP_PROXY = $env:SWEEPER_PROXY
}

Write-Host "MSVC   $msvcVer"
Write-Host "SDK    $sdkVer"
Write-Host "TARGET $env:CARGO_TARGET_DIR"
