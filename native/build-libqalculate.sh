#!/usr/bin/env bash
# Build libqalculate + its dependencies for Android ARM64.
# Works natively on Termux/Android (default clang) and cross-compiling on
# Linux CI with the Android NDK (override CC/CXX/AR/RANLIB/STRIP/NM/LD/HOST).
# Usage: native/build-libqalculate.sh [libqalculate-version]
# Output prefix: $QALC_NATIVE_WORK/prefix/arm64-v8a
set -euo pipefail

VERSION="${1:-5.13.2}"

export PREFIX="${PREFIX:-/data/user/0/com.oc.ide/files/usr}"
if [ -d "$PREFIX/bin" ]; then
  export PATH="$PREFIX/bin:$PATH"
fi
WORK="${QALC_NATIVE_WORK:-$HOME/qalculate-native}"
CACHE="$WORK/cache"
BUILD="$WORK/build"
OUT="$WORK/prefix/arm64-v8a"
if [ -n "${SHELL_BIN:-}" ]; then
  :
elif [ -x "$PREFIX/bin/sh" ]; then
  SHELL_BIN="$PREFIX/bin/sh"
else
  SHELL_BIN="/bin/sh"
fi
JOBS="${JOBS:-2}"
HOST="${HOST:-aarch64-unknown-linux-android}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"

mkdir -p "$CACHE" "$BUILD" "$OUT"

export CC="${CC:-clang}"
export CXX="${CXX:-clang++}"
export AR="${AR:-llvm-ar}"
export RANLIB="${RANLIB:-llvm-ranlib}"
export STRIP="${STRIP:-llvm-strip}"
export NM="${NM:-llvm-nm}"
export LD="${LD:-ld.lld}"
export CFLAGS="${CFLAGS:--O2 -fPIC}"
export CXXFLAGS="${CXXFLAGS:--O2 -fPIC}"
export LDFLAGS="${LDFLAGS:-}"

fetch() { # file url [fallback-url...]
  local name="$1"
  shift
  local file="$CACHE/$name"
  if [ -f "$file" ]; then
    return
  fi
  echo ">>> fetching $name"
  for url in "$@"; do
    rm -f "$file.part"
    if curl -fsSL --connect-timeout 20 --max-time 600 --retry 2 --retry-delay 3 "$url" -o "$file.part"; then
      if [ -s "$file.part" ]; then
        mv "$file.part" "$file"
        return
      fi
    fi
    echo ">>> failed: $url" >&2
  done
  echo "error: could not download $name" >&2
  return 1
}

extract() { # tarball dirname
  local tb="$CACHE/$1" name="$2"
  if [ ! -d "$BUILD/$name" ]; then
    echo ">>> extracting $1"
    tar -xf "$tb" -C "$BUILD"
  fi
}

make_j() {
  make -j"$JOBS" SHELL="$SHELL_BIN" "$@"
}

# ---------------------------------------------------------------- GMP
fetch gmp-6.3.0.tar.gz \
  https://ftpmirror.gnu.org/gnu/gmp/gmp-6.3.0.tar.gz \
  https://ftp.gnu.org/gnu/gmp/gmp-6.3.0.tar.gz \
  https://gmplib.org/download/gmp/gmp-6.3.0.tar.gz
extract gmp-6.3.0.tar.gz gmp-6.3.0
if [ ! -f "$OUT/lib/libgmp.a" ]; then
  echo ">>> building gmp"
  ( cd "$BUILD/gmp-6.3.0" && \
    bash ./configure --prefix="$OUT" --host="$HOST" \
      --enable-static --disable-shared --with-pic \
      CFLAGS="$CFLAGS" && \
    make_j && make SHELL="$SHELL_BIN" install )
fi

# ---------------------------------------------------------------- MPFR
fetch mpfr-4.2.2.tar.xz \
  https://ftpmirror.gnu.org/gnu/mpfr/mpfr-4.2.2.tar.xz \
  https://ftp.gnu.org/gnu/mpfr/mpfr-4.2.2.tar.xz
extract mpfr-4.2.2.tar.xz mpfr-4.2.2
if [ ! -f "$OUT/lib/libmpfr.a" ]; then
  echo ">>> building mpfr"
  ( cd "$BUILD/mpfr-4.2.2" && \
    bash ./configure --prefix="$OUT" --host="$HOST" \
      --enable-static --disable-shared --with-pic --with-gmp="$OUT" \
      CFLAGS="$CFLAGS" && \
    make_j && make SHELL="$SHELL_BIN" install )
fi

# ---------------------------------------------------------------- libiconv
fetch libiconv-1.19.1.tar.gz \
  https://ftpmirror.gnu.org/gnu/libiconv/libiconv-1.19.1.tar.gz \
  https://ftp.gnu.org/pub/gnu/libiconv/libiconv-1.19.1.tar.gz
extract libiconv-1.19.1.tar.gz libiconv-1.19.1
if [ ! -f "$OUT/lib/libiconv.a" ]; then
  echo ">>> building libiconv"
  ( cd "$BUILD/libiconv-1.19.1" && \
    bash ./configure --prefix="$OUT" --host="$HOST" \
      --enable-static --disable-shared --with-pic \
      CFLAGS="$CFLAGS" && \
    make_j && make SHELL="$SHELL_BIN" install )
fi

# ---------------------------------------------------------------- libxml2
fetch libxml2-2.15.4.tar.xz \
  https://download.gnome.org/sources/libxml2/2.15/libxml2-2.15.4.tar.xz
extract libxml2-2.15.4.tar.xz libxml2-2.15.4
if [ ! -f "$OUT/lib/libxml2.a" ]; then
  echo ">>> building libxml2"
  ( cd "$BUILD/libxml2-2.15.4" && \
    bash ./configure --prefix="$OUT" --host="$HOST" \
      --enable-static --disable-shared --with-pic \
      --without-python --without-zlib --without-lzma --without-http --without-ftp \
      --with-iconv="$OUT" \
      CFLAGS="$CFLAGS" && \
    make_j && make SHELL="$SHELL_BIN" install )
fi

# ---------------------------------------------------------------- libqalculate
TARBALL="libqalculate-$VERSION.tar.gz"
fetch "$TARBALL" \
  "https://github.com/Qalculate/libqalculate/releases/download/v$VERSION/$TARBALL"
extract "$TARBALL" "libqalculate-$VERSION"
if [ ! -f "$OUT/lib/libqalculate.so" ] || [ "$(cat "$OUT/libqalculate.version" 2>/dev/null || true)" != "$VERSION" ] || [ "${FORCE_REBUILD:-0}" = "1" ]; then
  echo ">>> building libqalculate $VERSION"
  cd "$BUILD/libqalculate-$VERSION"
  # Android bionic has no pthread_cancel(); patch it out (same patch as
  # jherkenhoff/libqalculate-android).
  if ! grep -q "pthread_kill(m_thread, 0)" libqalculate/util.cc; then
    patch -p0 < "$SCRIPT_DIR/patches/liqalculate_util.patch"
  fi
  bash ./configure --prefix="$OUT" --host="$HOST" \
    --disable-nls --disable-textport --disable-rpath \
    --without-icu --without-libcurl --without-libintl-prefix \
    --enable-compiled-definitions \
    --enable-shared --disable-static \
    CPPFLAGS="-I$OUT/include" \
    LDFLAGS="-L$OUT/lib" \
    PKG_CONFIG_PATH="$OUT/lib/pkgconfig" \
    CFLAGS="$CFLAGS" CXXFLAGS="$CXXFLAGS"
  make_j SHELL="$SHELL_BIN"
  make SHELL="$SHELL_BIN" install
  echo "$VERSION" > "$OUT/libqalculate.version"
fi

echo ">>> done: $OUT"
ls -la "$OUT/lib" | head -20
