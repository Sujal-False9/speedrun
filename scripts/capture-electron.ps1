<#
.SYNOPSIS
  Captures reference screenshots of the Electron app (../raycast-clone) into reference/electron/.

.DESCRIPTION
  Runs the existing raycast-clone build (dist/ + node_modules/electron) once per screenshot, using the
  review hooks in raycast-clone/electron/main.cjs (LAUNCHER_SCREENSHOT, _QUERY, _VIEW, _JS, _HOLD_MS, _HOVER,
  _CAPTURE, _NOTES_MD, _NOTES_STEPS, _NOTES_JS) plus scripts/electron-review-hook.cjs (theme, scale, fake
  display, profile, stubs). Nothing under raycast-clone is edited, built or installed.

  Isolation: every run gets a fresh profile under %TEMP%\raycast-rune-electron-review\<shot>, so the real app's
  data (%APPDATA%\raycast-clone) is never read or written, and the single-instance lock of a running real app
  is not involved. Hotkeys are not registered and the real clipboard is not read. Only this script's own
  electron.exe process is ever stopped.

  Side effect: demo files are created in %PUBLIC%\Desktop|Documents|Downloads|Pictures (so the file index shows
  "~\Documents\..." paths like the real app) and removed again at the end.

  While a shot runs, its window takes the foreground for roughly 10 seconds; the dock and blocked shots cover
  the whole screen. Don't type during a run.

.PARAMETER Only    Wildcard(s) on the shot name, e.g. 'dock-*' or 'launcher-root-empty'.
.PARAMETER Theme   dark, light or both (default both).
.PARAMETER TimeoutSec  Per-shot limit before the electron process tree is killed (default 70).
.PARAMETER List    Print the shot names and exit.
#>
[CmdletBinding()]
param(
  [string[]]$Only = @('*'),
  [ValidateSet('dark', 'light', 'both')][string]$Theme = 'both',
  [int]$TimeoutSec = 70,
  [switch]$List
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path $PSScriptRoot -Parent
$Clone = (Resolve-Path (Join-Path $Root '..\raycast-clone')).Path
$Electron = Join-Path $Clone 'node_modules\electron\dist\electron.exe'
$Hook = Join-Path $PSScriptRoot 'electron-review-hook.cjs'
$Out = Join-Path $Root 'reference\electron'
$Work = Join-Path $env:TEMP 'raycast-rune-electron-review'
$Public = $env:PUBLIC
$DisplayDip = '1440x900'
$Scale = 2

# ---------------------------------------------------------------- demo data

$ImageName = '3f2a8c1e-7b4d-4e59-9a61-0c5d2b8e4f10.png'

$ShowcaseMd = @'
# Product launch plan

A short overview of the **launch** checklist, with *italic*, ~~strikethrough~~, `inline code` and a [link](https://example.com).

## Goals

- Ship the beta to 50 testers
- Collect feedback in one doc
  - Tag every item by area
- Publish the changelog

### Steps

1. Freeze the feature list
2. Run the full test pass
3. Write the announcement

- [x] Book the demo room
- [ ] Prepare slides
- [ ] Send invites

> Ship small, ship often.

```js
function greet(name) {
  return `Hello, ${name}!`;
}
```

![Launch timeline](rc-image://__IMG__)

Closing paragraph.
'@.Replace('__IMG__', $ImageName)

# id suffix, markdown, age of last edit (minutes), pinned, deleted-age (minutes) or 0
$SeedNotes = @(
  @{ Md = "# Weekly planning`n`n- [ ] Review roadmap`n- [x] Send invoice`n- [ ] Book flights`n"; Updated = 120; Pinned = 4320; Deleted = 0 },
  @{ Md = "# Design sync`n`nNotes from the Tuesday call.`n`n## Decisions`n`n- Keep the compact list rows`n- Move settings to the tray menu`n"; Updated = 1500; Pinned = 0; Deleted = 0 },
  @{ Md = "# Reading list`n`n1. The Pragmatic Programmer`n2. Designing Data-Intensive Applications`n3. Refactoring UI`n"; Updated = 5800; Pinned = 0; Deleted = 0 },
  @{ Md = "# Grocery list`n`n- [ ] Oat milk`n- [ ] Coffee beans`n- [ ] Lemons`n"; Updated = 13000; Pinned = 0; Deleted = 0 },
  @{ Md = "# Old draft`n`nThis note was deleted.`n"; Updated = 4000; Pinned = 0; Deleted = 2900 }
)

# text, source app, minutes ago (newest first)
$SeedClips = @(
  @{ T = 'https://github.com/raycast/extensions'; S = 'Microsoft Edge'; M = 2 },
  @{ T = 'npm run build && npm test'; S = 'Windows Terminal'; M = 8 },
  @{ T = "Thanks for the update! I'll review the draft this afternoon and send comments before 5."; S = 'Slack'; M = 25 },
  @{ T = '{ "name": "demo-app", "version": "1.0.0" }'; S = 'Visual Studio Code'; M = 62 },
  @{ T = 'Meeting moved to Thursday 3pm in Room 4B'; S = 'Outlook'; M = 190 },
  @{ T = 'const total = items.reduce((sum, item) => sum + item.price, 0);'; S = 'Visual Studio Code'; M = 300 },
  @{ T = 'https://example.com/pricing'; S = 'Microsoft Edge'; M = 1500 },
  @{ T = 'Remember to renew the domain before March 3.'; S = 'Notepad'; M = 2900 }
)

# folder, name, bytes, minutes since modified
$DemoFiles = @(
  @{ D = 'Documents'; N = 'Quarterly Report.pdf'; B = 182000; M = 130 },
  @{ D = 'Documents'; N = 'Budget 2025.csv'; B = 64000; M = 4300 },
  @{ D = 'Documents'; N = 'Meeting Notes.txt'; B = 2100; M = 700 },
  @{ D = 'Documents'; N = 'Project Roadmap.pdf'; B = 1450000; M = 20000 },
  @{ D = 'Downloads'; N = 'report-final.pdf'; B = 820000; M = 300 },
  @{ D = 'Downloads'; N = 'Invoice 1042.pdf'; B = 96000; M = 2900 },
  @{ D = 'Documents'; N = 'Report Draft.txt'; B = 48000; M = 60 },
  @{ D = 'Pictures'; N = 'Report Cover.png'; B = 310000; M = 8700 }
)

# ---------------------------------------------------------------- scripts passed to the app

$Scripts = [ordered]@{}

$js_prelude = @'
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const input = () => document.querySelector('.searchbar input');
const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
const type = async (q) => { setValue.call(input(), q); input().dispatchEvent(new Event('input', { bubbles: true })); await sleep(800); };
const key = (k, o) => input().dispatchEvent(new KeyboardEvent('keydown', Object.assign({ key: k, bubbles: true, cancelable: true }, o)));
'@

$Scripts['actions-root.js'] = "(async () => {`n$js_prelude`nawait type('raycast notes');`nkey('k', { ctrlKey: true });`nawait sleep(500);`nreturn document.querySelectorAll('.ap-item').length;`n})()"
$Scripts['actions-clipboard.js'] = "(async () => {`n$js_prelude`nkey('k', { ctrlKey: true });`nawait sleep(500);`nreturn document.querySelectorAll('.ap-item').length;`n})()"
# main.cjs captures 5 s after load, but the app list (icons for ~160 apps) can take longer; wait for it so app rows show.
$Scripts['wait-apps.js'] = "(async () => { const apps = await window.native.listApps(); await new Promise((r) => setTimeout(r, 500)); return apps.length; })()"
$Scripts['favorites.js'] = "(async () => {`n$js_prelude`nawait type('productivity dock');`nkey('f', { ctrlKey: true });`nawait sleep(400);`nawait type('raycast notes');`nkey('f', { ctrlKey: true });`nawait sleep(400);`nawait type('');`nawait sleep(3000);`nreturn document.querySelectorAll('.section-title').length;`n})()"

function New-DockJs([bool]$focus, [bool]$clip) {
  $f = if ($focus) { "[...document.querySelectorAll('.dock-tool')].find((b) => /Focus/.test(b.textContent)).click();" } else { '' }
  $c = if ($clip) { "window.dispatchEvent(new KeyboardEvent('keydown', { key: 'V', code: 'KeyV', ctrlKey: true, shiftKey: true, bubbles: true }));" } else { '' }
  return @"
(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const clock = document.querySelector('.dock-clock');
  if (clock) { clock.querySelector('strong').textContent = '9:41 AM'; clock.querySelector('span').textContent = 'Mon, 12 May'; }
  $f
  $c
  await sleep(600);
  return document.querySelectorAll('.dock-widget').length;
})()
"@
}
$Scripts['dock-empty.js'] = New-DockJs $false $false
$Scripts['dock-focus.js'] = New-DockJs $true $false
$Scripts['dock-clipboard.js'] = New-DockJs $false $true
$Scripts['dock-both.js'] = New-DockJs $true $true

$Scripts['focusbar-menu.js'] = @'
(async () => {
  document.querySelector('button[aria-label="More"]').click();
  await new Promise((r) => setTimeout(r, 400));
  return document.querySelectorAll('.fbar-menu button').length;
})()
'@

$notesScroll = {
  param([string]$selector, [string]$block)
  return "(async () => { const el = document.querySelector('$selector'); if (el) el.scrollIntoView({ block: '$block' }); await new Promise((r) => setTimeout(r, 400)); return !!el; })()"
}
$Scripts['notes-top.js'] = "(async () => { const s = document.querySelector('.note-scroll'); if (s) s.scrollTop = 0; await new Promise((r) => setTimeout(r, 400)); return s ? s.scrollHeight : -1; })()"
$Scripts['notes-blocks.js'] = & $notesScroll '.note-content blockquote' 'start'
$Scripts['notes-image.js'] = & $notesScroll '.note-content img' 'center'

function New-Steps($steps) { return (ConvertTo-Json -InputObject @($steps) -Depth 5 -Compress) }
$Scripts['steps-slash.json'] = New-Steps @(@{ type = "`n/"; wait = 900 })
$Scripts['steps-slash-filter.json'] = New-Steps @(@{ type = "`n/co"; wait = 900 })
$Scripts['steps-emoji.json'] = New-Steps @(@{ type = "`n:smi"; wait = 900 })
$Scripts['steps-browse.json'] = New-Steps @(@{ key = 'P'; mods = @('control'); wait = 900 })
$Scripts['steps-actions.json'] = New-Steps @(@{ key = 'K'; mods = @('control'); wait = 900 })
$Scripts['steps-fb-heading.json'] = New-Steps @(@{ js = "document.querySelector('.fb-btn[aria-label=""Heading""]').click()"; wait = 600 })
$Scripts['steps-fb-text.json'] = New-Steps @(@{ key = 'Home'; mods = @('control'); wait = 200 }, @{ key = 'End'; mods = @('shift'); wait = 300 }, @{ js = "document.querySelector('.fb-btn[aria-label=""Text Style""]').click()"; wait = 600 })
$Scripts['steps-fb-list.json'] = New-Steps @(@{ js = "document.querySelector('.fb-btn[aria-label=""Lists""]').click()"; wait = 600 })
$Scripts['steps-select.json'] = New-Steps @(@{ key = 'Home'; mods = @('control'); wait = 200 }, @{ key = 'End'; mods = @('shift'); wait = 500 })

# ---------------------------------------------------------------- shots
# Env values starting with '@' name a file in $Scripts; the runner writes it and substitutes its path.
# Seed: none | running | paused (focus.json). Showcase: put the long note in notes.json (launcher Search Notes).

$Shots = @(
  # launcher
  @{ Name = 'launcher-root-empty'; Env = @{}; Desc = 'Empty query: Suggestions section with the 5 default commands (no favourites, no usage).' },
  @{ Name = 'launcher-root-favorites'; Env = @{ LAUNCHER_JS = '@favorites.js' }; Desc = 'Two favourites added with Ctrl+F (Productivity Dock, Raycast Notes), then query cleared: Favorites + Suggestions.' },
  @{ Name = 'launcher-search-apps'; Env = @{ LAUNCHER_QUERY = 'microsoft edge'; LAUNCHER_JS = '@wait-apps.js' }; Desc = 'Query "microsoft edge": the installed Microsoft Edge app row (the app list comes from the capture machine, not demo data), Search Google / Files / Emoji fallbacks.' },
  @{ Name = 'launcher-search-windows'; Env = @{ LAUNCHER_QUERY = 'half' }; Desc = 'Query "half": Window Management commands (Left Half, Right Half, Top Half, Bottom Half) with their layout icons.' },
  @{ Name = 'launcher-calculator'; Env = @{ LAUNCHER_QUERY = '128 * (4.5 + 3)' }; Desc = 'Query "128 * (4.5 + 3)": Calculator card (expression -> 960).' },
  @{ Name = 'launcher-search-files'; Env = @{ LAUNCHER_QUERY = 'report' }; Desc = 'Query "report": Files section from the demo files (see Demo data) under the root results.' },
  @{ Name = 'launcher-clipboard'; Env = @{ LAUNCHER_VIEW = 'clipboard' }; Desc = 'Clipboard History view, 8 seeded clips, first selected, detail pane with Information.' },
  @{ Name = 'launcher-clipboard-actions'; Env = @{ LAUNCHER_VIEW = 'clipboard'; LAUNCHER_JS = '@actions-clipboard.js' }; Desc = 'Clipboard History with the Action Panel open (Ctrl+K dispatched on the search field).' },
  @{ Name = 'launcher-actions-root'; Env = @{ LAUNCHER_JS = '@actions-root.js' }; Desc = 'Query "raycast notes" typed, Action Panel open on the Raycast Notes command.' },
  @{ Name = 'launcher-emoji'; Env = @{ LAUNCHER_VIEW = 'emoji' }; Desc = 'Search Emoji & Symbols, empty query, first cell selected.' },
  @{ Name = 'launcher-emoji-search'; Env = @{ LAUNCHER_VIEW = 'emoji'; LAUNCHER_QUERY = 'party' }; Desc = 'Search Emoji & Symbols, query "party".' },
  @{ Name = 'launcher-files'; Env = @{ LAUNCHER_VIEW = 'files'; LAUNCHER_QUERY = 'report' }; Desc = 'Search Files view, query "report": list plus detail pane (Name, Where, Kind, Size, Modified).' },
  @{ Name = 'launcher-files-empty'; Env = @{ LAUNCHER_VIEW = 'files' }; Desc = 'Search Files view, empty state ("Search your files").' },
  @{ Name = 'launcher-notes'; Env = @{ LAUNCHER_VIEW = 'notes' }; Showcase = $true; Desc = 'Search Notes view: Pinned (Weekly planning) + Notes (Product launch plan, Design sync, Reading list, Grocery list; the deleted note is hidden), preview of the selected note in the detail pane.' },
  @{ Name = 'launcher-focus-start'; Env = @{ LAUNCHER_VIEW = 'focus-start' }; Seed = 'none'; Desc = 'Start Focus Session form from lastSetup: goal, 25 minutes, Block mode, items Social Media + Distractions + news.ycombinator.com.' },
  @{ Name = 'launcher-focus-edit'; Env = @{ LAUNCHER_VIEW = 'focus-edit' }; Seed = 'running'; Desc = 'Edit Focus Session with a running session (6m30s focused, goal "Write the quarterly report").' },
  @{ Name = 'launcher-focus-pause'; Env = @{ LAUNCHER_VIEW = 'focus-pause' }; Seed = 'running'; Desc = 'Pause Focus Session: Take a Break list (5/10/15/30 minutes, 1 hour, Until I Resume).' },
  @{ Name = 'launcher-focus-categories'; Env = @{ LAUNCHER_VIEW = 'focus-categories' }; Seed = 'none'; Desc = 'Search Focus Categories: 1 custom (Distractions) + 6 built-in, detail pane.' },
  @{ Name = 'launcher-focus-category-new'; Env = @{ LAUNCHER_VIEW = 'focus-category' }; Seed = 'none'; Desc = 'Create Focus Category form, empty.' },

  # dock (LAUNCHER_CAPTURE=dock saves the dock window; the clock text is overwritten to 9:41 AM / Mon, 12 May)
  @{ Name = 'dock-empty'; Env = @{ LAUNCHER_CAPTURE = 'dock'; RC_PRECAPTURE_JS_DOCK = '@dock-empty.js' }; Seed = 'none'; Desc = 'Dock overlay, no widget open: dimmed screen + dock bar.' },
  @{ Name = 'dock-focus-idle'; Env = @{ LAUNCHER_CAPTURE = 'dock'; RC_PRECAPTURE_JS_DOCK = '@dock-focus.js' }; Seed = 'none'; Desc = 'Focus widget open, no session (goal field, 25m/50m/90m chips, Start, More options).' },
  @{ Name = 'dock-focus-running'; Env = @{ LAUNCHER_CAPTURE = 'dock'; RC_PRECAPTURE_JS_DOCK = '@dock-focus.js' }; Seed = 'running'; Desc = 'Focus widget open with a running session (timer ~18:xx counting down, progress bar).' },
  @{ Name = 'dock-clipboard'; Env = @{ LAUNCHER_CAPTURE = 'dock'; RC_PRECAPTURE_JS_DOCK = '@dock-clipboard.js' }; Seed = 'none'; Desc = 'Clipboard widget open (Ctrl+Shift+V), 8 seeded clips.' },
  @{ Name = 'dock-both'; Env = @{ LAUNCHER_CAPTURE = 'dock'; RC_PRECAPTURE_JS_DOCK = '@dock-both.js' }; Seed = 'running'; Desc = 'Focus (running) and Clipboard widgets open together.' },
  @{ Name = 'dock-pinned'; Env = @{ LAUNCHER_CAPTURE = 'dock-pin' }; Seed = 'running'; Desc = 'After dock-pin: overlay closed, only the pinned Focus widget (running) remains; transparent background.' },

  # focus bar / blocked
  @{ Name = 'focusbar-running'; Env = @{ LAUNCHER_CAPTURE = 'focusbar' }; Seed = 'running'; Desc = 'Focus Bar at rest, running session (timer ~18:xx, goal, progress fill).' },
  @{ Name = 'focusbar-hover'; Env = @{ LAUNCHER_CAPTURE = 'focusbar'; LAUNCHER_HOVER = '1' }; Seed = 'running'; Desc = 'Focus Bar hovered: Pause / Complete / More buttons and drag grip.' },
  @{ Name = 'focusbar-menu'; Env = @{ LAUNCHER_CAPTURE = 'focusbar'; LAUNCHER_HOVER = '1'; RC_PRECAPTURE_JS_FOCUSBAR = '@focusbar-menu.js' }; Seed = 'running'; Desc = 'Focus Bar with the More menu open (Edit Session, Take a Break, Restart, Move to Taskbar, Cancel).' },
  @{ Name = 'focusbar-paused'; Env = @{ LAUNCHER_CAPTURE = 'focusbar' }; Seed = 'paused'; Desc = 'Focus Bar, paused session (static 18:30, "Write the quarterly report - Paused").' },
  @{ Name = 'blocked-website'; Env = @{ RC_REDIRECT = 'blocked' }; Seed = 'none'; Desc = 'Blocked screen: "youtube.com has been blocked by Raycast Focus.", goal line, Close Tab / Snooze for 3 minutes / Pause Session.' },

  # notes window (LAUNCHER_NOTES_MD = the showcase note, opened in the Notes window)
  @{ Name = 'notes-editor-top'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_JS = '@notes-top.js' }; Desc = 'Showcase note scrolled to top: H1, paragraph with bold/italic/strike/code/link, H2, bullet list with nested item, H3, ordered list. Format bar at the bottom.' },
  @{ Name = 'notes-editor-blocks'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_JS = '@notes-blocks.js' }; Desc = 'Showcase note scrolled to the blockquote: task list (1 done), blockquote, code block.' },
  @{ Name = 'notes-editor-image'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_JS = '@notes-image.js' }; Desc = 'Showcase note scrolled to the image (720x400 generated PNG) and closing paragraph.' },
  @{ Name = 'notes-browse'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_STEPS = '@steps-browse.json' }; Desc = 'Browse Notes (Ctrl+P): Pinned, Notes (current marked), Recently Deleted.' },
  @{ Name = 'notes-actions'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_STEPS = '@steps-actions.json' }; Desc = 'Notes Action Panel (Ctrl+K).' },
  @{ Name = 'notes-slash-menu'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_STEPS = '@steps-slash.json' }; Desc = 'Slash menu open after typing Enter then "/" at the end of the note (all items).' },
  @{ Name = 'notes-slash-filtered'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_STEPS = '@steps-slash-filter.json' }; Desc = 'Slash menu after typing "/co" (filtered).' },
  @{ Name = 'notes-emoji-suggest'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_STEPS = '@steps-emoji.json' }; Desc = 'Inline emoji picker after typing Enter then ":smi".' },
  @{ Name = 'notes-format-heading-menu'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_STEPS = '@steps-fb-heading.json' }; Desc = 'Format bar, Heading dropdown open (caret in the closing paragraph).' },
  @{ Name = 'notes-format-text-menu'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_STEPS = '@steps-fb-text.json' }; Desc = 'First line (heading) selected with Ctrl+Home, Shift+End; Text Style dropdown open.' },
  @{ Name = 'notes-format-list-menu'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_STEPS = '@steps-fb-list.json' }; Desc = 'Format bar, Lists dropdown open.' },
  @{ Name = 'notes-selection'; Env = @{ LAUNCHER_NOTES_MD = '@showcase.md'; LAUNCHER_NOTES_STEPS = '@steps-select.json' }; Desc = 'First line (H1) selected; format bar shows the Heading button active.' }
)

if ($List) { $Shots | ForEach-Object { $_.Name }; return }

# ---------------------------------------------------------------- helpers

function Write-Utf8([string]$path, [string]$text) {
  $dir = Split-Path $path -Parent
  if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
  [IO.File]::WriteAllText($path, $text, (New-Object Text.UTF8Encoding $false))
}

function New-DemoImage([string]$path) {
  Add-Type -AssemblyName System.Drawing
  $bmp = New-Object Drawing.Bitmap 720, 400
  $g = [Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'
  $g.TextRenderingHint = 'AntiAlias'
  $brush = New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Point 0, 0), (New-Object Drawing.Point 720, 400), ([Drawing.Color]::FromArgb(62, 139, 255)), ([Drawing.Color]::FromArgb(122, 92, 255))
  $g.FillRectangle($brush, 0, 0, 720, 400)
  $white = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(235, 255, 255, 255))
  $font = New-Object Drawing.Font 'Segoe UI', 22, ([Drawing.FontStyle]::Bold)
  $small = New-Object Drawing.Font 'Segoe UI', 14
  $g.DrawString('Launch timeline', $font, $white, 40, 36)
  $labels = 'Beta', 'Feedback', 'Launch'
  for ($i = 0; $i -lt 3; $i++) {
    $x = 40 + $i * 224
    $g.FillRectangle((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(60, 255, 255, 255))), $x, 150, 192, 150)
    $g.DrawString($labels[$i], $small, $white, $x + 16, 164)
  }
  $bmp.Save($path, [Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
}

function Write-Profile([string]$ud, [string]$seed, [bool]$showcase) {
  $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  $ago = { param($min) [long]($now - $min * 60000) }
  New-Item -ItemType Directory -Path $ud -Force | Out-Null
  Copy-Item (Join-Path $Work 'demo-image.png') (Join-Path (New-Item -ItemType Directory -Path (Join-Path $ud 'note-images') -Force).FullName $ImageName)

  $notes = @()
  $n = 0
  foreach ($s in $SeedNotes) {
    $n++
    $notes += [ordered]@{
      id = ('00000000-0000-4000-8000-{0:D12}' -f $n)
      markdown = $s.Md
      createdAt = & $ago ($s.Updated + 60)
      updatedAt = & $ago $s.Updated
      pinnedAt = $(if ($s.Pinned) { & $ago $s.Pinned } else { $null })
      deletedAt = $(if ($s.Deleted) { & $ago $s.Deleted } else { $null })
    }
  }
  if ($showcase) {
    $notes += [ordered]@{ id = '00000000-0000-4000-8000-0000000000a1'; markdown = $ShowcaseMd; createdAt = & $ago 60; updatedAt = & $ago 30; pinnedAt = $null; deletedAt = $null }
  }
  Write-Utf8 (Join-Path $ud 'notes.json') (([ordered]@{ notes = $notes; currentId = $null }) | ConvertTo-Json -Depth 6 -Compress)

  $clips = @()
  $c = 0
  foreach ($s in $SeedClips) {
    $c++
    $clips += [ordered]@{ id = ('10000000-0000-4000-8000-{0:D12}' -f $c); text = $s.T; source = $s.S; at = & $ago $s.M }
  }
  Write-Utf8 (Join-Path $ud 'clipboard-history.json') (ConvertTo-Json -InputObject $clips -Depth 4 -Compress)

  # Only harmless items in a running/paused session: focus.cjs closes matching apps and blocks matching browser tabs.
  $custom = [ordered]@{
    id = 'c-demo'; name = 'Distractions'; icon = 'gamepad'; builtin = $false
    items = @(
      [ordered]@{ type = 'app'; name = 'Demo Chat'; exe = 'rc-demo-chat' },
      [ordered]@{ type = 'website'; domain = 'chat.demo-site.test'; titles = @() },
      [ordered]@{ type = 'website'; domain = 'videos.demo-site.test'; titles = @() }
    )
  }
  $lastSetup = [ordered]@{
    goal = 'Write the quarterly report'; mode = 'block'; durationMs = 1500000; link = $null
    items = @([ordered]@{ type = 'category'; id = 'social' }, [ordered]@{ type = 'category'; id = 'c-demo' }, [ordered]@{ type = 'website'; domain = 'news.ycombinator.com'; titles = @() })
  }
  $session = $null
  if ($seed -ne 'none') {
    $session = [ordered]@{
      id = '20000000-0000-4000-8000-000000000001'
      goal = 'Write the quarterly report'; mode = 'block'; durationMs = 1500000; link = $null
      items = @([ordered]@{ type = 'category'; id = 'c-demo' }, [ordered]@{ type = 'website'; domain = 'forum.demo-site.test'; titles = @() })
      startedAt = & $ago 7
      accumulatedMs = 390000
      runningSince = $(if ($seed -eq 'running') { $now } else { $null })
      status = $seed
      pausedUntil = $null; breakNotified = $false; snoozed = [ordered]@{}; inTaskbar = $false
    }
  }
  $focus = [ordered]@{ session = $session; lastSetup = $lastSetup; categories = @($custom); history = @() }
  Write-Utf8 (Join-Path $ud 'focus.json') ($focus | ConvertTo-Json -Depth 8 -Compress)
}

function Get-PngSize([string]$path) {
  $fs = [IO.File]::OpenRead($path)
  try {
    $b = New-Object byte[] 24
    [void]$fs.Read($b, 0, 24)
  } finally { $fs.Dispose() }
  $w = [int]$b[16] * 16777216 + [int]$b[17] * 65536 + [int]$b[18] * 256 + [int]$b[19]
  $h = [int]$b[20] * 16777216 + [int]$b[21] * 65536 + [int]$b[22] * 256 + [int]$b[23]
  return @($w, $h)
}

$created = New-Object System.Collections.ArrayList
function New-DemoFiles {
  foreach ($f in $DemoFiles) {
    $dir = Join-Path $Public $f.D
    $path = Join-Path $dir $f.N
    if (Test-Path $path) { continue } # never touch an existing file, and never delete one we didn't create
    if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    try {
      $bytes = New-Object byte[] $f.B
      (New-Object Random 7).NextBytes($bytes)
      [IO.File]::WriteAllBytes($path, $bytes)
      [void]$created.Add($path)
      (Get-Item $path).LastWriteTime = (Get-Date).AddMinutes(-$f.M)
    } catch {
      Write-Warning "Could not create ${path}: $($_.Exception.Message)"
    }
  }
}
function Remove-DemoFiles {
  foreach ($p in $created) { Remove-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue }
  $created.Clear()
}

function Clear-ReviewEnv {
  Get-ChildItem env: | Where-Object { $_.Name -match '^(RC_|LAUNCHER_)' } | ForEach-Object { Remove-Item "env:$($_.Name)" }
}

# ---------------------------------------------------------------- preflight

foreach ($need in @($Electron, $Hook, (Join-Path $Clone 'dist\index.html'), (Join-Path $Clone 'electron\main.cjs'))) {
  if (-not (Test-Path $need)) { throw "Missing $need" }
}
$Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
$themes = if ($Theme -eq 'both') { @('dark', 'light') } else { @($Theme) }
$selected = @($Shots | Where-Object { $n = $_.Name; ($Only | Where-Object { $n -like $_ }).Count -gt 0 })
if (-not $selected.Count) { throw "No shot matches: $($Only -join ', ')" }

New-Item -ItemType Directory -Path $Out, $Work -Force | Out-Null
New-DemoImage (Join-Path $Work 'demo-image.png')
$filesDir = Join-Path $Work 'files'
New-Item -ItemType Directory -Path $filesDir -Force | Out-Null
foreach ($k in $Scripts.Keys) { Write-Utf8 (Join-Path $filesDir $k) $Scripts[$k] }
Write-Utf8 (Join-Path $filesDir 'showcase.md') $ShowcaseMd

$manifestPath = Join-Path $Out 'manifest.json'
$manifest = [ordered]@{}
if (Test-Path $manifestPath) {
  $old = Get-Content $manifestPath -Raw | ConvertFrom-Json
  foreach ($p in $old.PSObject.Properties) { $manifest[$p.Name] = $p.Value }
}

$failures = @()
$savedEnv = @{}
Get-ChildItem env: | Where-Object { $_.Name -match '^(RC_|LAUNCHER_)' } | ForEach-Object { $savedEnv[$_.Name] = $_.Value }

try {
  New-DemoFiles
  foreach ($th in $themes) {
    foreach ($shot in $selected) {
      $file = "$($shot.Name)-$th.png"
      $png = Join-Path $Out $file
      $ud = Join-Path $Work "profile-$($shot.Name)-$th"
      if (Test-Path $ud) { Remove-Item $ud -Recurse -Force }
      $seed = if ($shot.Seed) { $shot.Seed } else { 'none' }
      Write-Profile $ud $seed ([bool]$shot.Showcase)
      if (Test-Path $png) { Remove-Item $png -Force }

      Clear-ReviewEnv
      $vars = [ordered]@{
        RC_USERDATA = $ud; RC_THEME = $th; RC_DISPLAY = $DisplayDip; RC_SCALE = "$Scale"
        RC_DEMO_HOME = $Public; RC_CLONE_ROOT = $Clone; LAUNCHER_SCREENSHOT = $png
      }
      $recorded = [ordered]@{}
      foreach ($k in $shot.Env.Keys) {
        $v = $shot.Env[$k]
        if ($v -is [string] -and $v.StartsWith('@')) {
          $name = $v.Substring(1)
          $vars[$k] = Join-Path $filesDir $name
          $recorded[$k] = "<work>\files\$name"
        } else {
          $vars[$k] = $v
          $recorded[$k] = $v
        }
      }
      foreach ($k in $vars.Keys) { Set-Item "env:$k" $vars[$k] }

      $log = Join-Path $Work "$($shot.Name)-$th.out.txt"
      $err = Join-Path $Work "$($shot.Name)-$th.err.txt"
      Write-Host ("[{0}] {1} ..." -f $th, $shot.Name) -NoNewline
      $p = Start-Process -FilePath $Electron -WorkingDirectory $Clone -PassThru `
        -ArgumentList @('-r', "`"$Hook`"", "--force-device-scale-factor=$Scale", '--lang=en-US', '.') `
        -RedirectStandardOutput $log -RedirectStandardError $err
      $done = $p.WaitForExit($TimeoutSec * 1000)
      if (-not $done) {
        & taskkill.exe /PID $p.Id /T /F | Out-Null # our own process tree only
      }
      Start-Sleep -Milliseconds 800

      $stdout = if (Test-Path $log) { Get-Content $log -Raw } else { '' }
      if ($stdout -notmatch '\[rc-hook\] loaded') {
        Write-Host ' FAILED (review hook did not load)'
        $failures += "$file : hook not loaded"
        continue
      }
      if (-not (Test-Path $png) -or (Get-Item $png).Length -lt 1000) {
        Write-Host (' FAILED ({0})' -f $(if ($done) { 'no image written' } else { 'timeout' }))
        $failures += "$file : no image ($(if ($done) { 'exited' } else { 'timeout' }))"
        continue
      }
      $size = Get-PngSize $png
      Write-Host (' ok {0}x{1}' -f $size[0], $size[1])
      $manifest[$file] = [ordered]@{
        shot = $shot.Name; theme = $th; width = $size[0]; height = $size[1]; seed = $seed
        showcaseSeeded = [bool]$shot.Showcase; env = $recorded; desc = $shot.Desc
        log = (($stdout -split "`r?`n") | Where-Object { $_ -match '^\[review\]|precapture' }) -join ' | '
      }
    }
  }
} finally {
  Clear-ReviewEnv
  foreach ($k in $savedEnv.Keys) { Set-Item "env:$k" $savedEnv[$k] }
  Remove-DemoFiles
}

Write-Utf8 $manifestPath ($manifest | ConvertTo-Json -Depth 6)
& (Join-Path $PSScriptRoot 'write-electron-readme.ps1') -Out $Out -Scale $Scale -Display $DisplayDip

if ($failures.Count) {
  Write-Host "`nFailed:" -ForegroundColor Red
  $failures | ForEach-Object { Write-Host "  $_" }
  exit 1
}
Write-Host "`nDone: $($selected.Count * $themes.Count) screenshots in $Out"
