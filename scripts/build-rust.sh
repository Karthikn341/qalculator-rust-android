#!/data/user/0/com.oc.ide/files/usr/bin/bash
# Compile the Rust cdylib for Android ARM64 (Termux rustc, host == target).
set -euo pipefail

export PREFIX="${PREFIX:-/data/user/0/com.oc.ide/files/usr}"
export PATH="$PREFIX/bin:$PATH"
export CC="${CC:-clang}"
export CXX="${CXX:-clang++}"
export AR="${AR:-llvm-ar}"
export RANLIB="${RANLIB:-llvm-ranlib}"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="${CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER:-clang}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export QALC_PREFIX="${QALC_PREFIX:-$HOME/qalculate-native/prefix/arm64-v8a}"
# Shared storage (/sdcard) is mounted noexec, so build scripts/linkers must
# live in the executable Termux prefix.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PREFIX/tmp/qalculate-rust-target}"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

cargo build --release --target aarch64-linux-android -p qalculate-rust "$@"
ls -la "$CARGO_TARGET_DIR/aarch64-linux-android/release/libmain.so"
