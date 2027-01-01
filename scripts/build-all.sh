#!/data/user/0/com.oc.ide/files/usr/bin/bash
# Full build: native libqalculate + Rust crate + signed APK.
set -euo pipefail

export PREFIX="${PREFIX:-/data/user/0/com.oc.ide/files/usr}"
export PATH="$PREFIX/bin:$PATH"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${LIBQALCULATE_VERSION:-$(cat "$ROOT/native/libqalculate-version.txt" 2>/dev/null || echo 5.13.2)}"

bash "$ROOT/native/build-libqalculate.sh" "$VERSION"
QALC_PREFIX="${QALC_PREFIX:-$HOME/qalculate-native/prefix/arm64-v8a}" bash "$ROOT/scripts/build-rust.sh"
bash "$ROOT/scripts/package-apk.sh"
