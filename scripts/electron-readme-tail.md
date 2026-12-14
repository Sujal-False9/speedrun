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
