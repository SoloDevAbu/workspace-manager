// Only scalar notifications cross the native boundary. Never keep a WebView
// reference in an observer, and never block the native event loop on SQLite.
use tauri::WebviewWindow;
#[cfg(target_os = "macos")]
use workspace_manager::platform::events;
use workspace_manager::workspace::Result;
#[cfg(windows)]
extern "C" {
    fn wm_watch(handle: usize, signal: Option<extern "C" fn(i32)>) -> i32;
    fn wm_available() -> i32;
    fn wm_login(mode: i32) -> i32;
}
pub fn available() -> bool {
    #[cfg(windows)]
    unsafe {
        wm_available() != 0
    }
    #[cfg(target_os = "macos")]
    {
        events::available()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    false
}
pub fn login(mode: i32) -> Result<bool> {
    if !crate::smoke_mode() {
        #[cfg(windows)]
        unsafe {
            match wm_login(mode) {
                0 => return Ok(false),
                1 => return Ok(true),
                _ => {}
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(value) = events::login(mode) {
            return Ok(value);
        }
    }
    if mode < 0 {
        return Ok(false);
    }
    Err("Login registration unavailable")
}
pub fn watch(_window: &WebviewWindow, _enable: bool) -> bool {
    #[cfg(windows)]
    {
        let handle = match _window.hwnd() {
            Ok(h) => h.0 as usize,
            Err(_) => return false,
        };
        // Installed and detached on the main thread, callback has static lifetime.
        unsafe { wm_watch(handle, _enable.then_some(super::signal)) != 0 }
    }
    #[cfg(target_os = "macos")]
    {
        events::watch(_enable.then_some(super::signal))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    false
}
