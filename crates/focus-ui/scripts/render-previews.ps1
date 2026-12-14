# Renders every focus-ui preview scene at 2x into reference/rune/focus-ui/ and, where an Electron
# reference exists, prints the pixel difference. Run from raycast-rune/ after
# `cargo build -p focus-ui -j 4`.
$ErrorActionPreference = 'Continue'
$exe = 'target\debug\focus-ui-preview.exe'
$out = 'reference\rune\focus-ui'
$tool = 'crates\focus-ui\scripts\png-tool.cjs'
New-Item -ItemType Directory -Force $out | Out-Null
$scenes = & $exe --list-scenes 2>$null | ForEach-Object { $_.Trim() } | Where-Object { $_ }
foreach ($scene in $scenes) {
    $size = if ($scene -like 'focusbar-*') { '380x260' } else { '1440x900' }
    foreach ($theme in 'dark', 'light') {
        $png = "$out\$scene-$theme.png"
        $at = if ($scene -like '*-animated') { @('--at', '0.27') } else { @() }
        & $exe --scene $scene --theme $theme --scale 2 --size $size @at --snap $png 2>&1 | Out-Null
        $ref = "reference\electron\$scene-$theme.png"
        if (Test-Path $ref) { "{0,-34} {1}" -f "$scene-$theme", (node $tool diff $ref $png) }
        else { "{0,-34} (no Electron reference)" -f "$scene-$theme" }
    }
}
