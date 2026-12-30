#!/usr/bin/env bash
# Build trên Linux ra MonikaSmooth.exe và kiem.exe. Cần: rustup, apt install gcc-mingw-w64-x86-64
# Cùng mã nguồn thì ra cùng từng byte (so bằng sha256), dù build ở máy nào.
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/target}"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C target-feature=+crt-static -C link-arg=-Wl,--no-insert-timestamp --remap-path-prefix=$PWD=/smooth --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$CARGO_TARGET_DIR=/target"
cargo build --release --target x86_64-pc-windows-gnu -p smooth -p kiem
cd "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release"
for e in MonikaSmooth kiem; do
  # chặn đúng lỗi ghi ở rust-toolchain.toml
  if x86_64-w64-mingw32-objdump -p $e.exe | grep -q HIGHLOW; then echo "HỎNG: $e.exe dính lỗi trình liên kết, sẽ chết khi mở trên Windows" >&2; exit 1; fi
done
sha256sum MonikaSmooth.exe kiem.exe
