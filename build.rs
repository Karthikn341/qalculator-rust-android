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

    cc::Build::new()
        .cpp(true)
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
