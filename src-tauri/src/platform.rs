pub trait Platform {
    fn name(&self) -> &'static str;
}
pub struct Native;

#[cfg(target_os = "windows")]
impl Platform for Native {
    fn name(&self) -> &'static str {
        "Windows"
    }
}
#[cfg(target_os = "macos")]
impl Platform for Native {
    fn name(&self) -> &'static str {
        "macOS"
    }
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
impl Platform for Native {
    fn name(&self) -> &'static str {
        std::env::consts::OS
    }
}
