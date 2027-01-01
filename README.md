# Qalculate! for Android — Rust rebuild

A native Rust rebuild of [Qalculate! for Android](https://github.com/jherkenhoff/qalculate-android)
using:

- **UI**: Rust + [`egui`/`eframe`](https://github.com/emilk/egui) (OpenGL ES via `glow`, pure `NativeActivity`, no Kotlin/Java code at all)
- **Engine**: the real [`libqalculate`](https://github.com/Qalculate/libqalculate) C++ library, compiled from the official upstream release tarball (`5.13.2`) for Android ARM64
- **Bindings**: a small C++ shim (`native/src/qalc_shim.cpp`) exposing a C ABI that Rust calls through `extern "C"`

## Layout

```
qalculate-rust/
├── Cargo.toml               Rust crate (cdylib `libmain.so` + rlib)
├── build.rs                 compiles the C++ shim, links libqalculate
├── .cargo/config.toml       Android linker/flags (16 KB page alignment)
├── src/
│   ├── lib.rs               Android NativeActivity entry (`android_main`)
│   ├── app.rs               egui calculator UI, keypad, history, settings
│   └── engine.rs            safe Rust wrapper over the C ABI + tests
├── native/
│   ├── build-libqalculate.sh builds gmp/mpfr/libiconv/libxml2 + libqalculate
│   ├── src/qalc_shim.cpp    C ABI shim around libqalculate's `Calculator`
│   ├── patches/             Android bionic patch for libqalculate (pthread_cancel)
│   └── libqalculate-version.txt
├── android/                 AndroidManifest.xml + resources (launcher icon)
├── scripts/
│   ├── build-all.sh         native libs + Rust + APK
│   ├── build-rust.sh        cargo build for aarch64-linux-android
│   ├── package-apk.sh       aapt2 + python zip + apksigner (no Gradle)
│   └── update-libqalculate.sh  fetch latest upstream release & rebuild APK
└── dist/                    signed APKs
```

## Build

Prerequisites (Termux-style Android ARM64 environment):

```bash
pkg install rust rust-std-aarch64-linux-android clang make autoconf automake \
            libtool m4 patch pkg-config aapt2 apksigner openjdk-21
# Android SDK platform 35 (for android.jar), e.g. via sdkmanager:
sdkmanager "platforms;android-35"
```

Then:

```bash
bash scripts/build-all.sh
```

Outputs `dist/Qalculate-rust-0.1.0-arm64.apk` (signed with the debug keystore).

## Updating libqalculate

The engine is pinned by official upstream release tarballs, not a prebuilt
Maven AAR. To move to the latest `Qalculate/libqalculate` release:

```bash
bash scripts/update-libqalculate.sh          # checks GitHub for latest tag
bash scripts/update-libqalculate.sh 5.14.0   # or pin an explicit version
```

The script downloads the new release, re-applies the Android patch, rebuilds
`libqalculate.so`, recompiles the Rust app and re-packages the APK.

Native build artifacts live under `~/qalculate-native/` (sources cached in
`cache/`, output prefix in `prefix/arm64-v8a/`).

## Notes

- `libqalculate.so` is built with `--enable-compiled-definitions`, so all
  prefixes/units/functions/variables are compiled into the library — no XML
  assets need to be bundled.
- Dependencies (GMP, MPFR, libiconv, libxml2) are built statically into
  `libqalculate.so`; the APK ships only `libmain.so`, `libqalculate.so` and
  `libc++_shared.so`.
- Original APK reference: `../RFileExplorer/AppBackups/Qalculate!_0.2.4.apk`
  (com.jherkenhoff.qalculate 0.2.4).
