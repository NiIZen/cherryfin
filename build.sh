#!/bin/bash
# Builds the app for the TV and packs release/<id>_<version>_arm.ipk. Set up once: see docs/ENTWICKLUNG.md. --public leaves app/config.json out.
set -e; cd "$(dirname "$0")"
export CARGO_ZIGBUILD_ZIG_PATH="$(cygpath -m "$PWD")/.toolchain/Lib/site-packages/ziglang/zig.exe"
export PATH="$PWD/.toolchain/Scripts:$PATH"
# Keep this computer's user folder out of the binary.
export RUSTFLAGS="--remap-path-prefix=$(cygpath -w "${CARGO_HOME:-$HOME/.cargo}")=cargo --remap-path-prefix=$(cygpath -w "$PWD")=."
cargo-zigbuild zigbuild --release --target armv7-unknown-linux-gnueabi.2.28
python pack.py target/armv7-unknown-linux-gnueabi/release/cherryfin-native "$@"
