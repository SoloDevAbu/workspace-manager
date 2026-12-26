use super::*;
use std::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, RECT},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        Gdi::*,
    },
    System::Threading::*,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

// EnumWindows and EnumDisplayMonitors call synchronously. The caller owns each
// vector for the entire call. No handle is retained beyond this scan.
unsafe extern "system" fn collect_hwnd(hwnd: HWND, data: isize) -> i32 {
    (*(data as *mut Vec<HWND>)).push(hwnd);
    1
}
unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: isize,
) -> i32 {
    (*(data as *mut Vec<HMONITOR>)).push(monitor);
    1
}

fn rect(r: RECT) -> Rect {
    Rect {
        x: r.left.into(),
        y: r.top.into(),
        width: r.right as f64 - r.left as f64,
        height: r.bottom as f64 - r.top as f64,
    }
}
fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(buf.split(|u| *u == 0).next().unwrap_or_default())
}
fn executable(pid: u32) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    // A limited query handle grants no write or process-memory access.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let ok =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 || len == 0 {
            return None;
        }
        String::from_utf16(&buf[..len as usize]).ok()
    }
}

fn displays(scan: &mut Scan) -> HashMap<HMONITOR, usize> {
    let mut monitors = Vec::<HMONITOR>::new();
    let mut indices = HashMap::new();
    // The extended struct begins with MONITORINFO. cbSize requests device names.
    unsafe {
        if EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect_monitor),
            &mut monitors as *mut _ as isize,
        ) == 0
        {
            scan.issue(Issue::Displays)
        }
        for handle in monitors {
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(handle, &mut info.monitorInfo) == 0 {
                scan.issue(Issue::Displays);
                continue;
            }
            let (mut x, mut y) = (0, 0);
            let scale = (GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut x, &mut y) >= 0 && x > 0)
                .then_some(x as f64 / 96.);
            if scale.is_none() {
                scan.issue(Issue::Displays)
            }
            indices.insert(handle, scan.report.displays.len());
            let id = text(&info.szDevice);
            // A PnP interface path is a connection hint, never a guaranteed
            // panel serial. A dock or port swap can change it.
            let mut device = DISPLAY_DEVICEW {
                cb: size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            let hint = if EnumDisplayDevicesW(
                info.szDevice.as_ptr(),
                0,
                &mut device,
                EDD_GET_DEVICE_INTERFACE_NAME,
            ) != 0
            {
                let path = text(&device.DeviceID);
                (!path.is_empty()).then(|| fingerprint(&path.to_ascii_uppercase()))
            } else {
                None
            };
            scan.report.displays.push(Display {
                hint,
                id: (!id.is_empty()).then_some(id),
                bounds: rect(info.monitorInfo.rcMonitor),
                work: rect(info.monitorInfo.rcWork).valid(),
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                scale,
            });
        }
    }
    indices
}

fn inspect(
    scan: &mut Scan,
    hwnd: HWND,
    displays: &HashMap<HMONITOR, usize>,
    token: usize,
    include_title: bool,
) {
    // All Win32 output buffers have fixed capacities. Cross-process GetWindowTextW
    // reads the cached caption without messaging the owner. Never read controls.
    unsafe {
        let mut pid = 0;
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 {
            scan.issue(Issue::Changed);
            return;
        }
        if pid == std::process::id() || pid == 0 || IsWindowVisible(hwnd) == 0 {
            return;
        }
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let helper = style & WS_EX_APPWINDOW == 0
            && (style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0
                || !GetWindow(hwnd, GW_OWNER).is_null());
        let mut class = [0; 256];
        GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let system = hwnd == GetShellWindow()
            || matches!(
                text(&class).as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
                    | "tooltips_class32"
                    | "#32768"
            );
        let mut cloaked = 0u32;
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            size_of::<u32>() as u32,
        );
        if !user_window(true, cloaked != 0, helper, system) {
            return;
        }
        if hr < 0 {
            scan.issue(Issue::Unavailable)
        }
        let title = include_title.then(|| {
            let mut caption = [0; 1024];
            GetWindowTextW(hwnd, caption.as_mut_ptr(), caption.len() as i32);
            text(&caption)
        });
        let state = if IsIconic(hwnd) != 0 {
            State::Minimized
        } else if IsZoomed(hwnd) != 0 {
            State::Maximized
        } else {
            State::Normal
        };
        let mut r = RECT::default();
        // Minimized coordinates are shell sentinels, not the restore rectangle.
        let bounds = if state == State::Minimized {
            None
        } else if GetWindowRect(hwnd, &mut r) != 0 {
            rect(r).valid()
        } else {
            scan.issue(Issue::Unavailable);
            None
        };
        let display = displays
            .get(&MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL))
            .copied();
        let dpi = GetDpiForWindow(hwnd);
        let path = if scan.contains(pid) {
            None
        } else {
            executable(pid)
        };
        let mut current = 0;
        if GetWindowThreadProcessId(hwnd, &mut current) == 0 || current != pid {
            scan.issue(Issue::Changed);
            return;
        }
        if !scan.contains(pid) {
            if let Some(path) = path {
                let file = std::path::Path::new(&path);
                let name = file.file_stem().map(|s| s.to_string_lossy().into_owned());
                let identity = file.file_name().map(|s| s.to_string_lossy().into_owned());
                scan.register(pid, Identity::Executable(path), name, identity);
            } else {
                scan.issue(Issue::Unavailable);
                scan.register(pid, Identity::Process(pid), None, None);
            }
        }
        scan.add(
            token,
            Window {
                pid,
                title,
                bounds,
                state: Some(state),
                visible: Some(true),
                display,
                dpi: (dpi != 0).then_some(dpi),
            },
        );
    }
}

// The worker may be reused by Tauri. Restore its original DPI context on
// every return path so no setting leaks to other tasks.
struct DpiScope(DPI_AWARENESS_CONTEXT);
impl Drop for DpiScope {
    fn drop(&mut self) {
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}
fn dpi_scope() -> Result<DpiScope> {
    let previous =
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if previous.is_null() {
        return Err("Per-monitor coordinates unavailable");
    }
    Ok(DpiScope(previous))
}
impl Platform for Native {
    fn screens(&self) -> Result<Vec<Display>> {
        let _scope = dpi_scope()?;
        let mut scan = Scan::new(Access::Standard);
        displays(&mut scan);
        Ok(scan.report.displays)
    }
    fn name(&self) -> &'static str {
        "Windows"
    }
    fn prepare(&self) -> Result<Scan> {
        Ok(Scan::new(Access::Standard))
    }
    fn detect(&self, mut scan: Scan) -> Result<Report> {
        let _scope = dpi_scope()?;
        let monitors = displays(&mut scan);
        let mut handles = Vec::<HWND>::new();
        // Only the synchronous callback borrows this vector.
        if unsafe { EnumWindows(Some(collect_hwnd), &mut handles as *mut _ as isize) } == 0 {
            return Err("Window enumeration failed");
        }
        let mut seen = HashSet::new();
        for (i, hwnd) in handles.into_iter().enumerate() {
            if seen.insert(hwnd) {
                inspect(&mut scan, hwnd, &monitors, i, true)
            }
        }
        Ok(scan.finish())
    }
}

use std::{path::Path, thread, time::Duration};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
pub struct Desktop {
    _dpi: DpiScope,
    screens: Vec<Display>,
    monitors: HashMap<HMONITOR, usize>,
    handles: Vec<HWND>,
    inventory: Processes,
    refresh: std::cell::Cell<bool>,
}

// One worker-local inventory for reuse. A launch always gets a fresh
// process check and readiness probes never consult this initial inventory.
#[derive(Default)]
struct Processes(HashMap<String, Vec<u32>>);
impl Processes {
    fn matching(&self, key: &str) -> Result<Vec<u32>> {
        let file = Path::new(key)
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or(BLOCKED)?
            .to_ascii_lowercase();
        let mut found = vec![];
        let mut unknown = false;
        for &pid in self.0.get(&file).into_iter().flatten() {
            match executable(pid) {
                Some(path) if path == key && pid != std::process::id() => found.push(pid),
                Some(path) if path.eq_ignore_ascii_case(key) => unknown = true,
                None => unknown = true,
                _ => {}
            }
        }
        if unknown && found.is_empty() {
            return Err("Process identity inaccessible");
        }
        Ok(found)
    }
}
fn processes() -> Result<Processes> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE};
    let mut result = Processes::default();
    // The OS owns all process records. Copy only names and IDs before closing.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(CHANGED);
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            result
                .0
                .entry(text(&entry.szExeFile).to_ascii_lowercase())
                .or_default()
                .push(entry.th32ProcessID);
            more = Process32NextW(snapshot, &mut entry);
        }
        let complete = GetLastError() == ERROR_NO_MORE_FILES;
        CloseHandle(snapshot);
        if !complete {
            return Err("Process identity inaccessible");
        }
    }
    Ok(result)
}

fn handles() -> Result<Vec<HWND>> {
    let mut result = Vec::new();
    // The callback completes while result is borrowed.
    if unsafe { EnumWindows(Some(collect_hwnd), &mut result as *mut _ as isize) } == 0 {
        return Err(CHANGED);
    }
    Ok(result)
}

impl Desktop {
    fn read(&self, h: HWND, pids: &[u32], expected: Option<&str>) -> Option<Live> {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        if !pids.contains(&pid) {
            return None;
        }
        let mut scan = Scan::new(Access::Standard);
        inspect(&mut scan, h, &self.monitors, 0, false);
        let mut app = scan.report.apps.pop()?;
        let w = app.windows.pop()?;
        (w.pid == pid
            && app
                .locator
                .as_deref()
                .is_some_and(|path| expected.is_none_or(|k| k == path)))
        .then_some(Live {
            window: w,
            handle: h,
        })
    }
}

// HWND alone is reusable. Bind it to the owning thread and process creation.
#[derive(Clone, PartialEq)]
pub struct Ticket(usize, u32, u64);
impl Operations for Desktop {
    fn ticket(&self, l: &Live) -> Option<Ticket> {
        use windows_sys::Win32::Foundation::FILETIME;
        unsafe {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(l.handle, &mut pid);
            if thread == 0 || pid != l.window.pid {
                return None;
            }
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return None;
            }
            let mut times = [FILETIME::default(); 4];
            let [a, b, c, d] = &mut times;
            let ok = GetProcessTimes(p, a, b, c, d);
            CloseHandle(p);
            (ok != 0).then_some(Ticket(
                l.handle as usize,
                thread,
                (u64::from(a.dwHighDateTime) << 32) | u64::from(a.dwLowDateTime),
            ))
        }
    }
    fn observe(&self, key: &str, l: &Live) -> Result<Window> {
        Ok(self
            .read(l.handle, &[l.window.pid], Some(key))
            .ok_or(CHANGED)?
            .window)
    }
    fn eligible(&self, l: &Live) -> bool {
        let h = l.handle;
        let mut cloak = 0u32;
        unsafe {
            let style = GetWindowLongW(h, GWL_STYLE) as u32;
            style & (WS_DISABLED | WS_POPUP) == 0
                && style & WS_CAPTION == WS_CAPTION
                && GetWindow(h, GW_OWNER).is_null()
                && style & WS_MINIMIZEBOX != 0
                && GetWindowLongW(h, GWL_EXSTYLE) as u32
                    & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST)
                    == 0
                && DwmGetWindowAttribute(
                    h,
                    DWMWA_CLOAKED as u32,
                    (&mut cloak as *mut u32).cast(),
                    4,
                ) >= 0
                && cloak == 0
        }
    }
    fn others(&self, stop: &dyn Fn() -> bool) -> Vec<String> {
        let mut scan = Scan::new(Access::Standard);
        for (i, &h) in self.handles.iter().enumerate() {
            if stop() {
                break;
            }
            inspect(&mut scan, h, &self.monitors, i, false);
        }
        scan.report
            .apps
            .into_iter()
            .filter_map(|a| a.locator)
            .collect()
    }

    fn refresh_inventory(&self) {
        self.refresh.set(true)
    }
    fn fixture_owner(&self, pid: u32, path: &str) -> bool {
        executable(pid).as_deref() == Some(path)
    }
    fn start(mut scan: Scan) -> Result<Self> {
        let dpi = dpi_scope()?;
        let monitors = displays(&mut scan);
        Ok(Self {
            _dpi: dpi,
            screens: scan.report.displays,
            monitors,
            handles: handles()?,
            inventory: processes()?,
            refresh: false.into(),
        })
    }
    fn displays(&self) -> &[Display] {
        &self.screens
    }
    fn running(&self, key: &str) -> Result<Vec<u32>> {
        if self.refresh.get() {
            return processes()?.matching(key);
        }
        self.inventory.matching(key)
    }
    fn windows(&self, pids: &[u32]) -> Result<Vec<Live>> {
        let fresh;
        let list = if self.refresh.get() {
            fresh = handles()?;
            &fresh
        } else {
            &self.handles
        };
        let windows: Vec<_> = list
            .iter()
            .filter_map(|&h| self.read(h, pids, None))
            .collect();
        if !windows.is_empty() {
            self.refresh.set(false)
        }
        Ok(windows)
    }
    fn launch(&self, key: &str, fixture: Option<&str>, stop: &dyn Fn() -> bool) -> Result<()> {
        let _image = gui_image(key, fixture)?;
        if !processes()?.matching(key)?.is_empty() {
            return Err(CHANGED);
        }
        create_process(key, &[], stop)?;
        self.refresh.set(true);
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
        let h = live.handle;
        let pid = live.window.pid;
        let current = || {
            if stop() {
                return Err(CANCELLED);
            }
            let w = self.read(h, &[pid], Some(key)).ok_or(CHANGED)?.window;

            Ok(w)
        };
        let w = current()?;
        if w.bounds != live.window.bounds || w.state != live.window.state {
            return Err(CHANGED);
        }
        if reached(&w, bounds, state) {
            return Ok(());
        }
        // Queue work on the owner thread. Never attach input queues or wait on a
        // foreign event loop. Re-read before each further operation.
        let wait = |b, s: &Option<State>| {
            for _ in 0..20 {
                thread::sleep(Duration::from_millis(30));
                if reached(&current()?, b, s) {
                    return Ok(());
                }
            }
            Err(FAILED)
        };
        if state == &Some(State::Minimized) {
            unsafe { ShowWindowAsync(h, SW_SHOWMINNOACTIVE) };
            return wait(None, state);
        }
        if w.state != Some(State::Normal) {
            unsafe { ShowWindowAsync(h, SW_SHOWNOACTIVATE) };
            wait(None, &Some(State::Normal))?;
        }
        if let Some(b) = bounds {
            let now = current()?;
            if now.bounds.is_none_or(|a| !close(a, b)) {
                let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
                if unsafe {
                    SetWindowPos(
                        h,
                        null_mut(),
                        b.x.round() as i32,
                        b.y.round() as i32,
                        b.width.round() as i32,
                        b.height.round() as i32,
                        flags,
                    )
                } == 0
                {
                    return Err(FAILED);
                }
                wait(Some(b), &Some(State::Normal))?;
            }
        }
        if state == &Some(State::Maximized) {
            current()?;
            unsafe { ShowWindowAsync(h, SW_SHOWMAXIMIZED) };
        }
        wait(bounds, state)
    }
}

fn gui_image(key: &str, fixture: Option<&str>) -> Result<std::fs::File> {
    let path = Path::new(key);
    if let Some(test) = fixture {
        if key != test {
            return Err(BLOCKED);
        }
    } else if !["ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
        .any(|root| path.starts_with(root))
    {
        return Err(BLOCKED);
    }
    let canonical = path.canonicalize().map_err(|_| BLOCKED)?;
    if canonical.to_str() != Some(&format!(r"\\?\{key}")) || !canonical.is_file() {
        return Err(BLOCKED);
    }
    // Only GUI PE images. Never use file associations or a command interpreter.
    use std::io::{Read, Seek, SeekFrom};
    use std::os::windows::fs::OpenOptionsExt;
    // Keep the verified image open without write/delete sharing through CreateProcess.
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .map_err(|_| BLOCKED)?;
    let mut dos = [0; 64];
    file.read_exact(&mut dos).map_err(|_| BLOCKED)?;
    let mut pe = [0; 94];
    file.seek(SeekFrom::Start(
        u32::from_le_bytes(dos[60..].try_into().unwrap()) as u64,
    ))
    .map_err(|_| BLOCKED)?;
    file.read_exact(&mut pe).map_err(|_| BLOCKED)?;
    if &dos[..2] != b"MZ" || &pe[..4] != b"PE\0\0" || pe[92..] != [2, 0] || pe[23] & 32 != 0 {
        return Err(BLOCKED);
    }
    Ok(file)
}
pub fn fixed_drive(path: &str) -> bool {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    let root: Vec<_> = path.encode_utf16().take(3).chain([0]).collect();
    root.len() == 4 && unsafe { GetDriveTypeW(root.as_ptr()) == 3 }
}

// Resolve the registered Microsoft package, never PATH or a user-writable alias.
fn terminal() -> Result<std::path::PathBuf> {
    use windows_sys::Win32::Storage::Packaging::Appx::{
        GetPackagePathByFullName, GetPackagesByPackageFamily,
    };
    let family = windows_sys::core::w!("Microsoft.WindowsTerminal_8wekyb3d8bbwe");
    let mut buffer = vec![0u16; 4096];
    let mut names = [null_mut(); 8];
    let mut count = 8;
    let mut size = 4096;
    let mut paths = vec![];
    unsafe {
        if GetPackagesByPackageFamily(
            family,
            &mut count,
            names.as_mut_ptr(),
            &mut size,
            buffer.as_mut_ptr(),
        ) != 0
        {
            return Err(BLOCKED);
        }
        for name in &names[..count as usize] {
            let mut path = vec![0u16; 1024];
            let mut len = 1024;
            if GetPackagePathByFullName(*name, &mut len, path.as_mut_ptr()) == 0 {
                let exe = Path::new(&text(&path)).join("WindowsTerminal.exe");
                if exe.is_file() {
                    paths.push(exe)
                }
            }
        }
    }
    if paths.len() != 1 {
        return Err("Install Microsoft Windows Terminal");
    }
    Ok(paths.remove(0))
}
pub fn open_resource(
    r: &crate::resources::Resource,
    fixture: Option<&str>,
    stop: &dyn Fn() -> bool,
) -> Result<&'static str> {
    use crate::resources::Kind::*;

    let t = &r.target;
    if stop() {
        return Err(CANCELLED);
    }
    if matches!(r.kind, Website | Folder) {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        let value = if r.kind == Website {
            url::Url::parse(t).map_err(|_| BLOCKED)?.to_string()
        } else {
            t.clone()
        };
        let wide: Vec<_> = value.encode_utf16().chain([0]).collect();
        let verb = if r.kind == Folder {
            windows_sys::core::w!("explore")
        } else {
            windows_sys::core::w!("open")
        };
        if unsafe { ShellExecuteW(null_mut(), verb, wide.as_ptr(), null(), null(), 1) } as isize
            <= 32
        {
            return Err(BLOCKED);
        }
        return Ok("Open requested");
    }
    let image;
    let key;
    let mut args = Vec::new();
    let _lock;
    if r.kind == Terminal {
        image = terminal()?;
        key = image.to_str().ok_or(BLOCKED)?;
        args.extend(["-d", t.as_str()]);
    } else if r.kind == File && !r.code {
        let mut dir = [0u16; 260];
        let len = unsafe {
            windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
                dir.as_mut_ptr(),
                260,
            )
        };
        if len == 0 || len >= 260 {
            return Err(BLOCKED);
        }
        image = Path::new(&text(&dir)).join("notepad.exe");
        key = image.to_str().ok_or(BLOCKED)?;
        args.push(t);
    } else {
        image = Path::new(&std::env::var_os("ProgramFiles").ok_or(BLOCKED)?)
            .join(r"Microsoft VS Code\Code.exe");
        key = if r.kind == Application {
            t.as_str()
        } else {
            image.to_str().ok_or(BLOCKED)?
        };
        _lock = gui_image(key, fixture)?;

        if r.kind == Application && r.directory.is_empty() && !r.new_window {
            if !processes()?.matching(key)?.is_empty() {
                return Ok("Already running");
            }
        } else {
            if !is_code(key) {
                return Err(BLOCKED);
            }
            if r.new_window {
                args.push("--new-window");
            }
            if r.kind != Application {
                args.push(t);
            } else if !r.directory.is_empty() {
                args.push(&r.directory);
            }
        }
    }
    if stop() {
        return Err(CANCELLED);
    }
    create_process(key, &args, stop)?;
    Ok(if r.kind == Application {
        "Launched"
    } else {
        "Open requested"
    })
}

// Only fixed switches and previously validated absolute local paths reach here.
// Win32 requires a mutable buffer. Escape trailing separators before the
// closing quote (notably drive roots). Embedded quotes are never accepted.
fn create_process(key: &str, args: &[&str], stop: &dyn Fn() -> bool) -> Result<()> {
    let mut line = if args.is_empty() {
        None
    } else {
        let mut value = String::new();
        for part in std::iter::once(key).chain(args.iter().copied()) {
            if part.contains(['"', '\0']) {
                return Err(BLOCKED);
            }
            if !value.is_empty() {
                value.push(' ')
            }
            value.push('"');
            value.push_str(part);
            value.extend(part.chars().rev().take_while(|c| *c == '\\'));
            value.push('"');
        }
        Some(value.encode_utf16().chain([0]).collect::<Vec<_>>())
    };
    let image: Vec<_> = key.encode_utf16().chain([0]).collect();
    let mut process = PROCESS_INFORMATION::default();
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        dwFlags: STARTF_USESHOWWINDOW,
        wShowWindow: SW_SHOWNOACTIVATE as u16,
        ..Default::default()
    };
    if stop() {
        return Err(CANCELLED);
    }
    // A fixed application name, no shell or inherited handles.
    unsafe {
        if CreateProcessW(
            image.as_ptr(),
            line.as_mut().map_or(null_mut(), |v| v.as_mut_ptr()),
            null(),
            null(),
            0,
            0,
            null(),
            null(),
            &startup,
            &mut process,
        ) == 0
        {
            return Err(BLOCKED);
        }
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    Ok(())
}

#[cfg(test)]
impl Ticket {
    pub(super) fn synthetic(n: usize) -> Self {
        Self(n, 0, 0)
    }
}
