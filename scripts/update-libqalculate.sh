#!/data/user/0/com.oc.ide/files/usr/bin/bash
# Update the bundled libqalculate to the latest upstream release from
# https://github.com/Qalculate/libqalculate and rebuild the APK.
# Usage: scripts/update-libqalculate.sh [version]   (e.g. 5.13.2)
set -euo pipefail

export PREFIX="${PREFIX:-/data/user/0/com.oc.ide/files/usr}"
export PATH="$PREFIX/bin:$PATH"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [ "${1:-}" != "" ]; then
  VERSION="${1#v}"
else
  echo ">>> checking latest libqalculate release…"
  TAG=$(curl -fsSL --max-time 30 https://api.github.com/repos/Qalculate/libqalculate/releases/latest \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -1)
  if [ -z "$TAG" ]; then
    echo "error: could not determine latest libqalculate release" >&2
    exit 1
  fi
  VERSION="${TAG#v}"
fi

CURRENT="$(cat "$ROOT/native/libqalculate-version.txt" 2>/dev/null || true)"
echo ">>> current: ${CURRENT:-none}  target: $VERSION"

echo "$VERSION" > "$ROOT/native/libqalculate-version.txt"
FORCE_REBUILD=1 bash "$ROOT/native/build-libqalculate.sh" "$VERSION"
QALC_PREFIX="$HOME/qalculate-native/prefix/arm64-v8a" bash "$ROOT/scripts/build-rust.sh"
bash "$ROOT/scripts/package-apk.sh"

echo ">>> updated libqalculate to $VERSION"
