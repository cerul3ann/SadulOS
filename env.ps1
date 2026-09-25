# Locate the portable toolchain next to the repository or inside it.
$tools = Join-Path $PSScriptRoot '.tools'
if (-not (Test-Path -LiteralPath "$tools\cargo\bin\cargo.exe")) {
    $tools = Join-Path (Split-Path -Parent $PSScriptRoot) '.tools'
}
if (Test-Path -LiteralPath "$tools\cargo\bin\cargo.exe") {
    $env:CARGO_HOME = "$tools\cargo"
    $env:RUSTUP_HOME = "$tools\rustup"
    $env:Path = "$env:CARGO_HOME\bin;$env:Path"
}
if (Test-Path -LiteralPath "$tools\qemu\qemu-system-x86_64.exe") {
    $env:Path = "$tools\qemu;$env:Path"
}
