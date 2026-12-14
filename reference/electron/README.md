# Electron reference screenshots

Captured from the existing `../raycast-clone` build (`dist/` + `node_modules/electron`) by `scripts/capture-electron.ps1`. Nothing under `raycast-clone` was edited or built. This file is generated from `manifest.json` by `scripts/write-electron-readme.ps1`; re-run the capture script to refresh both.

## Re-running

```powershell
cd raycast-rune
./scripts/capture-electron.ps1                       # everything, dark + light (about 15 minutes)
./scripts/capture-electron.ps1 -Only dock-* -Theme dark
./scripts/capture-electron.ps1 -List
```

Each shot is a separate electron run that takes the foreground for about 10 seconds (dock and blocked shots cover the screen). Do not type while it runs. The real Raycast clone, if open, is not affected: every run uses its own profile under `%TEMP%\raycast-rune-electron-review\`, registers no global hotkeys and never reads the real clipboard, and only that run's own process tree is stopped.

## Common setup (every file)

- **Command:** `electron.exe -r scripts/electron-review-hook.cjs --force-device-scale-factor=2 --lang=en-US .` with the working directory set to `raycast-clone`.
- **Device scale:** 2. PNG pixels = CSS px x 2. Launcher window is 798 x 522 CSS px (750 x 474 plus 24 px padding for the shadow on every side), so the PNG is 1596 x 1044 and has an alpha channel (the padding and the rounded corners are transparent). Notes window 460 x 520, Focus Bar window 380 x 260, dock and blocked windows = the fake display, 1440x900 CSS px (2880 x 1800 px).
- **Fake display:** `RC_DISPLAY=1440x900` at (0,0), scale 2, so positions don't depend on the capture machine (launcher: x = (1440-798)/2 = 321, y = 0.2 x 900 - 24 = 156; notes window default bounds 460 x 520 at x = 940, y = 80).
- **Theme:** `RC_THEME=dark|light` sets `nativeTheme.themeSource`, which drives `prefers-color-scheme`. The app has no theme setting of its own; it follows the system, so light mode is captured too. Windows settings are not touched.
- **Profile:** `RC_USERDATA=%TEMP%\raycast-rune-electron-review\profile-<shot>-<theme>` (fresh, seeded, see Demo data). `LAUNCHER_SCREENSHOT=<output png>` is always set; it makes main.cjs run its review flow and quit.
- **Other `RC_*` set on every run:** `RC_DEMO_HOME=%PUBLIC%` (file index roots become `%PUBLIC%\Desktop|Documents|Downloads|Pictures|Videos|Music`), `RC_CLONE_ROOT=<raycast-clone>`, `RC_SCALE=2`.
- Review flow in main.cjs: 4 s after load, optional `LAUNCHER_VIEW` (+1.2 s), optional `LAUNCHER_JS` (+`LAUNCHER_HOLD_MS`, default 1.5 s), then `LAUNCHER_QUERY` is typed (+1.2 s) and the window is captured with `capturePage()`.
- Windows accent colour is pinned to `#0078d4` (the app's own fallback) so checkbox and caret tint match on every machine. The text caret may be caught on or off.

## Files

Env column = variables beyond the common ones. `<work>` = `%TEMP%\raycast-rune-electron-review`; the script files are written there from `scripts/capture-electron.ps1` (search for the file name) on every run. Size is the PNG in pixels.

| File | Size | Env vars | Data shown |
|---|---|---|---|
| `blocked-website-dark.png` | 2880 x 1800 | `RC_REDIRECT=blocked` | Blocked screen: "youtube.com has been blocked by Raycast Focus.", goal line, Close Tab / Snooze for 3 minutes / Pause Session. |
| `blocked-website-light.png` | 2880 x 1800 | `RC_REDIRECT=blocked` | Blocked screen: "youtube.com has been blocked by Raycast Focus.", goal line, Close Tab / Snooze for 3 minutes / Pause Session. |
| `dock-both-dark.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-both.js` | Focus (running) and Clipboard widgets open together. Focus profile: **running** session. |
| `dock-both-light.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-both.js` | Focus (running) and Clipboard widgets open together. Focus profile: **running** session. |
| `dock-clipboard-dark.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-clipboard.js` | Clipboard widget open (Ctrl+Shift+V), 8 seeded clips. |
| `dock-clipboard-light.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-clipboard.js` | Clipboard widget open (Ctrl+Shift+V), 8 seeded clips. |
| `dock-empty-dark.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-empty.js` | Dock overlay, no widget open: dimmed screen + dock bar. |
| `dock-empty-light.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-empty.js` | Dock overlay, no widget open: dimmed screen + dock bar. |
| `dock-focus-idle-dark.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-focus.js` | Focus widget open, no session (goal field, 25m/50m/90m chips, Start, More options). |
| `dock-focus-idle-light.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-focus.js` | Focus widget open, no session (goal field, 25m/50m/90m chips, Start, More options). |
| `dock-focus-running-dark.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-focus.js` | Focus widget open with a running session (timer ~18:xx counting down, progress bar). Focus profile: **running** session. |
| `dock-focus-running-light.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock`<br>`RC_PRECAPTURE_JS_DOCK=<work>\files\dock-focus.js` | Focus widget open with a running session (timer ~18:xx counting down, progress bar). Focus profile: **running** session. |
| `dock-pinned-dark.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock-pin` | After dock-pin: overlay closed, only the pinned Focus widget (running) remains; transparent background. Focus profile: **running** session. |
| `dock-pinned-light.png` | 2880 x 1800 | `LAUNCHER_CAPTURE=dock-pin` | After dock-pin: overlay closed, only the pinned Focus widget (running) remains; transparent background. Focus profile: **running** session. |
| `focusbar-hover-dark.png` | 760 x 520 | `LAUNCHER_CAPTURE=focusbar`<br>`LAUNCHER_HOVER=1` | Focus Bar hovered: Pause / Complete / More buttons and drag grip. Focus profile: **running** session. |
| `focusbar-hover-light.png` | 760 x 520 | `LAUNCHER_CAPTURE=focusbar`<br>`LAUNCHER_HOVER=1` | Focus Bar hovered: Pause / Complete / More buttons and drag grip. Focus profile: **running** session. |
| `focusbar-menu-dark.png` | 760 x 520 | `LAUNCHER_HOVER=1`<br>`RC_PRECAPTURE_JS_FOCUSBAR=<work>\files\focusbar-menu.js`<br>`LAUNCHER_CAPTURE=focusbar` | Focus Bar with the More menu open (Edit Session, Take a Break, Restart, Move to Taskbar, Cancel). Focus profile: **running** session. |
| `focusbar-menu-light.png` | 760 x 520 | `LAUNCHER_HOVER=1`<br>`RC_PRECAPTURE_JS_FOCUSBAR=<work>\files\focusbar-menu.js`<br>`LAUNCHER_CAPTURE=focusbar` | Focus Bar with the More menu open (Edit Session, Take a Break, Restart, Move to Taskbar, Cancel). Focus profile: **running** session. |
| `focusbar-paused-dark.png` | 760 x 520 | `LAUNCHER_CAPTURE=focusbar` | Focus Bar, paused session (static 18:30, "Write the quarterly report - Paused"). Focus profile: **paused** session. |
| `focusbar-paused-light.png` | 760 x 520 | `LAUNCHER_CAPTURE=focusbar` | Focus Bar, paused session (static 18:30, "Write the quarterly report - Paused"). Focus profile: **paused** session. |
| `focusbar-running-dark.png` | 760 x 520 | `LAUNCHER_CAPTURE=focusbar` | Focus Bar at rest, running session (timer ~18:xx, goal, progress fill). Focus profile: **running** session. |
| `focusbar-running-light.png` | 760 x 520 | `LAUNCHER_CAPTURE=focusbar` | Focus Bar at rest, running session (timer ~18:xx, goal, progress fill). Focus profile: **running** session. |
| `launcher-actions-root-dark.png` | 1596 x 1044 | `LAUNCHER_JS=<work>\files\actions-root.js` | Query "raycast notes" typed, Action Panel open on the Raycast Notes command. |
| `launcher-actions-root-light.png` | 1596 x 1044 | `LAUNCHER_JS=<work>\files\actions-root.js` | Query "raycast notes" typed, Action Panel open on the Raycast Notes command. |
| `launcher-calculator-dark.png` | 1596 x 1044 | `LAUNCHER_QUERY=128 * (4.5 + 3)` | Query "128 * (4.5 + 3)": Calculator card (expression -> 960). |
| `launcher-calculator-light.png` | 1596 x 1044 | `LAUNCHER_QUERY=128 * (4.5 + 3)` | Query "128 * (4.5 + 3)": Calculator card (expression -> 960). |
| `launcher-clipboard-actions-dark.png` | 1596 x 1044 | `LAUNCHER_JS=<work>\files\actions-clipboard.js`<br>`LAUNCHER_VIEW=clipboard` | Clipboard History with the Action Panel open (Ctrl+K dispatched on the search field). |
| `launcher-clipboard-actions-light.png` | 1596 x 1044 | `LAUNCHER_JS=<work>\files\actions-clipboard.js`<br>`LAUNCHER_VIEW=clipboard` | Clipboard History with the Action Panel open (Ctrl+K dispatched on the search field). |
| `launcher-clipboard-dark.png` | 1596 x 1044 | `LAUNCHER_VIEW=clipboard` | Clipboard History view, 8 seeded clips, first selected, detail pane with Information. |
| `launcher-clipboard-light.png` | 1596 x 1044 | `LAUNCHER_VIEW=clipboard` | Clipboard History view, 8 seeded clips, first selected, detail pane with Information. |
| `launcher-emoji-dark.png` | 1596 x 1044 | `LAUNCHER_VIEW=emoji` | Search Emoji & Symbols, empty query, first cell selected. |
| `launcher-emoji-light.png` | 1596 x 1044 | `LAUNCHER_VIEW=emoji` | Search Emoji & Symbols, empty query, first cell selected. |
| `launcher-emoji-search-dark.png` | 1596 x 1044 | `LAUNCHER_QUERY=party`<br>`LAUNCHER_VIEW=emoji` | Search Emoji & Symbols, query "party". |
| `launcher-emoji-search-light.png` | 1596 x 1044 | `LAUNCHER_QUERY=party`<br>`LAUNCHER_VIEW=emoji` | Search Emoji & Symbols, query "party". |
| `launcher-files-dark.png` | 1596 x 1044 | `LAUNCHER_QUERY=report`<br>`LAUNCHER_VIEW=files` | Search Files view, query "report": list plus detail pane (Name, Where, Kind, Size, Modified). |
| `launcher-files-empty-dark.png` | 1596 x 1044 | `LAUNCHER_VIEW=files` | Search Files view, empty state ("Search your files"). |
| `launcher-files-empty-light.png` | 1596 x 1044 | `LAUNCHER_VIEW=files` | Search Files view, empty state ("Search your files"). |
| `launcher-files-light.png` | 1596 x 1044 | `LAUNCHER_QUERY=report`<br>`LAUNCHER_VIEW=files` | Search Files view, query "report": list plus detail pane (Name, Where, Kind, Size, Modified). |
| `launcher-focus-categories-dark.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-categories` | Search Focus Categories: 1 custom (Distractions) + 6 built-in, detail pane. |
| `launcher-focus-categories-light.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-categories` | Search Focus Categories: 1 custom (Distractions) + 6 built-in, detail pane. |
| `launcher-focus-category-new-dark.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-category` | Create Focus Category form, empty. |
| `launcher-focus-category-new-light.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-category` | Create Focus Category form, empty. |
| `launcher-focus-edit-dark.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-edit` | Edit Focus Session with a running session (6m30s focused, goal "Write the quarterly report"). Focus profile: **running** session. |
| `launcher-focus-edit-light.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-edit` | Edit Focus Session with a running session (6m30s focused, goal "Write the quarterly report"). Focus profile: **running** session. |
| `launcher-focus-pause-dark.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-pause` | Pause Focus Session: Take a Break list (5/10/15/30 minutes, 1 hour, Until I Resume). Focus profile: **running** session. |
| `launcher-focus-pause-light.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-pause` | Pause Focus Session: Take a Break list (5/10/15/30 minutes, 1 hour, Until I Resume). Focus profile: **running** session. |
| `launcher-focus-start-dark.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-start` | Start Focus Session form from lastSetup: goal, 25 minutes, Block mode, items Social Media + Distractions + news.ycombinator.com. |
| `launcher-focus-start-light.png` | 1596 x 1044 | `LAUNCHER_VIEW=focus-start` | Start Focus Session form from lastSetup: goal, 25 minutes, Block mode, items Social Media + Distractions + news.ycombinator.com. |
| `launcher-notes-dark.png` | 1596 x 1044 | `LAUNCHER_VIEW=notes` | Search Notes view: Pinned (Weekly planning) + Notes (Product launch plan, Design sync, Reading list, Grocery list; the deleted note is hidden), preview of the selected note in the detail pane. |
| `launcher-notes-light.png` | 1596 x 1044 | `LAUNCHER_VIEW=notes` | Search Notes view: Pinned (Weekly planning) + Notes (Product launch plan, Design sync, Reading list, Grocery list; the deleted note is hidden), preview of the selected note in the detail pane. |
| `launcher-root-empty-dark.png` | 1596 x 1044 | (none) | Empty query: Suggestions section with the 5 default commands (no favourites, no usage). |
| `launcher-root-empty-light.png` | 1596 x 1044 | (none) | Empty query: Suggestions section with the 5 default commands (no favourites, no usage). |
| `launcher-root-favorites-dark.png` | 1596 x 1044 | `LAUNCHER_JS=<work>\files\favorites.js` | Two favourites added with Ctrl+F (Productivity Dock, Raycast Notes), then query cleared: Favorites + Suggestions. |
| `launcher-root-favorites-light.png` | 1596 x 1044 | `LAUNCHER_JS=<work>\files\favorites.js` | Two favourites added with Ctrl+F (Productivity Dock, Raycast Notes), then query cleared: Favorites + Suggestions. |
| `launcher-search-apps-dark.png` | 1596 x 1044 | `LAUNCHER_QUERY=microsoft edge`<br>`LAUNCHER_JS=<work>\files\wait-apps.js` | Query "microsoft edge": the installed Microsoft Edge app row (the app list comes from the capture machine, not demo data), Search Google / Files / Emoji fallbacks. |
| `launcher-search-apps-light.png` | 1596 x 1044 | `LAUNCHER_QUERY=microsoft edge`<br>`LAUNCHER_JS=<work>\files\wait-apps.js` | Query "microsoft edge": the installed Microsoft Edge app row (the app list comes from the capture machine, not demo data), Search Google / Files / Emoji fallbacks. |
| `launcher-search-files-dark.png` | 1596 x 1044 | `LAUNCHER_QUERY=report` | Query "report": Files section from the demo files (see Demo data) under the root results. |
| `launcher-search-files-light.png` | 1596 x 1044 | `LAUNCHER_QUERY=report` | Query "report": Files section from the demo files (see Demo data) under the root results. |
| `launcher-search-windows-dark.png` | 1596 x 1044 | `LAUNCHER_QUERY=half` | Query "half": Window Management commands (Left Half, Right Half, Top Half, Bottom Half) with their layout icons. |
| `launcher-search-windows-light.png` | 1596 x 1044 | `LAUNCHER_QUERY=half` | Query "half": Window Management commands (Left Half, Right Half, Top Half, Bottom Half) with their layout icons. |
| `notes-actions-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-actions.json` | Notes Action Panel (Ctrl+K). |
| `notes-actions-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-actions.json` | Notes Action Panel (Ctrl+K). |
| `notes-browse-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-browse.json` | Browse Notes (Ctrl+P): Pinned, Notes (current marked), Recently Deleted. |
| `notes-browse-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-browse.json` | Browse Notes (Ctrl+P): Pinned, Notes (current marked), Recently Deleted. |
| `notes-editor-blocks-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_JS=<work>\files\notes-blocks.js` | Showcase note scrolled to the blockquote: task list (1 done), blockquote, code block. |
| `notes-editor-blocks-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_JS=<work>\files\notes-blocks.js` | Showcase note scrolled to the blockquote: task list (1 done), blockquote, code block. |
| `notes-editor-image-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_JS=<work>\files\notes-image.js` | Showcase note scrolled to the image (720x400 generated PNG) and closing paragraph. |
| `notes-editor-image-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_JS=<work>\files\notes-image.js` | Showcase note scrolled to the image (720x400 generated PNG) and closing paragraph. |
| `notes-editor-top-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_JS=<work>\files\notes-top.js` | Showcase note scrolled to top: H1, paragraph with bold/italic/strike/code/link, H2, bullet list with nested item, H3, ordered list. Format bar at the bottom. |
| `notes-editor-top-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_JS=<work>\files\notes-top.js` | Showcase note scrolled to top: H1, paragraph with bold/italic/strike/code/link, H2, bullet list with nested item, H3, ordered list. Format bar at the bottom. |
| `notes-emoji-suggest-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-emoji.json` | Inline emoji picker after typing Enter then ":smi". |
| `notes-emoji-suggest-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-emoji.json` | Inline emoji picker after typing Enter then ":smi". |
| `notes-format-heading-menu-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-fb-heading.json` | Format bar, Heading dropdown open (caret in the closing paragraph). |
| `notes-format-heading-menu-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-fb-heading.json` | Format bar, Heading dropdown open (caret in the closing paragraph). |
| `notes-format-list-menu-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-fb-list.json` | Format bar, Lists dropdown open. |
| `notes-format-list-menu-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-fb-list.json` | Format bar, Lists dropdown open. |
| `notes-format-text-menu-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-fb-text.json` | First line (heading) selected with Ctrl+Home, Shift+End; Text Style dropdown open. |
| `notes-format-text-menu-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-fb-text.json` | First line (heading) selected with Ctrl+Home, Shift+End; Text Style dropdown open. |
| `notes-selection-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-select.json` | First line (H1) selected; format bar shows the Heading button active. |
| `notes-selection-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-select.json` | First line (H1) selected; format bar shows the Heading button active. |
| `notes-slash-filtered-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-slash-filter.json` | Slash menu after typing "/co" (filtered). |
| `notes-slash-filtered-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-slash-filter.json` | Slash menu after typing "/co" (filtered). |
| `notes-slash-menu-dark.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-slash.json` | Slash menu open after typing Enter then "/" at the end of the note (all items). |
| `notes-slash-menu-light.png` | 920 x 1040 | `LAUNCHER_NOTES_MD=<work>\files\showcase.md`<br>`LAUNCHER_NOTES_STEPS=<work>\files\steps-slash.json` | Slash menu open after typing Enter then "/" at the end of the note (all items). |

## Demo data

Written by `Write-Profile` in the capture script into every fresh profile; nothing is personal.

**Clipboard history** (newest first; "ago" is relative to the run):

| Text | Source | Age |
|---|---|---|
| `https://github.com/raycast/extensions` | Microsoft Edge | 2 min |
| `npm run build && npm test` | Windows Terminal | 8 min |
| `Thanks for the update! I'll review the draft this afternoon and send comments before 5.` | Slack | 25 min |
| `{ "name": "demo-app", "version": "1.0.0" }` | Visual Studio Code | 62 min |
| `Meeting moved to Thursday 3pm in Room 4B` | Outlook | 3 h |
| `const total = items.reduce((sum, item) => sum + item.price, 0);` | Visual Studio Code | 5 h |
| `https://example.com/pricing` | Microsoft Edge | 1 d |
| `Remember to renew the domain before March 3.` | Notepad | 2 d |

**Notes** (`notes.json`): "Weekly planning" (pinned, task list, edited 2 h ago), "Design sync" (1 d), "Reading list" (4 d), "Grocery list" (9 d), "Old draft" (in Recently Deleted, deleted 2 d ago). `launcher-notes-*` also has the "Product launch plan" note (30 min ago). The Notes window shots open the showcase note through `LAUNCHER_NOTES_MD` instead, so it is the newest note and the current one. Its Markdown is `$ShowcaseMd` in `scripts/capture-electron.ps1` (heading 1-3, bold/italic/strike/inline code/link, bullet list with a nested item, ordered list, task list with one done, blockquote, JS code block, image, closing paragraph). The image is a generated 720 x 400 gradient PNG stored as `rc-image://3f2a8c1e-7b4d-4e59-9a61-0c5d2b8e4f10.png` in the profile's `note-images/`.

**Focus** (`focus.json`): goal "Write the quarterly report", 25 minutes, Block mode. Custom category "Distractions" (icon gamepad: app Demo Chat, websites chat.demo-site.test, videos.demo-site.test). `none` profile: no session; `lastSetup` items are Social Media + Distractions + news.ycombinator.com. `running` profile: session of 25 min with 6 min 30 s already focused, items Distractions + forum.demo-site.test, started when the app launches, so the timer reads about 18:20 to 18:00 at capture time (it counts down and cannot be pinned exactly). `paused` profile: same session paused at 6 min 30 s, so the timer reads exactly 18:30. Running sessions only reference fake apps and `.test` domains so the real enforcement loop can't close anything on the capture machine.

**Files** (demo files created in `%PUBLIC%`, deleted afterwards; `%PUBLIC%\Desktop` is not writable without admin, so every demo file lives in Documents, Downloads or Pictures; files that already exist in those folders are indexed too but don't match the queries): `Documents\Quarterly Report.pdf` (178 KB, 2 h ago), `Documents\Budget 2025.csv` (62 KB, 3 d), `Documents\Meeting Notes.txt` (2.1 KB, 12 h), `Documents\Project Roadmap.pdf` (1.4 MB, 14 d), `Documents\Report Draft.txt` (47 KB, 1 h), `Downloads\report-final.pdf` (801 KB, 5 h), `Downloads\Invoice 1042.pdf` (94 KB, 2 d), `Pictures\Report Cover.png` (303 KB, 6 d). Paths display as `~\Documents` because `C:\Users\Public` matches the app's `C:\Users\<name>` -> `~` rule. File icons are the real Windows icons of the capture machine (the .pdf and .png icons depend on its file associations).

**Applications and commands:** the app list comes from the capture machine (Start menu apps), so `launcher-search-apps-*` shows whatever is installed there; the commands (Raycast Notes, Create note, Search Notes, Productivity Dock...) are fixed. Rune previews should use a small fixed app list.

**Not demo data / varies per run:** the dock clock is overwritten in the page to `9:41 AM` / `Mon, 12 May`; the running Focus timer (see above); relative times in the clipboard, notes and files lists shift by a few minutes.

**Transparency:** launcher, dock, Focus Bar and Notes PNGs have an alpha channel. The dock's dimmed backdrop is `rgba` black over nothing, so image viewers show it as grey (dark theme) or white (light theme); composite it over any wallpaper. `dock-pinned-*` is fully transparent except the pinned widget, which in the app's resting state has no header (title and pin/close buttons are hidden). `blocked-website-*` is opaque and the `Close Tab` button shows its autofocus ring.

## How the non-obvious ones are driven

- Action panel: `LAUNCHER_JS` dispatches a `keydown` Ctrl+K on the search field (same handler as the keyboard), after typing the query where needed.
- Dock with a widget open: `LAUNCHER_CAPTURE=dock` plus `RC_PRECAPTURE_JS_DOCK`, a script the hook runs in the dock window right before main.cjs captures it (clicks the Focus tool, sends Ctrl+Shift+V for Clipboard). `dock-pinned` uses `LAUNCHER_CAPTURE=dock-pin` unchanged: it opens Focus, pins it, closes the overlay and captures the pinned state.
- Blocked screen: main.cjs has no review mode for it (the window only appears when a blocked site is in front of a running session), so `RC_REDIRECT=blocked` makes the hook open the same `dist/index.html#blocked` page full-screen with the preload and send the same `focus:blocked` payload (`kind website`, label `youtube.com`, goal, `snoozeMinutes 3`) that focus.cjs `showBlocked()` sends. The launcher flow still runs and its capture is replaced.
- Notes window: `LAUNCHER_NOTES_MD` (opens the showcase note), `LAUNCHER_NOTES_STEPS` (real input events: `type`, `key`+`mods`, `js`) and `LAUNCHER_NOTES_JS` (scroll position). The editor autofocuses at the end of the note, so typed steps start after "Closing paragraph.".
- Focus Bar menu: `RC_PRECAPTURE_JS_FOCUSBAR` clicks the More button.

## Not captured

- **Notes opened from the dock** (`LAUNCHER_CAPTURE=dock-notes`) only logs state; it writes no image. The note it opens is the same Notes window captured in `notes-*`, at 464 x 520 and above the dock overlay.
- **Focus glow** (green/orange full-screen edge glow) and the **Focus "completed" bar**: no review hook reaches them and they need a live enforcement or completion event.
- **Pinned note ("glass" board)**, **Recently Deleted read-only note banner**, **link prompt** and **note image context actions**: reachable only by clicks that no review hook sends. They could be added as further `LAUNCHER_NOTES_STEPS` shots if the Rune port needs them.
- **Tray menu**, **toasts** (Copied, Path copied...) and **Windows-level behaviour** (window snapping, hotkeys) are not screenshots of the app windows.

