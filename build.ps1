# Run with PowerShell 7 from a checkout on x64 Windows.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (Test-Path .tools/cargo/bin/cargo.exe) {
    $env:CARGO_HOME = "$PWD\.tools\cargo"
    $env:RUSTUP_HOME = "$PWD\.tools\rustup"
    $env:Path = "$env:CARGO_HOME\bin;$env:Path"
}
function Invoke-CheckedCargo {
    & cargo @args
    if ($LASTEXITCODE) { throw "cargo $args failed" }
}
if (!(rustc -vV | Select-String 'host: x86_64-pc-windows-msvc')) {throw 'Use x86_64-pc-windows-msvc Rust'}
Invoke-CheckedCargo fmt --check
Invoke-CheckedCargo check --locked
Invoke-CheckedCargo clippy --locked --all-targets '--' -D warnings
Invoke-CheckedCargo test --locked
$previousFlags = $env:RUSTFLAGS
try {
    $env:RUSTFLAGS = "$previousFlags -C target-feature=+crt-static"
    Invoke-CheckedCargo build --release --locked --target x86_64-pc-windows-msvc
} finally { $env:RUSTFLAGS = $previousFlags }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target/x86_64-pc-windows-msvc/release/filepilot.exe dist/FilePilot.exe -Force
$meta = Invoke-CheckedCargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc --locked | ConvertFrom-Json
$text = [Text.StringBuilder]::new()
$null = $text.AppendLine("FilePilot dependency notices (including build and test dependencies)")
$missing = @()
foreach ($p in ($meta.packages | Sort-Object name,version)) {
    if ($p.name -eq 'filepilot') { continue }
    $null = $text.AppendLine("`n=========================================================")
    $null = $text.AppendLine("$($p.name) $($p.version)    $($p.license)    $($p.repository)")
    $null = $text.AppendLine("https://crates.io/crates/$($p.name)/$($p.version)")
    $dir = Split-Path $p.manifest_path
    $files = Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^(LICEN[SC]E|COPYING|NOTICE|COPYRIGHT|UNLICENSE)'
    if (!$files) { $missing += $p.name }
    foreach ($file in $files) {
        $null = $text.AppendLine([IO.File]::ReadAllText($file.FullName))
    }
}
$text.ToString() | Set-Content dist/THIRD-PARTY.txt -Encoding utf8
if ($missing) { Write-Warning "No top-level license file, see package license declarations for $($missing -join ', ')" }
Compress-Archive -Path dist/FilePilot.exe,dist/THIRD-PARTY.txt,LICENSE,README.md,docs/Handbuch.md,docs/Architecture.md,examples/collection -DestinationPath dist/FilePilot-win-x64.zip -Force
Get-FileHash dist/FilePilot-win-x64.zip
