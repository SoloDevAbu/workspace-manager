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
        (ok != 0).then(|| text(&buf))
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
            scan.report.displays.push(Display {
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

fn inspect(scan: &mut Scan, hwnd: HWND, displays: &HashMap<HMONITOR, usize>, token: usize) {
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
        let mut caption = [0; 1024];
        GetWindowTextW(hwnd, caption.as_mut_ptr(), caption.len() as i32);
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
                scan.register(
                    pid,
                    Identity::Executable(path.to_lowercase()),
                    name,
                    identity,
                );
            } else {
                scan.issue(Issue::Unavailable);
                scan.register(pid, Identity::Process(pid), None, None);
            }
        }
        scan.add(
            token,
            Window {
                pid,
                title: Some(text(&caption)),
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
impl Platform for Native {
    fn name(&self) -> &'static str {
        "Windows"
    }
    fn prepare(&self) -> Result<Scan> {
        Ok(Scan::new(Access::Standard))
    }
    fn detect(&self, mut scan: Scan) -> Result<Report> {
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.is_null() {
            return Err("Per-monitor coordinates unavailable");
        }
        let _scope = DpiScope(previous);
        let monitors = displays(&mut scan);
        let mut handles = Vec::<HWND>::new();
        // Only the synchronous callback borrows this vector.
        if unsafe { EnumWindows(Some(collect_hwnd), &mut handles as *mut _ as isize) } == 0 {
            return Err("Window enumeration failed");
        }
        let mut seen = HashSet::new();
        for (i, hwnd) in handles.into_iter().enumerate() {
            if seen.insert(hwnd) {
                inspect(&mut scan, hwnd, &monitors, i)
            }
        }
        Ok(scan.finish())
    }
}
