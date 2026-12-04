# Run cargo with the Windows MSVC/SDK environment loaded.
# All arguments after the script name are forwarded verbatim.
#
# Usage:
#   scripts\windows\cargo.ps1 test -p space-sweeper-core
#   scripts\windows\cargo.ps1 build -p space-sweeper --release
#   scripts\windows\cargo.ps1 run -p space-sweeper-cli -- scan --json D:\tmp\report.json
. "$PSScriptRoot\env.ps1"

$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Push-Location $repo
try {
  & cargo @args
  exit $LASTEXITCODE
}
finally {
  Pop-Location
}
