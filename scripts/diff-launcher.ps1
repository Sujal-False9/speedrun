#requires -Version 5
<#
.SYNOPSIS
  Scores every launcher render in reference/rune/launcher against its Electron shot and writes
  diff-*.png next to it (blue = a pixel that differs by more than 24, grey = amplified difference).
#>
param([string]$Only = 'launcher-*')
$ErrorActionPreference = 'Continue'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$names = Get-ChildItem reference/electron -Filter "$Only-dark.png" | ForEach-Object { $_.Name -replace '-dark\.png$', '' }
$rows = foreach ($n in $names) {
  foreach ($t in 'dark', 'light') {
    $e = "reference/electron/$n-$t.png"; $r = "reference/rune/launcher/$n-$t.png"
    if ((Test-Path $e) -and (Test-Path $r)) {
      $res = & "$PSScriptRoot/png-tools.ps1" -Diff $e, $r -Out "reference/rune/launcher/diff-$n-$t.png"
      $mean = [double](($res -split 'mean ')[1] -split ' ')[0]
      [pscustomobject]@{ Scene = $n; Theme = $t; Mean = $mean; Result = $res }
    }
  }
}
$rows | Sort-Object Mean -Descending | ForEach-Object { '{0,-30} {1,-5} {2}' -f $_.Scene, $_.Theme, $_.Result }
