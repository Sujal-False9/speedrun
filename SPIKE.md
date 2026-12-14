# Phase 0 spike: result GO

Rune rev `17d203e4f5263766a4231e181676bd3ada90186e`, Windows 11, debug build. Code: `crates/spike/src/main.rs`.

| Check | Result | How |
|---|---|---|
| a. Global hotkey while another app has focus | PASS (tested with SendInput) | `App::global_shortcut("ctrl+alt+shift+d", ..)` |
| b. Full-screen transparent topmost overlay, dimmed backdrop, not in taskbar | PASS (window flags read back: topmost, layered, tool window) | `App::overlay` + `OverlayOptions { placement: FullScreen, level: AboveStatus, .. }` |
| c. Pinned mode: input only over widgets | PASS by API, not yet clicked by hand | `OverlayInput::Regions` + `El::hit()` on widgets; Rune sets `WS_EX_TRANSPARENT` outside regions (overlay starts click-through, verified) |
| d. Above borderless full-screen apps | Expected PASS, not tested | Topmost tool window, `OverlayLevel::AboveStatus`. Exclusive full-screen games (not borderless) will still cover it, same as Electron |
| e. Text input in the widget, IME | PASS for typing; IME provided by `rune-edit` (composition handled by Rune) | `text_input` + `KeyPolicy::OnDemand` so the overlay can take keys |
| f. Second borderless launcher window alongside | PASS | `App` window 750x475 borderless transparent; `windowless()` until hotkey |
| Tray icon with menu | PASS (built in) | `rune::Tray` + `TraySpec` |
| Headless render | PASS | `--snap` → `spike-out/*.png` |

Numbers: first clean build 8 min (Rune + deps), rebuild after an edit 9 s. Debug process RAM 140 MB working set (GPU device + debug build; release figure measured at the end).

Toggle verified: hotkey → overlay visible and taking clicks; hotkey again → hidden.

## Architecture
- One process, one `rune` event loop: launcher `App` (windowless until summoned), dock as an `App::overlay` (prewarmed, full screen, regional input), Focus bar and blocked screen as overlays, Notes as a second `App` window.
- Logic crates have no `rune` dependency: `app-core`, `focus-engine`, `notes-model`. All Win32 lives in `win32`.
- Timers and OS polling run on background threads and reach UI state through `AppHandle::update` / `OverlayHandle::update`. No file I/O on the UI thread.
- Every screen gets a headless snapshot (`--snap`) checked in light and dark.
