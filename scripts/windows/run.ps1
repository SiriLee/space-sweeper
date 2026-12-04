# Build and launch a debug Space Sweeper instance.
#
# Usage:
#   scripts\windows\run.ps1             # build, then launch
#   scripts\windows\run.ps1 -SkipBuild  # launch the existing debug binary
param(
  [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\env.ps1"

$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$exitCode = 0

Push-Location $repo
try {
  if (-not $SkipBuild) {
    & cargo build -p space-sweeper
    if ($LASTEXITCODE -ne 0) {
      throw "cargo build failed with exit code $LASTEXITCODE."
    }
  }

  $exe = Join-Path $env:CARGO_TARGET_DIR 'debug\space-sweeper.exe'
  if (-not (Test-Path $exe)) {
    throw "Debug executable not found: $exe. Run scripts\windows\build.ps1 first."
  }

  Write-Host "Launching $exe"
  Start-Process -FilePath $exe -WorkingDirectory $repo
}
catch {
  Write-Host "ERROR: $($_.Exception.Message)" -ForegroundColor Red
  $exitCode = 1
}
finally {
  Pop-Location
}

exit $exitCode
