# Renders every notes-ui preview scene, dark and light, at the Electron captures' size and scale
# (460 x 520 CSS px at 2x) into reference/rune/notes-ui/. Run from raycast-rune/ after
# `cargo build -p notes-ui -j 4`. Optional: -Only notes-editor-top
param([string]$Only = '')
$ErrorActionPreference = 'Continue'
$exe = Join-Path $PSScriptRoot '..\..\target\debug\notes-ui-preview.exe'
$out = Join-Path $PSScriptRoot '..\..\reference\rune\notes-ui'
New-Item -ItemType Directory -Force $out | Out-Null
$scenes = 'notes-editor-top','notes-editor-blocks','notes-editor-image','notes-browse','notes-actions','notes-slash-menu','notes-slash-filtered','notes-emoji-suggest','notes-format-heading-menu','notes-format-text-menu','notes-format-list-menu','notes-selection'
foreach ($s in $scenes) {
  if ($Only -and $s -ne $Only) { continue }
  foreach ($t in 'dark','light') {
    $png = Join-Path $out "$s-$t.png"
    & $exe --scene $s --theme $t --scale 2 --size 460x520 --at 0.5 --snap $png 2>&1 | Out-Null
    Write-Output "$png $((Test-Path $png))"
  }
}
