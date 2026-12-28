fn main() {
    #[cfg(feature = "desktop")]
    {
        tauri_build::build();
        if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
            println!("cargo:rerun-if-changed=native/events.c");
            cc::Build::new().file("native/events.c").compile("events");
            for lib in ["comctl32", "wtsapi32", "advapi32"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
    }
}
