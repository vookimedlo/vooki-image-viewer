# Sestaví program, ZIP a instalátor MSI do složky dist.
# Potřebuje WiX 7 s rozšířením WixToolset.UI.wixext.
param([ValidateSet('x64', 'arm64')][string]$Arch = 'x64')
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$manifest = "$root\solidcraft-ui\Cargo.toml"
$target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]
$version = (cargo metadata --no-deps --format-version 1 --manifest-path $manifest | ConvertFrom-Json).packages[0].version

# Běhové knihovny Visual C++ jsou součástí programu, nic dalšího se neinstaluje.
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --release --locked --manifest-path $manifest --target $target

$dist = "$root\dist"
$name = "VookiImageViewer-$version-windows-$Arch"
$program = "$root\solidcraft-ui\target\$target\release\VookiImageViewer.exe"
New-Item -ItemType Directory -Force $dist | Out-Null
Compress-Archive -Force -Path $program, "$root\LICENSE", "$root\CHANGELOG.md" -DestinationPath "$dist\$name.zip"

# Hlavní číslo verze MSI smí být nejvýš 255, z roku proto zbudou poslední dvě číslice.
$msiVersion = $version -replace '^20(\d\d)\.', '$1.'
wix build "$PSScriptRoot\VookiImageViewer.wxs" -arch $Arch -ext WixToolset.UI.wixext `
    -d "Version=$msiVersion" -d "Program=$program" -d "Root=$root" -pdbtype none -o "$dist\$name.msi"
Get-ChildItem "$dist\$name.*" | Select-Object Name, Length
