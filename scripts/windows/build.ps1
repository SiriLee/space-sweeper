# Build the Space Sweeper Windows executable.
#
# Usage (from PowerShell):
#   scripts\windows\build.ps1                 # debug build, rebuild frontend first
#   scripts\windows\build.ps1 -Release        # release build
#   scripts\windows\build.ps1 -SkipFrontend   # reuse the existing dist/
param(
  [switch]$SkipFrontend,
  [switch]$Release
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\env.ps1"

$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$exitCode = 0

Push-Location $repo
try {
  if (-not $SkipFrontend) {
    $npm = Get-Command 'npm.cmd' -ErrorAction SilentlyContinue
    if (-not $npm) {
      $npm = Get-Command 'npm' -ErrorAction SilentlyContinue
    }
    if (-not $npm) {
      throw 'npm was not found on PATH; install Node.js or pass -SkipFrontend.'
    }

    Write-Host 'Building frontend (npm run build)...'
    & $npm.Source run build
    if ($LASTEXITCODE -ne 0) {
      throw "npm run build failed with exit code $LASTEXITCODE."
    }
  }
  else {
    Write-Host 'Skipping frontend build (-SkipFrontend); using the existing dist/.'
  }

  $distIndex = Join-Path $repo 'dist\index.html'
  if (-not (Test-Path $distIndex)) {
    throw "Frontend build output not found: $distIndex. Run npm run build or omit -SkipFrontend."
  }

  $cargoArgs = @('build', '-p', 'space-sweeper')
  if ($Release) {
    $cargoArgs += '--release'
  }

  Write-Host ("Running: cargo " + ($cargoArgs -join ' '))
  & cargo @cargoArgs
  if ($LASTEXITCODE -ne 0) {
    throw "cargo build failed with exit code $LASTEXITCODE."
  }

  $profileDir = if ($Release) { 'release' } else { 'debug' }
  $exe = Join-Path $env:CARGO_TARGET_DIR (Join-Path $profileDir 'space-sweeper.exe')
  if (-not (Test-Path $exe)) {
    throw "Build succeeded but the executable was not found at $exe."
  }

  Write-Host ''
  Write-Host "Built: $exe"
}
catch {
  Write-Host "ERROR: $($_.Exception.Message)" -ForegroundColor Red
  $exitCode = 1
}
finally {
  Pop-Location
}

exit $exitCode
