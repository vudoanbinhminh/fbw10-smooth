#!/usr/bin/env bash
# Build trên Linux ra MonikaSmooth.exe. Cần: rustup target add x86_64-pc-windows-gnu; apt install gcc-mingw-w64-x86-64
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/target}"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C target-feature=+crt-static"
cargo build --release --target x86_64-pc-windows-gnu -p smooth -p kiem
ls -l "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release/"*.exe
