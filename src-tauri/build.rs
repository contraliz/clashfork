fn main() {
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=resources");
    tauri_build::build();
    // The mock Tauri application in the signed update integration test also
    // needs the Common Controls v6 manifest that Tauri links into binaries.
    if std::env::var("TARGET").is_ok_and(|target| target.ends_with("windows-msvc")) {
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        println!(
            "cargo:rustc-link-arg-tests={}",
            out.join("resource.lib").display()
        );
    }
}
