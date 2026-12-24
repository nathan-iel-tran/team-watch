Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    [Console]::Error.WriteLine('team-watch install: cargo not found. Install Rust from https://rustup.rs, open a new terminal, then run this installer again.')
    exit 1
}

function Resolve-Real([string]$path) {
    $item = Get-Item -Force -LiteralPath $path
    if (-not ($item | Get-Member -Name ResolveLinkTarget)) { return $item.FullName }
    $resolved = [IO.Path]::GetPathRoot($item.FullName)
    $names = $item.FullName.Substring($resolved.Length).Split([IO.Path]::DirectorySeparatorChar, [StringSplitOptions]::RemoveEmptyEntries)
    foreach ($name in $names) {
        $step = Get-Item -Force -LiteralPath (Join-Path $resolved $name)
        $target = $step.ResolveLinkTarget($true)
        $resolved = if ($target) { Resolve-Real $target.FullName } else { $step.FullName }
    }
    return $resolved
}

$onWindows = [IO.Path]::DirectorySeparatorChar -eq '\'
$self = Resolve-Real $PSCommandPath

Push-Location -LiteralPath (Split-Path -Parent $self)
try {
    $ErrorActionPreference = 'Continue'
    cargo install --locked --path .
    $status = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($status -ne 0) { exit $status }
} finally {
    Pop-Location
}

if ($env:CARGO_INSTALL_ROOT) {
    $bin = Join-Path $env:CARGO_INSTALL_ROOT 'bin'
} elseif ($env:CARGO_HOME) {
    $bin = Join-Path $env:CARGO_HOME 'bin'
} else {
    $userHome = if ($onWindows -and $env:USERPROFILE) { $env:USERPROFILE } else { $HOME }
    $bin = Join-Path (Join-Path $userHome '.cargo') 'bin'
}
$exe = if ($onWindows) { 'team-watch.exe' } else { 'team-watch' }
$installed = Join-Path $bin $exe
if ($env:CARGO_INSTALL_ROOT) {
    Write-Output "team-watch installed in $bin (from CARGO_INSTALL_ROOT)."
} else {
    Write-Output "team-watch installed in $bin (cargo's default; an install.root in your cargo config moves it)."
}
$command = Get-Command team-watch -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
$found = if ($command) { $command.Source } else { '' }
if (-not $found) {
    Write-Output "team-watch is not on your PATH. Add $bin to it."
} elseif ((Test-Path -LiteralPath $installed) -and ((Resolve-Real $found) -ne (Resolve-Real $installed))) {
    Write-Output "team-watch on your PATH is $found, not the one just installed in $bin. Put $bin before it on your PATH."
}
Write-Output 'Run team-watch to start it, or team-watch --help for the flags.'
