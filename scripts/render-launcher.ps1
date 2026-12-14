#requires -Version 5
<#
.SYNOPSIS
  Renders every launcher preview scene (dark and light, 2x) into reference/rune/launcher/,
  named like the Electron shots in reference/electron/.
.EXAMPLE
  ./scripts/render-launcher.ps1                    # build, then all scenes
  ./scripts/render-launcher.ps1 -Only launcher-notes -Theme dark
#>
param([string]$Only = 'launcher-*', [ValidateSet('dark', 'light', 'both')][string]$Theme = 'both', [switch]$NoBuild)
$ErrorActionPreference = 'Continue'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
if (-not $NoBuild) {
  cargo build -p launcher --bin launcher-preview -j 4 2>&1 | Out-Host
  if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
}
$exe = Join-Path $root 'target\debug\launcher-preview.exe'
$out = Join-Path $root 'reference\rune\launcher'
New-Item -ItemType Directory -Force $out | Out-Null
$scenes = & $exe --list-scenes 2>$null | Where-Object { $_ -like $Only }
$themes = if ($Theme -eq 'both') { 'dark', 'light' } else { $Theme }
foreach ($scene in $scenes) {
  foreach ($t in $themes) {
    $png = Join-Path $out "$scene-$t.png"
    & $exe --scene $scene --theme $t --snap $png 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { Write-Warning "$scene $t failed" } else { "$scene-$t.png" }
  }
}

