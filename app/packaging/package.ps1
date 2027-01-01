# Builds the release zip of the app: dist\app\quickRS-<version>-windows-x64.zip, with its SHA-256 beside it.
# (share\package.ps1 makes the older app's.) Needs what a build needs (CONTRIBUTING.md), and Python.
# Run from anywhere: powershell -ExecutionPolicy Bypass -File package.ps1
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$app = Split-Path -Parent $here
$root = Split-Path -Parent $app
$target = Join-Path $root 'target\package'
$version = (Get-Content -Raw (Join-Path $app 'tauri.conf.json') | ConvertFrom-Json).version
$dist = Join-Path $root 'dist\app'
$out = Join-Path $dist 'quickRS'
$zip = Join-Path $dist "quickRS-$version-windows-x64.zip"

function Build([string]$folder, [string[]]$more) {
    Push-Location $folder
    try {
        cargo build --locked --release --target-dir $target @more
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed in $folder" }
    } finally { Pop-Location }
}

# the C runtime built in, so the PC needs no Visual C++ package; and no folder names of this PC in the programs
$flags = $env:RUSTFLAGS
$env:RUSTFLAGS = '-C target-feature=+crt-static'
foreach ($from in $root, $env:USERPROFILE) { $env:RUSTFLAGS += " --remap-path-prefix=$from=." }
try {
    Build $app @()
    Build $root @('-p', 'qrs-cli', '--no-default-features')
} finally { $env:RUSTFLAGS = $flags }

if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
$lic = Join-Path $out 'licences'
New-Item -ItemType Directory -Force $lic | Out-Null
$exes = 'quickRS.exe', 'quickrs-cli.exe'
foreach ($exe in $exes) { Copy-Item (Join-Path $target "release\$exe") $out }
Copy-Item (Join-Path $here 'Find my keys.cmd') $out
$utf8 = New-Object Text.UTF8Encoding $false
$readme = (Get-Content -Raw -Encoding UTF8 (Join-Path $here 'README.txt')).Replace('{{VERSION}}', $version)
[IO.File]::WriteAllText((Join-Path $out 'README.txt'), ($readme -replace "`r?`n", "`r`n"), $utf8)

# the licences
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $lic 'quickRS-MIT.txt')
Copy-Item (Join-Path $app 'ui\fretfood\LICENSE') (Join-Path $lic 'Fret-Food-AGPL-3.0.txt')
Copy-Item (Join-Path $app 'ui\fretfood\CHANGES.md') (Join-Path $lic 'Fret-Food-changes.txt')
Copy-Item (Join-Path $app 'ui\fonts\LICENSES.txt') (Join-Path $lic 'fonts-OFL.txt')
Copy-Item (Join-Path $root 'assets\wem\LICENSE-ww2ogg.txt') (Join-Path $lic 'ww2ogg-BSD.txt')
Copy-Item (Join-Path $here 'licences\webview2-loader.txt') $lic
python (Join-Path $here 'third_party.py') (Join-Path $lic 'libraries.txt')
if ($LASTEXITCODE -ne 0) { throw 'third_party.py failed' }
Copy-Item (Join-Path (rustc --print sysroot) 'share\doc\rust\COPYRIGHT-library.html') (Join-Path $lic 'Rust-standard-library.html')
# the ASIO SDK must be one that Steinberg offers under the GPL (since October 2025): the older licence doesn't go
# with the AGPL
$sdk = if ($env:CPAL_ASIO_DIR) { $env:CPAL_ASIO_DIR } else { Join-Path ([IO.Path]::GetTempPath()) 'asio_sdk' }
$asio = @(Get-ChildItem $sdk -Recurse -File | Where-Object { $_.Name -match 'licen' -and $_.Extension -in '.txt', '.md', '' } |
    Where-Object { (Get-Content -Raw $_.FullName) -match 'GNU General Public License|GPL' })
if (-not $asio) { throw "no GPL licence in the ASIO SDK in $sdk" }
Copy-Item $asio[0].FullName (Join-Path $lic 'ASIO-SDK.txt')

# nothing private in the programs, and no C runtime to install
foreach ($exe in $exes) {
    $text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes((Join-Path $out $exe)))
    if ($text -match '(?i)[a-z]:[\\/]users[\\/][^\\/\x00]{1,40}[\\/]') { throw "$exe has a user folder in it: $($Matches[0])" }
    if ($text -match '(?i)vcruntime140|msvcp140') { throw "$exe needs the Visual C++ runtime" }
}

Compress-Archive -Path (Join-Path $out '*') -DestinationPath $zip
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$hash  $(Split-Path -Leaf $zip)`n", $utf8)
Write-Host "Made $zip ($([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB)"
