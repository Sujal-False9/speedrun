#requires -Version 5
<#
.SYNOPSIS
  Repairs source files that were read with Get-Content (Windows-1252) and written back as UTF-8,
  and strips a UTF-8 BOM. Usage: ./scripts/fix-utf8.ps1 crates/launcher
#>
param([Parameter(Mandatory)][string]$Dir)
$cp = [Text.Encoding]::GetEncoding(1252)
$utf8 = New-Object Text.UTF8Encoding $false
Get-ChildItem -Path $Dir -Recurse -File -Include *.rs, *.mjs, *.toml |
  Where-Object { $_.FullName -notmatch '\\target\\' } |
  ForEach-Object {
    $bytes = [IO.File]::ReadAllBytes($_.FullName)
    $bom = $bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF
    $skip = if ($bom) { 3 } else { 0 }
    $text = $utf8.GetString($bytes, $skip, $bytes.Length - $skip)
    $moji = [regex]::IsMatch($text, '[\u00c2\u00c3\u00e2][\u0080-\u00bf\u0152\u0153\u0160\u0161\u0178\u017d\u017e\u0192\u02c6\u02dc\u2013\u2014\u2018-\u201e\u2020-\u2022\u2026\u2030\u2039\u203a\u20ac\u2122]')
    if ($moji) {
      $fixed = $cp.GetBytes($text)
      $text = $utf8.GetString($fixed)
    }
    if ($moji -or $bom) {
      [IO.File]::WriteAllText($_.FullName, $text, $utf8)
      '{0} bom={1} repaired={2}' -f $_.Name, $bom, $moji
    }
  }
