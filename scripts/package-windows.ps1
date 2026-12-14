# Build the current user's x64 Windows installer. Requires Rust MSVC and VS C++ build tools.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    cargo build --release --locked -p app --bin raycast-rune -j 4
    if ($LASTEXITCODE) { throw 'Cargo release build failed.' }
    $metadata = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq app).version
    $stage = (New-Item -ItemType Directory -Force target/package-tools).FullName
    $wix = Join-Path $stage 'wix/tools'
    $archive = Join-Path $stage 'wix.zip'
    if (!(Test-Path $archive)) {
        Invoke-WebRequest -UseBasicParsing 'https://api.nuget.org/v3-flatcontainer/wix/3.14.1/wix.3.14.1.nupkg' -OutFile $archive
    }
    if ((Get-FileHash $archive).Hash -ne '15D50463C73DCE31FBEA5440AC33AF47E92D54D4188166D207E9E39577B8FE0F') {
        throw 'WiX tool archive checksum mismatch.'
    }
    if (!(Test-Path "$wix/light.exe")) { Expand-Archive $archive "$stage/wix" -Force }
    $vs = & "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $runtime = Get-ChildItem "$vs/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT/vcruntime140.dll" |
        Sort-Object { [version]$_.VersionInfo.FileVersionRaw } -Descending | Select-Object -First 1
    if (!$runtime) { throw 'Visual C++ x64 redistributable files were not found.' }

    # A PNG-backed 256px ICO for the Start menu and Installed Apps.
    Add-Type -AssemblyName System.Drawing
    $image = [Drawing.Image]::FromFile("$root/crates/app/assets/raycast-appicon.png")
    $bitmap = [Drawing.Bitmap]::new($image, 256, 256)
    $png = [IO.MemoryStream]::new()
    $icon = Join-Path $stage 'rune.ico'
    $writer = [IO.BinaryWriter]::new([IO.File]::Create($icon))
    try {
        $bitmap.Save($png, [Drawing.Imaging.ImageFormat]::Png)
        $writer.Write([byte[]](0,0,1,0,1,0,0,0,0,0,1,0,32,0))
        $writer.Write([int]$png.Length)
        $writer.Write([int]22)
        $writer.Write($png.ToArray())
    } finally { $writer.Dispose(); $png.Dispose(); $bitmap.Dispose(); $image.Dispose() }

    $out = (New-Item -ItemType Directory -Force dist).FullName
    $msi = "$out/Raycast-Rune-$version-windows-x64.msi"
    & "$wix/candle.exe" -nologo -arch x64 "-dRoot=$root" "-dVersion=$version" "-dIcon=$icon" "-dRuntime=$($runtime.FullName)" -out "$stage/rune.wixobj" packaging/windows.wxs
    if ($LASTEXITCODE) { throw 'Installer compilation failed.' }
    # ICE91 checks mixed user/machine packages. This installer has only per-user scope.
    & "$wix/light.exe" -nologo -sice:ICE91 -spdb -out $msi "$stage/rune.wixobj"
    if ($LASTEXITCODE) { throw 'Installer linking failed.' }
    Get-Item $msi
} finally { Pop-Location }
