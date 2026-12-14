<#
  Regenerates reference/electron/README.md from reference/electron/manifest.json.
  Called by capture-electron.ps1 after every run; can also be run on its own.
#>
param(
  [string]$Out = (Join-Path (Split-Path $PSScriptRoot -Parent) 'reference\electron'),
  [int]$Scale = 2,
  [string]$Display = '1440x900'
)
$ErrorActionPreference = 'Stop'
$manifest = Get-Content (Join-Path $Out 'manifest.json') -Raw | ConvertFrom-Json
$entries = $manifest.PSObject.Properties | Sort-Object Name

$sb = New-Object Text.StringBuilder
function Add([string]$s = '') { [void]$sb.AppendLine($s) }

Add '# Electron reference screenshots'
Add
Add 'Captured from the existing `../raycast-clone` build (`dist/` + `node_modules/electron`) by `scripts/capture-electron.ps1`. Nothing under `raycast-clone` was edited or built. This file is generated from `manifest.json` by `scripts/write-electron-readme.ps1`; re-run the capture script to refresh both.'
Add
Add '## Re-running'
Add
Add '```powershell'
Add 'cd raycast-rune'
Add './scripts/capture-electron.ps1                       # everything, dark + light (about 15 minutes)'
Add './scripts/capture-electron.ps1 -Only dock-* -Theme dark'
Add './scripts/capture-electron.ps1 -List'
Add '```'
Add
Add 'Each shot is a separate electron run that takes the foreground for about 10 seconds (dock and blocked shots cover the screen). Do not type while it runs. The real Raycast clone, if open, is not affected: every run uses its own profile under `%TEMP%\raycast-rune-electron-review\`, registers no global hotkeys and never reads the real clipboard, and only that run''s own process tree is stopped.'
Add
Add '## Common setup (every file)'
Add
Add "- **Command:** ``electron.exe -r scripts/electron-review-hook.cjs --force-device-scale-factor=$Scale --lang=en-US .`` with the working directory set to ``raycast-clone``."
Add "- **Device scale:** $Scale. PNG pixels = CSS px x $Scale. Launcher window is 798 x 522 CSS px (750 x 474 plus 24 px padding for the shadow on every side), so the PNG is 1596 x 1044 and has an alpha channel (the padding and the rounded corners are transparent). Notes window 460 x 520, Focus Bar window 380 x 260, dock and blocked windows = the fake display, $Display CSS px (2880 x 1800 px)."
Add "- **Fake display:** ``RC_DISPLAY=$Display`` at (0,0), scale $Scale, so positions don't depend on the capture machine (launcher: x = (1440-798)/2 = 321, y = 0.2 x 900 - 24 = 156; notes window default bounds 460 x 520 at x = 940, y = 80)."
Add '- **Theme:** `RC_THEME=dark|light` sets `nativeTheme.themeSource`, which drives `prefers-color-scheme`. The app has no theme setting of its own; it follows the system, so light mode is captured too. Windows settings are not touched.'
Add '- **Profile:** `RC_USERDATA=%TEMP%\raycast-rune-electron-review\profile-<shot>-<theme>` (fresh, seeded, see Demo data). `LAUNCHER_SCREENSHOT=<output png>` is always set; it makes main.cjs run its review flow and quit.'
Add '- **Other `RC_*` set on every run:** `RC_DEMO_HOME=%PUBLIC%` (file index roots become `%PUBLIC%\Desktop|Documents|Downloads|Pictures|Videos|Music`), `RC_CLONE_ROOT=<raycast-clone>`, `RC_SCALE=2`.'
Add '- Review flow in main.cjs: 4 s after load, optional `LAUNCHER_VIEW` (+1.2 s), optional `LAUNCHER_JS` (+`LAUNCHER_HOLD_MS`, default 1.5 s), then `LAUNCHER_QUERY` is typed (+1.2 s) and the window is captured with `capturePage()`.'
Add '- Windows accent colour is pinned to `#0078d4` (the app''s own fallback) so checkbox and caret tint match on every machine. The text caret may be caught on or off.'
Add
Add '## Files'
Add
Add 'Env column = variables beyond the common ones. `<work>` = `%TEMP%\raycast-rune-electron-review`; the script files are written there from `scripts/capture-electron.ps1` (search for the file name) on every run. Size is the PNG in pixels.'
Add
Add '| File | Size | Env vars | Data shown |'
Add '|---|---|---|---|'
foreach ($e in $entries) {
  $v = $e.Value
  $envText = if ($v.env.PSObject.Properties.Count) { (($v.env.PSObject.Properties | ForEach-Object { "``$($_.Name)=$($_.Value)``" }) -join '<br>') } else { '(none)' }
  $seedNote = if ($v.seed -ne 'none') { " Focus profile: **$($v.seed)** session." } else { '' }
  Add ("| ``{0}`` | {1} x {2} | {3} | {4}{5} |" -f $e.Name, $v.width, $v.height, $envText, $v.desc, $seedNote)
}
Add
Add (Get-Content (Join-Path $PSScriptRoot 'electron-readme-tail.md') -Raw)

[IO.File]::WriteAllText((Join-Path $Out 'README.md'), $sb.ToString(), (New-Object Text.UTF8Encoding $false))
Write-Host "README.md written ($($entries.Count) files)"
