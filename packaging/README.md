# Windows installer

Run `scripts\package-windows.ps1` in PowerShell with the x64 Rust MSVC toolchain and Visual Studio C++ build tools installed. The first build downloads a checksum-pinned copy of WiX. The release MSI is written to `dist\`.

Double-click the MSI, then open **Raycast Rune** from Start. **Alt+D** summons the launcher and **Ctrl+Alt+D** opens the dock. The tray menu shows the registered launcher shortcut if Windows assigns a fallback.

For a distributable update, increase the three-part version in `crates/app/Cargo.toml`, refresh `Cargo.lock`, and rebuild the MSI. Keep the MSI upgrade code and component GUIDs stable. Quit Rune from its tray menu before installing an update. Installation and removal manage the program under the current user's local Programs directory. Notes, preferences, and history stay in `%APPDATA%\raycast-rune`.

For local testing after the first installation, run `scripts\update-installed.ps1`. It builds the workspace release and waits for you to quit Rune from the tray before replacing the installed executable and reopening the Start menu shortcut. Pass `-UseExistingRelease` to apply an already-built release from this workspace. Windows Installed Apps displays the version of the last MSI you installed.
