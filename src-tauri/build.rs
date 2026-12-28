fn main() {
    #[cfg(feature = "desktop")]
    {
        tauri_build::build();
        match std::env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
            "windows" => {
                println!("cargo:rerun-if-changed=native/events.c");
                cc::Build::new().file("native/events.c").compile("events");
                for lib in ["comctl32", "wtsapi32", "advapi32"] {
                    println!("cargo:rustc-link-lib={lib}");
                }
            }
            "macos" => {
                println!("cargo:rerun-if-changed=native/events.m");
                cc::Build::new()
                    .file("native/events.m")
                    .flag("-fobjc-arc")
                    .compile("events");
            }
            _ => {}
        }
    }
}
