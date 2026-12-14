[CmdletBinding()]
param(
    [switch]$UseExistingRelease
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$installed = Join-Path $env:LOCALAPPDATA 'Programs\Raycast Rune\raycast-rune.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Raycast Rune.lnk'
$release = Join-Path $root 'target\release\raycast-rune.exe'

if (!(Test-Path -LiteralPath $installed -PathType Leaf) -or !(Test-Path -LiteralPath $shortcut -PathType Leaf)) {
    throw 'Install Raycast Rune once using the MSI before applying workspace updates.'
}

function Get-InstalledRune {
    Get-Process raycast-rune -ErrorAction SilentlyContinue | Where-Object Path -eq $installed
}

function Open-InstalledRune {
    Invoke-Item -LiteralPath $shortcut
    for ($attempt = 0; $attempt -lt 20; $attempt++) {
        Start-Sleep -Milliseconds 500
        $running = Get-InstalledRune
        if ($running -and $running.Responding) { return $running }
    }
    throw 'Raycast Rune did not start from its installed shortcut.'
}

$updateLock = [Threading.Mutex]::new($false, 'Local\RaycastRuneWorkspaceUpdate')
try {
    try { $locked = $updateLock.WaitOne(0) }
    catch [Threading.AbandonedMutexException] { $locked = $true }
    if (!$locked) { throw 'A workspace update is already in progress.' }

    if (!$UseExistingRelease) {
        Push-Location $root
        try {
            cargo build --release --locked -p app --bin raycast-rune -j 4
            if ($LASTEXITCODE) { throw 'Cargo release build failed.' }
        } finally { Pop-Location }
    }

    $releaseHash = (Get-FileHash -LiteralPath $release).Hash
    if ($releaseHash -eq (Get-FileHash -LiteralPath $installed).Hash) {
        $running = Get-InstalledRune
        if (!$running -or !$running.Responding) { $running = Open-InstalledRune }
        "The installed executable already matches the workspace build (PID $($running.Id))."
        return
    }

    $running = Get-InstalledRune
    if ($running) {
        Write-Host 'Quit Raycast Rune from its tray menu to apply the update.'
        $running | Wait-Process -Timeout 120
    }
    if (Get-Process raycast-rune -ErrorAction SilentlyContinue) {
        throw 'Close any other Rune builds before applying the workspace update.'
    }

    $suffix = [guid]::NewGuid().ToString('N')
    $staged = "$installed.$suffix.new"
    $backup = "$installed.$suffix.previous"
    try {
        Copy-Item -LiteralPath $release -Destination $staged
        if ((Get-FileHash -LiteralPath $staged).Hash -ne $releaseHash) {
            throw 'The staged executable does not match the workspace build.'
        }
        [IO.File]::Replace($staged, $installed, $backup)
        try {
            $running = Open-InstalledRune
        } catch {
            if (!(Get-InstalledRune)) {
                [IO.File]::Replace($backup, $installed, [NullString]::Value)
                $null = Open-InstalledRune
                throw 'The updated build failed to start. The previous executable was restored.'
            }
            throw "The updated build did not respond. Its previous executable is at $backup."
        }
        Remove-Item -LiteralPath $backup
        "Updated and reopened the installed Raycast Rune (PID $($running.Id))."
    } finally {
        if (Test-Path -LiteralPath $staged) { Remove-Item -LiteralPath $staged }
    }
} finally {
    if ($locked) { $updateLock.ReleaseMutex() }
    $updateLock.Dispose()
}
