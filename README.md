# Speedrun

A native Windows productivity launcher, focus timer, floating notes app, and overlay dock built in Rust with [Rune](https://github.com/anomalyco/rune).

## Features

- **Launcher** — Fuzzy search across installed Windows apps, files, built-in calculator, clipboard history, emoji picker, window snapping, system commands, and favorites.
- **Speedrun Mode** — Checklist-driven sprint runs with start/finish title cards, combo feedback, and run history.
- **Focus Sessions** — Timed focus blocks with app and website blocking rules, custom categories, pause/snooze, and Windows toast notifications.
- **Floating Notes** — Lightweight markdown notes with interactive task checkboxes and persistent window bounds.
- **Productivity Dock** — Game Bar-style overlay dock for quick access to active focus sessions and tools.
- **AI Chat** — Built-in multi-provider chat panel with optional voice dictation support.
- **Spotify Player** — Native WinHTTP Spotify Web API client (OAuth 2.0 PKCE) for playback controls, search, library, queue, and device switching.

## Installation

1. Download the latest `Raycast-Rune-*-windows-x64.msi` installer from [GitHub Releases](https://github.com/Sujal-False9/speedrun/releases).
2. Double-click the `.msi` to install for the current user (no admin rights required).
3. Launch **Raycast Rune** from the Start menu.

The executable installs under `%LOCALAPPDATA%\Programs\Raycast Rune`. Notes, preferences, focus rules, and history are stored in `%APPDATA%\raycast-rune`.

> Before installing an update, quit the running app from its system tray menu.

## Keyboard Shortcuts

| Action | Default Shortcut (Release) | Dev Shortcut |
| --- | --- | --- |
| Toggle Launcher | `Alt+D` *(fallback: `Alt+Space`, `Alt+Shift+Space`, `Ctrl+Alt+Space`)* | `Ctrl+Alt+Shift+Space` |
| Toggle Productivity Dock | `Ctrl+Alt+D` | `Ctrl+Alt+Shift+D` |
| Action Panel | `Ctrl+K` | `Ctrl+K` |
| Navigate / Run | `↑` / `↓`, `Enter`, `Esc` | `↑` / `↓`, `Enter`, `Esc` |

The system tray menu displays whichever launcher shortcut Windows registered.

## Building from Source

### Prerequisites

- Windows 10/11 (x64)
- Rust MSVC toolchain (`x86_64-pc-windows-msvc`, Edition 2024)
- Visual Studio C++ Build Tools (`Microsoft.VisualStudio.Component.VC.Tools.x86.x64`)

### Run locally

```powershell
# Development build (uses Shift-modified dev hotkeys)
cargo run -p app --bin raycast-rune

# Development build with production hotkeys
cargo run -p app --bin raycast-rune -- --prod-hotkeys

# Run workspace tests
cargo test --workspace
```

### Build the Windows MSI installer

```powershell
.\scripts\package-windows.ps1
```

This compiles the release binary, downloads a checksum-verified copy of WiX 3.14.1 on first run, and writes `dist\Raycast-Rune-<version>-windows-x64.msi`.

For fast local updates after installing the MSI once:

```powershell
.\scripts\update-installed.ps1
```

See [packaging/README.md](packaging/README.md) for full packaging details.

## Workspace Layout

| Crate | Responsibility |
| --- | --- |
| `crates/app` | Main binary (`raycast-rune`): window/overlay orchestration, hotkeys, tray, Spotify, AI chat, Speedrun mode |
| `crates/launcher` | Launcher state, fuzzy results, command views, action panel, and UI |
| `crates/dock` | Full-screen Productivity Dock overlay |
| `crates/focus-engine` | Pure focus session state machine, app/website rule verdicts, categories, snooze |
| `crates/focus-ui` | Focus overlay and widget UI |
| `crates/notes-model` | Markdown notes model, parsing, and task toggling |
| `crates/notes-ui` | Floating notes editor UI |
| `crates/win32` | Native Win32 integration (foreground windows, app/file indexing, clipboard, snapping, WinHTTP, autostart) |
| `crates/core` | Design tokens, persistence (`%APPDATA%\raycast-rune`), fuzzy matching, calculator, usage & favorites |

## License

[MIT](Cargo.toml)
