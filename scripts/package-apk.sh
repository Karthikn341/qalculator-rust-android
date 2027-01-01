#!/usr/bin/env bash
# Package the Rust cdylib + libqalculate + libc++_shared into a signed APK.
# No Gradle/AGP needed: aapt2 + python zip + apksigner.
# Works both on Termux/Android and on Linux CI (Android SDK + JDK).
set -euo pipefail

export PREFIX="${PREFIX:-/data/user/0/com.oc.ide/files/usr}"
if [ -d "$PREFIX/bin" ]; then
  export PATH="$PREFIX/bin:$PATH"
fi
if [ -d "$PREFIX/lib/jvm/java-21-openjdk/bin" ]; then
  export PATH="$PREFIX/lib/jvm/java-21-openjdk/bin:$PATH"
  export JAVA_HOME="$PREFIX/lib/jvm/java-21-openjdk"
fi
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/android-sdk}}"

if [ -d "$PREFIX/tmp" ]; then
  TMP_BASE="$PREFIX/tmp"
else
  TMP_BASE="${TMPDIR:-/tmp}"
fi
mkdir -p "$TMP_BASE"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
QALC_PREFIX="${QALC_PREFIX:-$HOME/qalculate-native/prefix/arm64-v8a}"
TARGET_TRIPLE="${TARGET_TRIPLE:-aarch64-linux-android}"
ABI="arm64-v8a"
VERSION_NAME="${VERSION_NAME:-0.1.0}"
VERSION_CODE="${VERSION_CODE:-1}"

STAGE="$TMP_BASE/qalculate-rust-apk-stage"
rm -rf "$STAGE"
mkdir -p "$STAGE/lib/$ABI" "$STAGE/out"

if [ -n "${CARGO_TARGET_DIR:-}" ]; then
  :
elif [ -d "$PREFIX/tmp" ]; then
  CARGO_TARGET_DIR="$PREFIX/tmp/qalculate-rust-target"
else
  CARGO_TARGET_DIR="$ROOT/target"
fi
LIBMAIN="$CARGO_TARGET_DIR/$TARGET_TRIPLE/release/libmain.so"
if [ ! -f "$LIBMAIN" ]; then
  echo "error: $LIBMAIN not found; run scripts/build-rust.sh first" >&2
  exit 1
fi

if [ -n "${LIBCXX_SHARED:-}" ]; then
  LIBCXX_SO="$LIBCXX_SHARED"
elif [ -f "$QALC_PREFIX/lib/libc++_shared.so" ]; then
  LIBCXX_SO="$QALC_PREFIX/lib/libc++_shared.so"
else
  LIBCXX_SO="$PREFIX/lib/libc++_shared.so"
fi
if [ ! -f "$LIBCXX_SO" ]; then
  echo "error: libc++_shared.so not found (set LIBCXX_SHARED)" >&2
  exit 1
fi

cp "$LIBMAIN" "$STAGE/lib/$ABI/libmain.so"
cp "$QALC_PREFIX/lib/libqalculate.so" "$STAGE/lib/$ABI/libqalculate.so"
cp "$LIBCXX_SO" "$STAGE/lib/$ABI/libc++_shared.so"

# Locate Android SDK build-tools (aapt2/apksigner on CI, or Termux binaries).
BT_DIR=""
if [ -d "$ANDROID_HOME/build-tools" ]; then
  BT_VER="$(ls "$ANDROID_HOME/build-tools" | sort -V | tail -1)"
  BT_DIR="$ANDROID_HOME/build-tools/$BT_VER"
fi
if [ -x "$PREFIX/bin/aapt2" ]; then
  AAPT2="$PREFIX/bin/aapt2"
elif [ -n "$BT_DIR" ] && [ -x "$BT_DIR/aapt2" ]; then
  AAPT2="$BT_DIR/aapt2"
else
  AAPT2="$(command -v aapt2 || true)"
fi
if [ -z "${AAPT2:-}" ] || [ ! -x "$AAPT2" ]; then
  echo "error: aapt2 not found" >&2
  exit 1
fi

if [ -f "$ANDROID_HOME/platforms/android-35/android.jar" ]; then
  ANDROID_JAR="$ANDROID_HOME/platforms/android-35/android.jar"
else
  PLAT_VER="$(ls "$ANDROID_HOME/platforms" 2>/dev/null | sort -V | tail -1)"
  ANDROID_JAR="$ANDROID_HOME/platforms/$PLAT_VER/android.jar"
fi
if [ ! -f "$ANDROID_JAR" ]; then
  echo "error: android.jar not found under $ANDROID_HOME/platforms" >&2
  exit 1
fi

if [ -f "$PREFIX/share/java/apksigner.jar" ]; then
  APKSIGNER=(java -jar "$PREFIX/share/java/apksigner.jar")
elif [ -n "$BT_DIR" ] && [ -f "$BT_DIR/lib/apksigner.jar" ]; then
  APKSIGNER=(java -jar "$BT_DIR/lib/apksigner.jar")
elif [ -n "$BT_DIR" ] && [ -x "$BT_DIR/apksigner" ]; then
  APKSIGNER=("$BT_DIR/apksigner")
else
  echo "error: apksigner not found" >&2
  exit 1
fi

"$AAPT2" compile --dir "$ROOT/android/res" -o "$STAGE/res.zip"
"$AAPT2" link -o "$STAGE/base.apk" \
  -I "$ANDROID_JAR" \
  --manifest "$ROOT/android/AndroidManifest.xml" \
  -R "$STAGE/res.zip" \
  --auto-add-overlay \
  --min-sdk-version 26 \
  --target-sdk-version 35 \
  --version-code "$VERSION_CODE" \
  --version-name "$VERSION_NAME"

# Unpack base.apk entries in order (preserving resources.arsc alignment of
# the aapt2 output), then append native libraries.
python3 - "$STAGE/base.apk" "$STAGE/lib" "$STAGE/unsigned.apk" <<'PY'
import os, sys, zipfile

base, libdir, out = sys.argv[1:4]
with zipfile.ZipFile(base) as zin, zipfile.ZipFile(out, "w") as zout:
    for item in zin.infolist():
        data = zin.read(item.filename)
        zi = zipfile.ZipInfo(item.filename, date_time=item.date_time)
        zi.compress_type = item.compress_type
        zi.external_attr = item.external_attr
        zout.writestr(zi, data)
    for root, _dirs, files in os.walk(libdir):
        for name in sorted(files):
            path = os.path.join(root, name)
            arc = os.path.relpath(path, os.path.dirname(libdir)).replace(os.sep, "/")
            zi = zipfile.ZipInfo(arc, date_time=(2026, 1, 1, 0, 0, 0))
            zi.compress_type = zipfile.ZIP_DEFLATED
            zi.external_attr = 0o644 << 16
            with open(path, "rb") as fh:
                zout.writestr(zi, fh.read())
PY

OUT_DIR="$ROOT/dist"
mkdir -p "$OUT_DIR"
FINAL="$OUT_DIR/Qalculate-rust-$VERSION_NAME-arm64.apk"

KEYSTORE="${DEBUG_KEYSTORE:-$HOME/.config/.android/debug.keystore}"
if [ ! -f "$KEYSTORE" ]; then
  echo ">>> generating debug keystore at $KEYSTORE"
  mkdir -p "$(dirname "$KEYSTORE")"
  keytool -genkeypair -keystore "$KEYSTORE" -storepass android \
    -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 \
    -validity 10000 -dname "CN=Android Debug,O=Android,C=US" >/dev/null 2>&1
fi

"${APKSIGNER[@]}" sign \
  --ks "$KEYSTORE" \
  --ks-key-alias androiddebugkey \
  --ks-pass pass:android \
  --key-pass pass:android \
  --v1-signing-enabled true \
  --v2-signing-enabled true \
  --out "$FINAL" \
  "$STAGE/unsigned.apk"

"${APKSIGNER[@]}" verify --verbose "$FINAL" | grep -E "Verifies|Verified using"
echo "APK: $FINAL"
ls -la "$FINAL"
