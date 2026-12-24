Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    [Console]::Error.WriteLine('team-watch install: cargo not found. Install Rust from https://rustup.rs, open a new terminal, then run this installer again.')
    exit 1
}

Push-Location -LiteralPath $PSScriptRoot
try {
    cargo install --locked --path .
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

if ($env:CARGO_INSTALL_ROOT) {
    $bin = Join-Path $env:CARGO_INSTALL_ROOT 'bin'
} elseif ($env:CARGO_HOME) {
    $bin = Join-Path $env:CARGO_HOME 'bin'
} else {
    $bin = Join-Path (Join-Path $HOME '.cargo') 'bin'
}
Write-Output "team-watch installed in $bin (cargo's default; an install.root in your cargo config moves it)."
if (-not (Get-Command team-watch -ErrorAction SilentlyContinue)) {
    Write-Output "team-watch is not on your PATH. Add $bin to it."
}
Write-Output 'Run team-watch to start it, or team-watch --help for the flags.'
