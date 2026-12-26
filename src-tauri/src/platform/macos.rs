use super::*;
use accessibility_sys::*;
use core_foundation::{
    array::CFArray,
    base::{CFType, TCFType},
    boolean::CFBoolean,
    dictionary::CFDictionary,
    number::CFNumber,
    string::CFString,
};
use core_graphics::{
    display::CGDisplay,
    geometry::{CGPoint, CGRect, CGSize},
    window as cg,
};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplicationActivationPolicy, NSScreen, NSWorkspace};
use objc2_foundation::{NSNumber, NSRect, NSString};
use std::{
    ptr,
    time::{Duration, Instant},
};

fn frame(r: NSRect, top: f64) -> Rect {
    Rect {
        x: r.origin.x,
        y: r.origin.y,
        width: r.size.width,
        height: r.size.height,
    }
    .from_appkit(top)
}
fn trusted() -> bool {
    // The no-options variant never requests a prompt.
    unsafe { AXIsProcessTrusted() }
}

impl Platform for Native {
    fn authorized(&self) -> bool {
        trusted()
    }
    fn name(&self) -> &'static str {
        "macOS"
    }
    fn request_access(&self) -> Result<()> {
        // The option key is borrowed from ApplicationServices, retained by CFString.
        unsafe {
            let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
            let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
            AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef());
        }
        Ok(())
    }
    fn screens(&self) -> Result<Vec<Display>> {
        let mtm = MainThreadMarker::new().ok_or("Main thread required")?;
        let mut scan = Scan::new(Access::Limited);
        let screens = NSScreen::screens(mtm);
        if !screens.is_empty() {
            let top = screens.objectAtIndex(0).frame().size.height;
            for index in 0..screens.len() {
                let screen = screens.objectAtIndex(index);
                let number = screen
                    .deviceDescription()
                    .objectForKey(&NSString::from_str("NSScreenNumber"))
                    .and_then(|n| n.downcast::<NSNumber>().ok())
                    .map(|n| n.unsignedIntValue());
                let primary = number
                    .map(|id| CGDisplay::new(id).is_main())
                    .unwrap_or(scan.report.displays.is_empty());
                let scale = screen.backingScaleFactor();
                scan.report.displays.push(Display {
                    hint: number.and_then(|n| {
                        let d = CGDisplay::new(n);
                        let serial = d.serial_number();
                        (serial != 0 && serial != u32::MAX).then(|| {
                            fingerprint(&format!(
                                "mac:{}:{}:{}",
                                d.vendor_number(),
                                d.model_number(),
                                serial
                            ))
                        })
                    }),
                    id: number.map(|id| id.to_string()),
                    primary,
                    bounds: frame(screen.frame(), top),
                    work: frame(screen.visibleFrame(), top).valid(),
                    scale: (scale > 0.).then_some(scale),
                });
            }
        }
        Ok(scan.report.displays)
    }
    fn prepare(&self) -> Result<Scan> {
        let mut scan = Scan::new(Access::Limited);
        scan.report.displays = self.screens()?;
        let apps = NSWorkspace::sharedWorkspace().runningApplications();
        for index in 0..apps.len() {
            let app = apps.objectAtIndex(index);
            if app.activationPolicy() != NSApplicationActivationPolicy::Regular
                || app.isTerminated()
            {
                continue;
            }
            let pid = app.processIdentifier();
            if pid <= 0 {
                continue;
            }
            let pid = pid as u32;
            let id = app
                .bundleIdentifier()
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty());
            let key = id
                .clone()
                .map(Identity::Bundle)
                .unwrap_or(Identity::Process(pid));
            scan.register(pid, key, app.localizedName().map(|s| s.to_string()), id);
        }
        Ok(scan)
    }
    fn detect(&self, mut scan: Scan) -> Result<Report> {
        let mut fallback = HashSet::new();
        if trusted() {
            scan.report.access = Access::Accessibility;
            let started = Instant::now();
            let pids: Vec<_> = scan.processes.keys().copied().collect();
            for pid in pids {
                if started.elapsed() > Duration::from_secs(5) {
                    scan.issue(Issue::Timeout);
                    fallback.insert(pid);
                    continue;
                }
                match ax_windows(pid, true) {
                    Ok(windows) if !windows.is_empty() => {
                        for (i, w) in windows.into_iter().enumerate() {
                            scan.add(i, w.window)
                        }
                    }
                    result => {
                        if let Err(issue) = result {
                            scan.issue(issue)
                        }
                        fallback.insert(pid);
                    }
                }
            }
            if !trusted() {
                // Discard privileged data if authorization changed mid-scan.
                scan.report.access = Access::Limited;
                for app in &mut scan.report.apps {
                    app.windows.clear()
                }
                scan.seen.clear();
            }
        }
        if scan.report.access == Access::Limited || !fallback.is_empty() {
            public_windows(&mut scan, &fallback)
        }
        Ok(scan.finish())
    }
}

// AX and CG arrays below contain CF objects. Retain each borrowed value before
// inspecting its dynamic type, so it can never outlive the containing array.
fn element(array: &CFArray, index: isize) -> Option<CFType> {
    let raw = *array.get(index)?;
    (!raw.is_null()).then(|| unsafe { CFType::wrap_under_get_rule(raw) })
}
fn boolean(value: &CFType) -> Option<bool> {
    value
        .instance_of::<CFBoolean>()
        .then(|| unsafe { CFBoolean::wrap_under_get_rule(value.as_CFTypeRef().cast()).into() })
}
fn geometry(position: &CFType, size: &CFType) -> Option<Rect> {
    // The CF type check and AXValueGetValue's subtype check guard both outputs.
    unsafe {
        if position.type_of() != AXValueGetTypeID() || size.type_of() != AXValueGetTypeID() {
            return None;
        }
        let mut p = CGPoint::new(0., 0.);
        let mut s = CGSize::new(0., 0.);
        if !AXValueGetValue(
            position.as_CFTypeRef() as AXValueRef,
            kAXValueTypeCGPoint,
            (&mut p as *mut CGPoint).cast(),
        ) || !AXValueGetValue(
            size.as_CFTypeRef() as AXValueRef,
            kAXValueTypeCGSize,
            (&mut s as *mut CGSize).cast(),
        ) {
            return None;
        }
        Rect {
            x: p.x,
            y: p.y,
            width: s.width,
            height: s.height,
        }
        .valid()
    }
}
fn error(code: AXError) -> Issue {
    if code == kAXErrorCannotComplete {
        Issue::Timeout
    } else if code == kAXErrorInvalidUIElement {
        Issue::Changed
    } else {
        Issue::Unavailable
    }
}

fn attributes(include_title: bool) -> CFArray<CFString> {
    let names = [
        "AXPosition",
        "AXSize",
        "AXMinimized",
        "AXFullScreen",
        "AXTitle",
    ];
    CFArray::from_CFTypes(
        &names[..if include_title { 5 } else { 4 }]
            .iter()
            .map(|n| CFString::new(n))
            .collect::<Vec<_>>(),
    )
}

// The caller holds the retained AX element throughout this bounded read.
fn read_window(
    proxy: AXUIElementRef,
    pid: u32,
    keys: &CFArray<CFString>,
) -> std::result::Result<Window, Issue> {
    unsafe {
        let mut out = ptr::null();
        let code =
            AXUIElementCopyMultipleAttributeValues(proxy, keys.as_concrete_TypeRef(), 0, &mut out);
        if code != 0 || out.is_null() {
            return Err(error(code));
        }
        let attrs = CFArray::wrap_under_create_rule(out);
        let get = |index| element(&attrs, index);
        let title = (keys.len() == 5)
            .then(|| get(4))
            .flatten()
            .and_then(|v| v.downcast::<CFString>())
            .map(|s| s.to_string().chars().take(1024).collect());
        let bounds = get(0).zip(get(1)).and_then(|(p, s)| geometry(&p, &s));
        let mini = get(2).as_ref().and_then(boolean);
        let full = get(3).as_ref().and_then(boolean);
        let state = match (mini, full) {
            (Some(true), _) => Some(State::Minimized),
            (_, Some(true)) => Some(State::Fullscreen),
            (Some(false), Some(false)) => Some(State::Normal),
            _ => None,
        };
        Ok(Window {
            pid,
            title,
            bounds,
            state,
            visible: if mini == Some(true) {
                Some(false)
            } else {
                None
            },
            display: None,
            dpi: None,
        })
    }
}
fn ax_windows(pid: u32, include_title: bool) -> std::result::Result<Vec<Live>, Issue> {
    let started = Instant::now();
    // All Create/Copy references are owned by RAII wrappers. Set timeouts on
    // each proxy because a per-element timeout isn't inherited by child proxies.
    unsafe {
        let raw = AXUIElementCreateApplication(pid as i32);
        if raw.is_null() {
            return Err(Issue::Changed);
        }
        let _owner = CFType::wrap_under_create_rule(raw.cast());
        if AXUIElementSetMessagingTimeout(raw, 0.12) != 0 {
            return Err(Issue::Unavailable);
        }
        let attr = CFString::new("AXWindows");
        let mut ptr = ptr::null();
        let code = AXUIElementCopyAttributeValue(raw, attr.as_concrete_TypeRef(), &mut ptr);
        if code != 0 || ptr.is_null() {
            return Err(error(code));
        }
        let list = CFType::wrap_under_create_rule(ptr)
            .downcast_into::<CFArray>()
            .ok_or(Issue::Unavailable)?;
        let keys = attributes(include_title);
        let mut result = vec![];

        for i in 0..list.len() {
            if started.elapsed() > Duration::from_millis(450) {
                return Err(Issue::Timeout);
            }
            let w = element(&list, i).ok_or(Issue::Changed)?;
            if w.type_of() != AXUIElementGetTypeID() || result.iter().any(|l: &Live| l.element == w)
            {
                continue;
            }
            let proxy = w.as_CFTypeRef() as AXUIElementRef;

            if AXUIElementSetMessagingTimeout(proxy, 0.12) != 0 {
                return Err(Issue::Unavailable);
            }
            let window = read_window(proxy, pid, &keys)?;
            result.push(Live { element: w, window });
        }
        Ok(result)
    }
}

// Quartz metadata only. Never request an image or read the CG window name.
fn public_windows(scan: &mut Scan, fallback: &HashSet<u32>) {
    let Some(list) = cg::copy_window_info(
        cg::kCGWindowListOptionOnScreenOnly | cg::kCGWindowListExcludeDesktopElements,
        0,
    ) else {
        scan.issue(Issue::Unavailable);
        return;
    };
    for i in 0..list.len() {
        let Some(dict) = element(&list, i).and_then(|v| v.downcast_into::<CFDictionary>()) else {
            continue;
        };
        // Window Server returns a CFString-keyed dictionary with CF object values.
        let get = |key: &str| -> Option<CFType> {
            let key = CFString::new(key);
            let raw = *dict.find(key.as_CFTypeRef())?;
            Some(unsafe { CFType::wrap_under_get_rule(raw) })
        };
        let num = |key| get(key)?.downcast::<CFNumber>()?.to_i64();
        let Some(pid) = num("kCGWindowOwnerPID").and_then(|v| u32::try_from(v).ok()) else {
            continue;
        };
        if !scan.contains(pid)
            || (scan.report.access != Access::Limited && !fallback.contains(&pid))
            || num("kCGWindowLayer") != Some(0)
        {
            continue;
        }
        let bounds = get("kCGWindowBounds")
            .and_then(|v| v.downcast_into::<CFDictionary>())
            .and_then(|d| CGRect::from_dict_representation(&d))
            .map(|r| Rect {
                x: r.origin.x,
                y: r.origin.y,
                width: r.size.width,
                height: r.size.height,
            });
        let Some(id) = num("kCGWindowNumber") else {
            continue;
        };
        scan.add(
            id as usize,
            Window {
                pid,
                bounds,
                state: None,
                visible: Some(true),
                title: None,
                display: None,
                dpi: None,
            },
        );
    }
}

use objc2_app_kit::{NSRunningApplication, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSBundle, NSURL};
use std::path::Path;
pub struct Desktop(Vec<Display>, Vec<String>);

// Only retained AX window proxies are stored. Transfer ownership between
// serialized workers, never access an element concurrently or offload AppKit.
#[derive(Clone, PartialEq)]
pub struct Ticket(CFType);
unsafe impl Send for Ticket {}

fn attribute(proxy: AXUIElementRef, name: &str) -> Option<CFType> {
    let mut ptr = ptr::null();
    let key = CFString::new(name);
    // The caller holds the parent proxy. Own the Copy result until the
    // attribute check or scoped button operation finishes.
    unsafe {
        if AXUIElementCopyAttributeValue(proxy, key.as_concrete_TypeRef(), &mut ptr) != 0
            || ptr.is_null()
        {
            return None;
        }
        Some(CFType::wrap_under_create_rule(ptr))
    }
}
// A named standard minimize control is a separate capability from a writable
// AXMinimized value. Never press a generic button or retry a submitted action.
fn minimize_button(proxy: AXUIElementRef, pid: u32) -> Result<Option<CFType>> {
    let Some(value) = attribute(proxy, kAXMinimizeButtonAttribute) else {
        return Ok(None);
    };
    let button = value.as_CFTypeRef() as AXUIElementRef;
    let mut owner = 0;
    // Verify the type before using the Copy result as an element. Keep the
    // retained CFType alive through the caller's synchronous action.
    if unsafe {
        value.type_of() != AXUIElementGetTypeID()
            || AXUIElementGetPid(button, &mut owner) != 0
            || owner as u32 != pid
            || AXUIElementSetMessagingTimeout(button, 1.) != 0
    } || !attribute(button, "AXSubrole")
        .and_then(|v| v.downcast::<CFString>())
        .is_some_and(|s| s == kAXMinimizeButtonSubrole)
        || attribute(button, "AXEnabled").as_ref().and_then(boolean) != Some(true)
    {
        return Err("Minimize control unavailable");
    }
    Ok(Some(value))
}

impl Operations for Desktop {
    fn ticket(&self, l: &Live) -> Option<Ticket> {
        Some(Ticket(l.element.clone()))
    }
    fn others(&self, _stop: &dyn Fn() -> bool) -> Vec<String> {
        self.1.clone()
    }
    fn observe(&self, key: &str, l: &Live) -> Result<Window> {
        if !self.running(key)?.contains(&l.window.pid) {
            return Err(CHANGED);
        }
        read_window(
            l.element.as_CFTypeRef() as AXUIElementRef,
            l.window.pid,
            &attributes(false),
        )
        .map_err(|_| CHANGED)
    }
    fn eligible(&self, l: &Live) -> bool {
        let proxy = l.element.as_CFTypeRef() as AXUIElementRef;
        trusted()
            && attribute(proxy, "AXSubrole")
                .and_then(|v| v.downcast::<CFString>())
                .is_some_and(|s| s == "AXStandardWindow")
            && attribute(proxy, "AXModal").as_ref().and_then(boolean) == Some(false)
    }

    fn fixture_owner(&self, pid: u32, path: &str) -> bool {
        NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)
            .and_then(|a| a.bundleURL())
            .and_then(|u| u.path())
            .is_some_and(|s| {
                Path::new(&s.to_string())
                    .canonicalize()
                    .is_ok_and(|p| p == Path::new(path))
            })
    }
    fn start(scan: Scan) -> Result<Self> {
        if !trusted() {
            return Err(DENIED);
        }
        Ok(Self(
            scan.report.displays,
            scan.report
                .apps
                .into_iter()
                .filter_map(|a| a.identity)
                .collect(),
        ))
    }
    fn displays(&self) -> &[Display] {
        &self.0
    }
    fn running(&self, key: &str) -> Result<Vec<u32>> {
        if !trusted() {
            return Err(DENIED);
        }
        let apps =
            NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(key));
        let mut result = vec![];
        let mut bundles = HashSet::new();
        for i in 0..apps.len() {
            let app = apps.objectAtIndex(i);
            if app.isTerminated() {
                continue;
            }
            let pid = app.processIdentifier();
            if pid <= 0
                || pid as u32 == std::process::id()
                || app.activationPolicy() != NSApplicationActivationPolicy::Regular
            {
                return Err(BLOCKED);
            }
            let path = app.bundleURL().and_then(|u| u.path()).ok_or(BLOCKED)?;
            bundles.insert(path.to_string());
            if bundles.len() > 1 {
                return Err("Multiple bundles share this identity");
            }
            result.push(pid as u32)
        }
        Ok(result)
    }
    fn windows(&self, pids: &[u32]) -> Result<Vec<Live>> {
        if !trusted() {
            return Err(DENIED);
        }
        let mut result = vec![];
        for &pid in pids {
            result.extend(ax_windows(pid, false).map_err(|_| "Window information unavailable")?)
        }
        Ok(result)
    }
    fn launch(&self, key: &str, fixture: Option<&str>, stop: &dyn Fn() -> bool) -> Result<()> {
        let ws = NSWorkspace::sharedWorkspace();
        let id = NSString::from_str(key);
        let url = if let Some(test) = fixture {
            NSURL::fileURLWithPath(&NSString::from_str(test))
        } else {
            let urls = ws.URLsForApplicationsWithBundleIdentifier(&id);
            if urls.len() != 1 {
                return Err(BLOCKED);
            }
            urls.objectAtIndex(0)
        };
        let name = url.path().ok_or(BLOCKED)?.to_string();
        let path = Path::new(&name);
        if !url.isFileURL()
            || path.extension().is_none_or(|s| s != "app")
            || path.canonicalize().map_err(|_| BLOCKED)? != path
            || (fixture.is_none()
                && !path.starts_with("/Applications")
                && !path.starts_with("/System/Applications"))
        {
            return Err(BLOCKED);
        }
        let bundle = NSBundle::bundleWithURL(&url).ok_or(BLOCKED)?;
        if bundle
            .bundleIdentifier()
            .is_none_or(|b| b.to_string() != key)
            || bundle.executableURL().is_none()
            || !self.running(key)?.is_empty()
        {
            return Err(BLOCKED);
        }
        let config = NSWorkspaceOpenConfiguration::configuration();
        config.setActivates(false);
        config.setCreatesNewApplicationInstance(false);
        config.setPromptsUserIfNeeded(false);
        if stop() {
            return Err(CANCELLED);
        }
        if !trusted() {
            return Err(DENIED);
        }
        ws.openApplicationAtURL_configuration_completionHandler(&url, &config, None);
        Ok(())
    }
    fn place(
        &self,
        key: &str,
        live: &Live,
        bounds: Option<Rect>,
        state: &Option<State>,
        stop: &dyn Fn() -> bool,
    ) -> Result<()> {
        let pid = live.window.pid;
        let proxy = live.element.as_CFTypeRef() as AXUIElementRef;
        let check = || {
            if stop() {
                return Err(CANCELLED);
            }
            if !trusted() {
                return Err(DENIED);
            }
            let mut actual = 0;
            // The retained element outlives each synchronous call.
            if unsafe { AXUIElementGetPid(proxy, &mut actual) } != 0
                || actual != pid as i32
                || !self.running(key)?.contains(&pid)
            {
                return Err(CHANGED);
            }
            Ok(())
        };
        let keys = attributes(false);
        let current = || {
            check()?;
            read_window(proxy, pid, &keys).map_err(|_| CHANGED)
        };
        let now = current()?;
        if now.bounds != live.window.bounds || now.state != live.window.state {
            return Err(CHANGED);
        }
        if reached(&now, bounds, state) {
            return Ok(());
        }
        if now.state == Some(State::Fullscreen) || state == &Some(State::Fullscreen) {
            return Err(UNSUPPORTED);
        }
        let writable = |name: &str| {
            check()?;
            let a = CFString::new(name);
            let mut yes = 0;
            if unsafe { AXUIElementIsAttributeSettable(proxy, a.as_concrete_TypeRef(), &mut yes) }
                != 0
                || yes == 0
            {
                return Err("Window attribute is read-only");
            }
            Ok(a)
        };
        let write = |name: &str, value: &CFType| {
            let attr = writable(name)?;
            if unsafe {
                AXUIElementSetAttributeValue(
                    proxy,
                    attr.as_concrete_TypeRef(),
                    value.as_CFTypeRef(),
                )
            } != 0
            {
                return Err(FAILED);
            }
            Ok(())
        };
        let minimize = state == &Some(State::Minimized);
        if !minimize && bounds.is_some() && now.state != Some(State::Minimized) {
            writable("AXPosition")?;
            writable("AXSize")?;
        }
        if minimize || now.state == Some(State::Minimized) {
            // AppKit may not return until a Dock transition completes. Only
            // this selected proxy gets a longer bound. Never replay a write.
            if unsafe { AXUIElementSetMessagingTimeout(proxy, 1.0) } != 0 {
                return Err(CHANGED);
            }
            let button = if minimize {
                minimize_button(proxy, pid)?
            } else {
                None
            };
            if let Some(control) = button {
                let press = CFString::new(kAXPressAction);
                check()?;
                if !self.eligible(live) {
                    return Err("Minimize control unavailable");
                }
                // A Dock animation can consume the reply deadline even
                // though the action completed. Only readback proves success.
                let _ack = unsafe {
                    AXUIElementPerformAction(
                        control.as_CFTypeRef() as AXUIElementRef,
                        press.as_concrete_TypeRef(),
                    )
                };
            } else {
                // A failed preflight must still stop immediately. Only a
                // submitted write with a missing acknowledgement is uncertain.
                match write("AXMinimized", &CFBoolean::from(minimize).as_CFType()) {
                    Ok(()) | Err(FAILED) => {}
                    Err(e) => return Err(e),
                }
            }
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(45));
                check()?;
                let observed = match read_window(proxy, pid, &keys) {
                    Ok(w) => w,
                    Err(Issue::Timeout) => continue,
                    Err(_) => return Err(CHANGED),
                };
                if reached(&observed, bounds, state) {
                    return Ok(());
                }
                if !minimize && observed.state == Some(State::Normal) {
                    break;
                }
            }
            if minimize || current()?.state != Some(State::Normal) {
                return Err("Window state change not confirmed");
            }
            if bounds.is_some() {
                writable("AXPosition")?;
                writable("AXSize")?;
            }
        }
        if let Some(b) = bounds.filter(|_| !minimize) {
            let p = CGPoint::new(b.x, b.y);
            let size = CGSize::new(b.width, b.height);
            // AXValueCreate copies the typed structures and transfers ownership.
            let make = |kind, ptr| {
                let raw = unsafe { AXValueCreate(kind, ptr) };
                if raw.is_null() {
                    return Err(FAILED);
                }
                Ok(unsafe { CFType::wrap_under_create_rule(raw.cast()) })
            };
            let position = make(kAXValueTypeCGPoint, (&p as *const CGPoint).cast())?;
            let dimensions = make(kAXValueTypeCGSize, (&size as *const CGSize).cast())?;
            write("AXPosition", &position)?;
            write("AXSize", &dimensions)?;
        }
        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(45));
            if reached(&current()?, bounds, state) {
                return Ok(());
            }
        }
        Err(FAILED)
    }
}

pub fn open_resource(
    r: &crate::resources::Resource,
    fixture: Option<&str>,
    stop: &dyn Fn() -> bool,
) -> Result<&'static str> {
    use crate::resources::Kind::*;
    use objc2_foundation::NSArray;
    let t = &r.target;
    let ws = NSWorkspace::sharedWorkspace();
    if stop() {
        return Err(CANCELLED);
    }
    let file = |s: &str| NSURL::fileURLWithPath(&NSString::from_str(s));
    if matches!(r.kind, Website | Folder) {
        let target = if r.kind == Website {
            NSURL::URLWithString(&NSString::from_str(
                url::Url::parse(t).map_err(|_| BLOCKED)?.as_str(),
            ))
            .ok_or(BLOCKED)?
        } else {
            file(t)
        };
        return ws
            .openURL(&target)
            .then_some("Open requested")
            .ok_or(BLOCKED);
    }
    let path = match r.kind {
        Application => t.as_str(),
        Terminal => "/System/Applications/Utilities/Terminal.app",
        File if !r.code => "/System/Applications/TextEdit.app",
        _ => "/Applications/Visual Studio Code.app",
    };
    let p = Path::new(path);
    if fixture.is_none()
        && !p.starts_with("/Applications")
        && !p.starts_with("/System/Applications")
    {
        return Err(BLOCKED);
    }
    let url = file(path);
    let bundle = NSBundle::bundleWithURL(&url).ok_or(BLOCKED)?;
    let id = bundle.bundleIdentifier().ok_or(BLOCKED)?;
    if bundle.executableURL().is_none() || p.canonicalize().map_err(|_| BLOCKED)? != p {
        return Err(BLOCKED);
    }
    if fixture.is_none() {
        let matches = ws.URLsForApplicationsWithBundleIdentifier(&id);
        if matches.len() != 1 || matches.objectAtIndex(0).path() != url.path() {
            return Err(BLOCKED);
        }
    }
    if is_code(path) && id.to_string() != "com.microsoft.VSCode" {
        return Err(BLOCKED);
    }
    let config = NSWorkspaceOpenConfiguration::configuration();
    config.setActivates(false);
    config.setPromptsUserIfNeeded(false);
    config.setCreatesNewApplicationInstance(false);
    if stop() {
        return Err(CANCELLED);
    }
    if r.new_window {
        config.setArguments(&NSArray::from_retained_slice(&[NSString::from_str(
            "--new-window",
        )]))
    }
    if r.kind == Application && r.directory.is_empty() {
        let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id);
        if !apps.is_empty() {
            if apps.objectAtIndex(0).bundleURL().and_then(|v| v.path()) != url.path() {
                return Err(BLOCKED);
            }
            return Ok("Already running");
        }
        ws.openApplicationAtURL_configuration_completionHandler(&url, &config, None);
    } else {
        let doc = file(if r.kind == Application {
            &r.directory
        } else {
            t
        });
        ws.openURLs_withApplicationAtURL_configuration_completionHandler(
            &NSArray::from_retained_slice(&[doc]),
            &url,
            &config,
            None,
        );
    }
    Ok("Open requested")
}

#[cfg(test)]
impl Ticket {
    pub(super) fn synthetic(n: usize) -> Self {
        Self(CFNumber::from(n as i64).as_CFType())
    }
}
