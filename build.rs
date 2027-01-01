use std::path::PathBuf;

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let is_android = target.contains("android");

    let default_prefix = if is_android {
        let home =
            std::env::var("HOME").unwrap_or_else(|_| "/data/user/0/com.oc.ide/files".to_string());
        format!("{home}/qalculate-native/prefix/arm64-v8a")
    } else {
        "/usr".to_string()
    };
    let prefix = std::env::var("QALC_PREFIX").unwrap_or(default_prefix);

    println!("cargo:rerun-if-env-changed=QALC_PREFIX");
    println!("cargo:rerun-if-changed=native/src/qalc_shim.cpp");

    let include = PathBuf::from(&prefix).join("include");
    let lib = PathBuf::from(&prefix).join("lib");

    let mut build = cc::Build::new();
    // Termux clang needs a versioned triple (API level); cc-rs otherwise emits
    // `--target=aarch64-linux-android`, which sys/cdefs.h rejects.
    if target.as_str() == "aarch64-linux-android" {
        build.target("aarch64-linux-android24");
    }
    build
        .cpp(true)
        // We link the C++ runtime explicitly below.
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
    if is_android {
        println!("cargo:rustc-link-lib=dylib=c++_shared");
    } else {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    }
}
