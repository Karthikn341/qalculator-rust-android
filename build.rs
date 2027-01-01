use std::path::PathBuf;

fn main() {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/data/user/0/com.oc.ide/files".to_string());
    let prefix = std::env::var("QALC_PREFIX").unwrap_or_else(|_| {
        format!("{home}/qalculate-native/prefix/arm64-v8a")
    });

    println!("cargo:rerun-if-env-changed=QALC_PREFIX");
    println!("cargo:rerun-if-changed=native/src/qalc_shim.cpp");

    let include = PathBuf::from(&prefix).join("include");
    let lib = PathBuf::from(&prefix).join("lib");

    let mut build = cc::Build::new();
    // Termux clang needs a versioned triple (API level); cc-rs otherwise emits
    // `--target=aarch64-linux-android`, which sys/cdefs.h rejects.
    if std::env::var("TARGET").as_deref() == Ok("aarch64-linux-android") {
        build.target("aarch64-linux-android24");
    }
    build
        .cpp(true)
        // We link libc++_shared.so explicitly below; suppress cc-rs's default
        // `-lc++` (which does not exist on Android).
        .cpp_link_stdlib(None)
        .file("native/src/qalc_shim.cpp")
        .include(&include)
        .include(include.join("libqalculate"))
        .flag_if_supported("-std=c++17")
        .flag_if_supported("-fPIC")
        .flag_if_supported("-Wno-deprecated-declarations")
        .compile("qalc_shim");

    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=dylib=qalculate");
    println!("cargo:rustc-link-lib=dylib=c++_shared");
}
