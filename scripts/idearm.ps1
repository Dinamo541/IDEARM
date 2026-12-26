# Start the IDEARM command line from a clone of the source (Windows; scripts/idearm.sh on Linux and macOS).
# cargo builds the idearm-cli crate when needed. The caller's directory stays the current one.
$projectRoot = Split-Path -Parent $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    [Console]::Error.WriteLine('IDEARM needs Rust to run from the source: install it from https://rustup.rs')
    exit 2
}
& cargo run -q -p idearm-cli --manifest-path (Join-Path $projectRoot 'Cargo.toml') -- @args
exit $LASTEXITCODE
