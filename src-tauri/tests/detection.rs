use std::time::Instant;
use workspace_manager::platform::*;

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}
fn display(x: f64, scale: f64) -> Display {
    Display {
        hint: None,
        id: None,
        bounds: rect(x, 0., 1440., 900.),
        work: None,
        primary: x == 0.,
        scale: Some(scale),
    }
}
fn window(pid: u32) -> Window {
    Window {
        pid,
        title: None,
        bounds: Some(rect(-280., 10., 360., 500.)),
        state: None,
        visible: None,
        dpi: None,
        display: None,
    }
}
#[test]
fn groups_instances_without_using_titles_or_pids_as_identity() {
    let mut scan = Scan::new(Access::Standard);
    let pid = std::process::id() + 1;
    for p in [pid, pid + 1] {
        scan.register(
            p,
            Identity::Executable("one/editor.exe".into()),
            Some("Editor".into()),
            Some("editor.exe".into()),
        );
        scan.add(1, window(p));
        scan.add(
            1,
            Window {
                title: Some("changed".into()),
                ..window(p)
            },
        );
        scan.add(2, window(p));
    }
    scan.register(
        pid + 2,
        Identity::Executable("other/editor.exe".into()),
        Some("Editor".into()),
        None,
    );
    scan.register(
        std::process::id(),
        Identity::Process(std::process::id()),
        None,
        None,
    );
    let result = scan.finish();
    assert_eq!(result.apps.len(), 2);
    assert_eq!(result.apps[0].pids.len(), 2);
    assert_eq!(result.apps[0].windows.len(), 4);
    assert!(result.apps[0].windows.iter().all(|w| w.title.is_none()));
}

#[test]
fn filter_excludes_hidden_cloaked_helper_and_shell() {
    assert!(user_window(true, false, false, false));
    assert!(!user_window(false, false, false, false));
    assert!(!user_window(true, true, false, false));
    assert!(!user_window(true, false, true, false));
    assert!(!user_window(true, false, false, true));
}
#[test]
fn negative_desktop_and_retina_work_area_use_primary_top() {
    let mut scan = Scan::new(Access::Limited);
    scan.report.displays = vec![display(0., 2.), display(-1440., 1.)];
    let pid = std::process::id() + 1;
    scan.register(pid, Identity::Bundle("example".into()), None, None);
    scan.add(0, window(pid));
    scan.add(
        1,
        Window {
            bounds: Some(rect(-1., 2., 0., 3.)),
            ..window(pid)
        },
    );
    let report = scan.finish();
    assert_eq!(report.apps[0].windows[0].display, Some(1));
    assert_eq!(report.apps[0].windows[1].bounds, None);
    assert_eq!(report.apps[0].windows[1].display, None);
    assert_eq!(report.displays[0].scale, Some(2.));
    assert_eq!(
        rect(-1440., 900., 1440., 900.).from_appkit(900.),
        rect(-1440., -900., 1440., 900.)
    );
    assert_eq!(
        rect(0., 40., 1440., 835.).from_appkit(900.),
        rect(0., 25., 1440., 835.)
    );
}
#[test]
fn inaccessible_and_disappearing_apps_do_not_remove_other_windows() {
    let mut scan = Scan::new(Access::Limited);
    let pid = std::process::id() + 1;
    scan.register(pid, Identity::Process(pid), None, None);
    scan.add(1, window(pid + 1));
    scan.issue(Issue::Changed);
    scan.issue(Issue::Timeout);
    scan.add(2, window(pid));
    let r = scan.finish();
    assert_eq!(r.access, Access::Limited);
    assert_eq!(r.apps.len(), 1);
    assert!(r.apps[0].identity.is_none());
    assert_eq!(r.apps[0].windows.len(), 1);
    assert!(r.issues.contains(&Issue::Changed) && r.issues.contains(&Issue::Timeout));
    assert!(Scan::new(Access::Standard).finish().apps.is_empty());
}

#[test]
fn repeated_processing() {
    for size in [10, 50, 100, 500] {
        let start = Instant::now();
        for _ in 0..100 {
            let mut scan = Scan::new(Access::Standard);
            scan.report.displays = vec![display(0., 1.), display(-1440., 2.)];
            for i in 0..size {
                let pid = std::process::id() + 1 + (i / 5) as u32;
                scan.register(
                    pid,
                    Identity::Bundle(format!("test.{}", i / 10)),
                    Some("test".into()),
                    None,
                );
                if user_window(true, false, false, false) {
                    scan.add(i, window(pid))
                }
            }
            let report = scan.finish();
            assert_eq!(report.apps.len(), size / 10);
            assert_eq!(
                report.apps.iter().map(|a| a.windows.len()).sum::<usize>(),
                size
            );
        }
        let elapsed = start.elapsed();
        println!("{size} windows, 100 scans: {elapsed:?}");
        assert!(elapsed.as_secs() < 5);
    }
}
