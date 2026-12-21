# Builds target\release\TurtleBoot.exe without the folder names of this PC in it.
$here = Split-Path $PSScriptRoot
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$rust = (rustc --print sysroot)
$flags = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$rust=rust", "--remap-path-prefix=$here=turtleboot", '-Clink-arg=/PDBALTPATH:TurtleBoot.pdb')
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
Push-Location $here
cargo build --release
Pop-Location
