fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    println!("cargo:rerun-if-changed=native/windows.c");
    println!("cargo:rerun-if-changed=native/macos.m");
    match os.as_str() {
        "windows" => {
            cc::Build::new().file("native/windows.c").compile("ko_eng_native");
            for lib in ["user32", "shell32", "advapi32"] { println!("cargo:rustc-link-lib={lib}"); }
        }
        "macos" => {
            cc::Build::new().file("native/macos.m").flag("-fobjc-arc").compile("ko_eng_native");
            println!("cargo:rustc-link-lib=framework=AppKit");
            println!("cargo:rustc-link-lib=framework=Foundation");
        }
        _ => {}
    }
}
