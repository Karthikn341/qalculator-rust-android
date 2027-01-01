#!/data/user/0/com.oc.ide/files/usr/bin/bash
# Package the Rust cdylib + libqalculate + libc++_shared into a signed APK.
# No Gradle/AGP needed: aapt2 + python zip + apksigner.
set -euo pipefail

export PREFIX="${PREFIX:-/data/user/0/com.oc.ide/files/usr}"
export PATH="$PREFIX/bin:$PREFIX/lib/jvm/java-21-openjdk/bin:$PATH"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/android-sdk}"
export JAVA_HOME="$PREFIX/lib/jvm/java-21-openjdk"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
QALC_PREFIX="${QALC_PREFIX:-$HOME/qalculate-native/prefix/arm64-v8a}"
TARGET_TRIPLE="${TARGET_TRIPLE:-aarch64-linux-android}"
ABI="arm64-v8a"
VERSION_NAME="${VERSION_NAME:-0.1.0}"
VERSION_CODE="${VERSION_CODE:-1}"

STAGE="$PREFIX/tmp/qalculate-rust-apk-stage"
rm -rf "$STAGE"
mkdir -p "$STAGE/lib/$ABI" "$STAGE/out"

CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PREFIX/tmp/qalculate-rust-target}"
LIBMAIN="$CARGO_TARGET_DIR/$TARGET_TRIPLE/release/libmain.so"
if [ ! -f "$LIBMAIN" ]; then
  echo "error: $LIBMAIN not found; run scripts/build-rust.sh first" >&2
  exit 1
fi

cp "$LIBMAIN" "$STAGE/lib/$ABI/libmain.so"
cp "$QALC_PREFIX/lib/libqalculate.so" "$STAGE/lib/$ABI/libqalculate.so"
cp "$PREFIX/lib/libc++_shared.so" "$STAGE/lib/$ABI/libc++_shared.so"

AAPT2="$PREFIX/bin/aapt2"
ANDROID_JAR="$ANDROID_HOME/platforms/android-35/android.jar"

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
  echo "error: debug keystore not found at $KEYSTORE" >&2
  exit 1
fi

java -jar "$PREFIX/share/java/apksigner.jar" sign \
  --ks "$KEYSTORE" \
  --ks-key-alias androiddebugkey \
  --ks-pass pass:android \
  --key-pass pass:android \
  --v1-signing-enabled true \
  --v2-signing-enabled true \
  --out "$FINAL" \
  "$STAGE/unsigned.apk"

java -jar "$PREFIX/share/java/apksigner.jar" verify --verbose "$FINAL" | grep -E "Verifies|Verified using"
echo "APK: $FINAL"
ls -la "$FINAL"
