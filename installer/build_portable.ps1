# Packs the release build into dist\VT_Duplicate_Clean_Portable_v<version>.zip.
# Run after: cargo build --release
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
$exe = "$root\target\release\vt_duplicate_clean.exe"
if ((Get-Item $exe).VersionInfo.ProductVersion -ne $version) { throw "The release exe is not version $version. Build it first." }

$name = "VT_Duplicate_Clean_Portable_v$version"
$stage = "$root\target\portable\$name"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force "$stage\docs", "$root\dist" | Out-Null
Copy-Item $exe $stage
Copy-Item "$root\docs\huong-dan.html" "$stage\docs"
Set-Content -Encoding utf8 "$stage\portable.txt" "Portable: settings are kept in the data folder beside the program. Delete this file to use %APPDATA% instead."
Compress-Archive -Path $stage -DestinationPath "$root\dist\$name.zip" -Force
Get-Item "$root\dist\$name.zip" | Select-Object Name, Length
