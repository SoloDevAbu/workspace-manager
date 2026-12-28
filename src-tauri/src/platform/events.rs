//! NotificationCenter tokens live and are removed on the main thread.
use block2::RcBlock;
use core_foundation::{
    base::{CFType, TCFType},
    boolean::CFBoolean,
    dictionary::{CFDictionary, CFDictionaryRef},
    string::CFString,
};
use core_graphics::display::CGDisplay;
use objc2::{rc::Retained, runtime::ProtocolObject, MainThreadMarker};
use objc2_app_kit::{
    NSApplicationDidChangeScreenParametersNotification, NSWorkspace, NSWorkspaceDidWakeNotification,
};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSObjectProtocol, NSSystemClockDidChangeNotification,
    NSSystemTimeZoneDidChangeNotification,
};
use std::{cell::RefCell, ptr::NonNull};

struct Observer {
    center: Retained<NSNotificationCenter>,
    token: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}
impl Drop for Observer {
    fn drop(&mut self) {
        // Only pass the opaque token to the center that registered it.
        unsafe { self.center.removeObserver((*self.token).as_ref()) }
    }
}
thread_local! {
    static OBSERVERS: RefCell<Vec<Observer>> = const {RefCell::new(Vec::new())};
}

pub fn watch(signal: Option<extern "C" fn(i32)>) -> bool {
    if MainThreadMarker::new().is_none() {
        return false;
    }
    OBSERVERS.with_borrow_mut(|observers| {
        observers.clear();
        let Some(send) = signal else { return };
        let center = NSNotificationCenter::defaultCenter();
        let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
        // AppKit and Foundation export immutable names. Blocks capture only
        // the static channel sender function and an integer event code.
        unsafe {
            for (source, name, code) in [
                (
                    &center,
                    NSApplicationDidChangeScreenParametersNotification,
                    1,
                ),
                (&workspace, NSWorkspaceDidWakeNotification, 2),
                (&center, NSSystemClockDidChangeNotification, 3),
                (&center, NSSystemTimeZoneDidChangeNotification, 3),
            ] {
                let block = RcBlock::new(move |_: NonNull<NSNotification>| send(code));
                let token = source.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    None,
                    None,
                    &block,
                );
                observers.push(Observer {
                    center: source.clone(),
                    token,
                });
            }
        }
    });
    true
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
}
pub fn available() -> bool {
    // Copy transfers ownership. A missing session must never authorize a switch.
    let raw = unsafe { CGSessionCopyCurrentDictionary() };
    if raw.is_null() {
        return false;
    }
    let session: CFDictionary<CFString, CFType> =
        unsafe { CFDictionary::wrap_under_create_rule(raw) };
    let flag = |name: &str| {
        session
            .find(CFString::new(name))
            .and_then(|v| v.downcast::<CFBoolean>())
            .is_some_and(bool::from)
    };
    flag("kCGSSessionOnConsoleKey")
        && flag("kCGSessionLoginDoneKey")
        && !flag("CGSSessionScreenIsLocked")
        && !CGDisplay::main().is_asleep()
}

// Only the current app and a fixed argument are eligible. Use a per-user
// Aqua job with an atomic replace and no immediate bootstrap.
pub fn login(mode: i32) -> Option<bool> {
    const LABEL: &str = "com.solodevabu.workspacemanager.login";
    let folder = std::env::home_dir()?.join("Library/LaunchAgents");
    let path = folder.join(format!("{LABEL}.plist"));
    if mode == 0 {
        if path.try_exists().ok()? {
            std::fs::remove_file(path).ok()?
        }
        return Some(false);
    }
    let exe = std::env::current_exe().ok()?;
    let job = serde_json::json!({
        "Label":LABEL, "ProgramArguments":[exe.to_str()?,"--login"],
        "RunAtLoad":true, "LimitLoadToSessionType":"Aqua"
    });
    if mode < 0 {
        return Some(plist::from_file::<_, serde_json::Value>(path).is_ok_and(|v| v == job));
    }
    std::fs::create_dir_all(&folder).ok()?;
    let mut tmp = tempfile::NamedTempFile::new_in(folder).ok()?;
    plist::to_writer_xml(&mut tmp, &job).ok()?;
    tmp.persist(path).ok()?;
    Some(true)
}
