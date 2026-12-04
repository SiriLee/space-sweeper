<#
.SYNOPSIS
  Read-only disk audit for Space Sweeper rule catalogs.

.DESCRIPTION
  Expands every rule path, measures size / file count / age distribution,
  and scans the machine's real top-level directories to reveal large areas
  that no rule claims. Never deletes, moves, or modifies anything.

  Output is a JSON document with three states per rule:
    hit        - path exists and has content
    empty      - path exists but is genuinely empty
    unscanned  - path exists but could not be read (permissions) or is absent

.PARAMETER RulesPath
  Path to a rules JSON: [{"id","tier","paths":["..."]}, ...]
  %VARS% are expanded with the current user environment.

.PARAMETER OutPath
  Destination JSON. Defaults to a file next to this script.

.EXAMPLE
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools\windows-audit.ps1 `
      -RulesPath audit\rules.json -OutPath audit\result.json
#>
#requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$RulesPath,
    [string]$OutPath
)

$ErrorActionPreference = 'SilentlyContinue'
if (-not $OutPath) {
    $OutPath = Join-Path (Split-Path -Parent $PSCommandPath) 'audit-result.json'
}
$Reparse = [System.IO.FileAttributes]::ReparsePoint

function Measure-Tree {
    param([string]$Path)
    $bytes=[long]0; $files=[long]0; $dirs=[long]0; $denied=[long]0
    $b7=[long]0; $b30=[long]0
    $t7  = (Get-Date).AddDays(-7)
    $t30 = (Get-Date).AddDays(-30)
    $maxW = [datetime]::MinValue
    $stack = New-Object 'System.Collections.Generic.Stack[System.IO.DirectoryInfo]'
    try {
        $di = New-Object System.IO.DirectoryInfo $Path
        if (-not $di.Exists) { return $null }
        $stack.Push($di)
    } catch { return $null }
    while ($stack.Count -gt 0) {
        $d = $stack.Pop(); $dirs++
        try {
            foreach ($f in $d.EnumerateFiles()) {
                $len = $f.Length
                $bytes += $len; $files++
                $w = $f.LastWriteTime
                if ($w -gt $maxW) { $maxW = $w }
                if ($w -lt $t7)  { $b7  += $len }
                if ($w -lt $t30) { $b30 += $len }
            }
        } catch { $denied++ }
        try {
            foreach ($s in $d.EnumerateDirectories()) {
                if (($s.Attributes -band $Reparse) -ne 0) { continue }
                $stack.Push($s)
            }
        } catch { $denied++ }
    }
    [PSCustomObject]@{
        bytes=$bytes; files=$files; dirs=$dirs; denied=$denied
        bytes_older_7d=$b7; bytes_older_30d=$b30
        newest_write = $(if ($maxW -eq [datetime]::MinValue) { $null } else { $maxW.ToString('o') })
    }
}

function Expand-RulePath {
    param([string]$p, [int]$Limit = 8)
    $e = [Environment]::ExpandEnvironmentVariables($p)
    if ($e -match '\*') {
        return @(Get-Item -Path $e -Force | Select-Object -First $Limit | ForEach-Object { $_.FullName })
    }
    return @($e)
}

$rules = Get-Content -LiteralPath $RulesPath -Raw -Encoding UTF8 | ConvertFrom-Json

$ruleResults = New-Object System.Collections.ArrayList
$seen = @{}
foreach ($r in $rules) {
    foreach ($p in @($r.paths)) {
        if (-not $p) { continue }
        foreach ($full in (Expand-RulePath $p)) {
            $key = $full.ToLowerInvariant()
            if ($seen.ContainsKey($key)) { continue }   # dedupe wildcard overlaps
            $seen[$key] = $true
            $m = Measure-Tree $full
            $state = if (-not $m) { 'absent' }
                     elseif ($m.denied -gt 0 -and $m.files -eq 0) { 'unscanned' }
                     elseif ($m.files -eq 0 -and $m.dirs -le 1) { 'empty' }
                     else { 'hit' }
            [void]$ruleResults.Add([PSCustomObject]@{
                id=$r.id; tier=$r.tier; group=$r.group; pattern=$p; resolved=$full
                state=$state
                bytes=if($m){$m.bytes}else{0}; files=if($m){$m.files}else{0}
                dirs=if($m){$m.dirs}else{0}; denied=if($m){$m.denied}else{0}
                bytes_older_7d=if($m){$m.bytes_older_7d}else{0}
                bytes_older_30d=if($m){$m.bytes_older_30d}else{0}
                newest_write=if($m){$m.newest_write}else{$null}
            })
        }
    }
}

# --- coverage scan: what exists that no rule claims ---
$coverRoots = @(
    $env:USERPROFILE,
    (Join-Path $env:USERPROFILE 'AppData\Local'),
    (Join-Path $env:USERPROFILE 'AppData\Roaming'),
    (Join-Path $env:USERPROFILE 'AppData\LocalLow'),
    $env:ProgramData,
    $env:ProgramFiles,
    ${env:ProgramFiles(x86)},
    "$env:SystemDrive\"
)
foreach ($d in (Get-PSDrive -PSProvider FileSystem)) {
    if ($d.Name -ne $env:SystemDrive.Substring(0,1)) { $coverRoots += "$($d.Name):\" }
}
$coverage = New-Object System.Collections.ArrayList
foreach ($root in ($coverRoots | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -Unique)) {
    foreach ($it in @(Get-ChildItem -LiteralPath $root -Force -ErrorAction SilentlyContinue)) {
        if (($it.Attributes -band $Reparse) -ne 0) { $b = 0; $n = 0 }
        elseif ($it.PSIsContainer) { $m = Measure-Tree $it.FullName; $b = if($m){$m.bytes}else{0}; $n = if($m){$m.files}else{0} }
        else { $b = $it.Length; $n = 1 }
        [void]$coverage.Add([PSCustomObject]@{
            root=$root; name=$it.Name; path=$it.FullName; is_dir=$it.PSIsContainer
            bytes=$b; files=$n
        })
    }
}

$os = Get-CimInstance Win32_OperatingSystem
$result = [PSCustomObject]@{
    generated = (Get-Date).ToString('o')
    is_admin  = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    facts = [PSCustomObject]@{
        os = $os.Caption; build = $os.BuildNumber
        ram_gb = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory/1GB, 1)
        disks = @(Get-PSDrive -PSProvider FileSystem | Where-Object { $_.Used -ne $null } | ForEach-Object {
            [PSCustomObject]@{ drive=$_.Name; used_gb=[math]::Round($_.Used/1GB,1); free_gb=[math]::Round($_.Free/1GB,1) } })
    }
    rules = $ruleResults
    coverage = $coverage
}

$json = $result | ConvertTo-Json -Depth 6 -Compress
[System.IO.File]::WriteAllText($OutPath, $json, (New-Object System.Text.UTF8Encoding($false)))
Write-Output ("DONE rules={0} coverage={1} admin={2} -> {3}" -f $ruleResults.Count, $coverage.Count, $result.is_admin, $OutPath)
