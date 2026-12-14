# raycast-rune: rules for every agent

A native Rust + Rune port of the Electron app in `../raycast-clone/` (the spec). Rune source,
read-only, is in `../rune-src/` at rev `17d203e4f5263766a4231e181676bd3ada90186e`.

## Ownership
Each task owns one crate (or the files it names). Do not edit other crates; if you need a change
there, put it in your report. Never edit `../raycast-clone/` or `../rune-src/`.

| Crate | Owns |
|---|---|
| `crates/core` (`app-core`) | design tokens, storage (`%APPDATA%\raycast-rune`), read-only import of Electron data (`%APPDATA%\raycast-clone`), fuzzy, calc, format, usage, favourites |
| `crates/win32` | every Win32 call: foreground window, processes, close app, app indexing, file search, clipboard watch/paste, window snapping, system commands, accent colour, autostart |
| `crates/focus-engine` | Focus session model, rules (app + website verdicts), snooze, categories. Pure logic, no UI, no Win32 |
| `crates/notes-model` | notes store model, markdown helpers (title, snippet, clean), task ticking, block parse for the editor |
| `crates/spike` | phase 0 proof only |
| later: `launcher`, `dock`, `focus-ui`, `notes-ui`, `app` | UI crates, built after the above |

## Building (15 GB RAM machine)
- Use the shared workspace target dir. Cargo locks it, so concurrent builds queue instead of
  running at once. Always pass `-j 4`.
- Check only your crate: `cargo check -p <crate> -j 4`, `cargo test -p <crate> -j 4`.
- Pure crates (`core`, `focus-engine`, `notes-model`) must not depend on `rune`, so they build in seconds.
- Fix every warning you introduce. No `unwrap()` outside tests; no file I/O on the UI thread.

## Behaviour
Match the Electron app exactly: copy, sizes, colours, timings, shortcuts, JSON shapes.
Cite the Electron file:line you ported in a comment where behaviour is subtle.
Dev hotkeys add Shift (Ctrl+Alt+Shift+D, Ctrl+Alt+Shift+Space) so both apps can run side by side.

## Report
Files changed, what works, what is missing versus Electron, tests run, open questions.

## UI crates (wave 2)
`launcher`, `dock`, `focus-ui`, `notes-ui` are libraries. Each exports its state type(s), view fn(s)
and the handlers the `app` crate will wire up, and has `src/bin/<crate>-preview.rs`: a plain
`rune::App` with `AppSpec::scenes` covering every screen state, so `cargo run -p <crate> --bin
<crate>-preview -- --scene <name> --snap out.png` renders it headlessly (overlays don't render
headlessly; host overlay views in a plain window in the preview). The `app` crate (wired later)
owns windows, overlays, hotkeys, tray and threads; UI crates take data through their state and
report actions as plain enums/callbacks, so they stay testable.
- Read the API you need from `../rune-src/crates/rune/README.md`, `../rune-src/examples/` and
  the source. Don't guess method names; grep for them.
- Use `app-core::tokens` for every colour, size and font. Bundle the same fonts as Electron
  (Inter/Geist variable from `../raycast-clone/node_modules/@fontsource-variable/*`) via
  `AppSpec::fonts` in the preview; the fonts list lives in `app-core::tokens::font`.
- Small shared widgets (keycap, list row, toast) may be written locally in your crate; don't
  import another UI crate.

## Matching the Electron UI
Reference screenshots of the Electron app are in `reference/electron/` (see its README for how
each was captured). Render the same screen, same size and scale (2x), same data, in the preview,
and compare side by side until layout, spacing, type, colours, radii, borders and shadows match.
Put your renders in `reference/rune/<crate>/` named like the Electron ones, and list in your
report every remaining visible difference and why.
