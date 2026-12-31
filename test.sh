#!/bin/bash
# Builds the unit tests for the TV; copy the printed file there and run it.
set -e; cd "$(dirname "$0")"
export CARGO_ZIGBUILD_ZIG_PATH="$(cygpath -m "$PWD")/.toolchain/Lib/site-packages/ziglang/zig.exe"
export PATH="$PWD/.toolchain/Scripts:$PATH"
cargo-zigbuild test --no-run --release --target armv7-unknown-linux-gnueabi.2.28
