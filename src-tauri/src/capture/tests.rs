use super::*;
use crate::{
    database::initialize,
    platform::{Display, Identity, Scan, Window},
};
use std::path::Path;
pub(super) fn fixture(n: usize) -> Report {
    let mut scan = Scan::new(Access::Standard);
    for x in [0., -1600.] {
        let bounds = Rect {
            x,
            y: -100.,
            width: 1600.,
            height: 900.,
        };
        scan.report.displays.push(Display {
            hint: None,
            id: Some("temporary".into()),
            bounds,
            primary: x == 0.,
            work: Some(bounds),
            scale: Some(if x == 0. { 1. } else { 2. }),
        });
    }
    for pid in [700001, 700002] {
        scan.register(
            pid,
            Identity::Executable("private/Editor.exe".into()),
            Some("Editor".into()),
            Some("Editor.exe".into()),
        );
    }
    scan.register(
        700003,
        Identity::Process(700003),
        Some("Other".into()),
        None,
    );
    for i in 0..n {
        scan.add(
            i,
            Window {
                pid: 700001 + (i % 2) as u32,
                title: Some("SECRET".into()),
                bounds: (i != 1).then_some(scan.report.displays[1].bounds),
                dpi: Some(192),
                display: None,
                visible: Some(true),
                state: Some(if i == 1 {
                    State::Minimized
                } else {
                    State::Normal
                }),
            },
        );
    }
    scan.finish()
}
fn pick(windows: Vec<usize>) -> Selection {
    Selection { app: 0, windows }
}
fn new() -> Target {
    Target::New("Design".into())
}
#[test]
fn upgrade_select_reopen_replace_copy_and_cascade() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test");
    let old = Connection::open(&path).unwrap();
    old.execute_batch(include_str!("../../migrations/001.sql"))
        .unwrap();
    old.execute_batch(include_str!("../../migrations/002.sql"))
        .unwrap();
    old.execute_batch("INSERT INTO preferences VALUES('theme','Dark');INSERT INTO workspaces VALUES('aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa','Old','old','','Music','Rose',1,2,3);PRAGMA user_version=2;").unwrap();
    drop(old);
    let mut db = initialize(&path).unwrap();
    let state = workspace::load(&db).unwrap();
    assert_eq!(state.prefs.theme, "Dark");
    assert!(state.items[0].layout.is_none());
    let id = state.items[0].id;
    let r = fixture(4);
    assert!(!serde_json::to_string(&r).unwrap().contains("private"));
    let mut session = Session::new(r).unwrap();
    let token = session.token;
    let item = session
        .save(
            &mut db,
            token,
            &[pick(vec![0, 1, 2])],
            Target::Existing { id, replace: None },
        )
        .unwrap();
    assert!(session
        .save(&mut db, token, &[pick(vec![0])], new())
        .is_err());
    let summary = item.layout.unwrap();
    assert_eq!((summary.apps, summary.windows), (1, 3));
    drop(db);
    let mut db = initialize(&path).unwrap();
    let layout = load(&db, summary.id).unwrap();
    let body = serde_json::to_string(&layout).unwrap();
    for value in ["SECRET", "pid", "title", "private", "Other", "temporary"] {
        assert!(!body.contains(value))
    }
    let paths: String = db
        .query_row("SELECT locators FROM layouts", [], |r| r.get(0))
        .unwrap();
    assert!(paths.contains("private/Editor.exe"));
    let w = &layout.apps[0].windows;
    assert_eq!(w[0].instance, w[2].instance);
    assert_ne!(w[0].instance, w[1].instance);
    assert_ne!(w[0].id, w[2].id);
    assert_eq!(w[1].state, Some(State::Minimized));
    assert!(w[1].bounds.is_none());
    assert_eq!(layout.displays[1].scale, Some(2.));
    assert_eq!(w[0].bounds.unwrap().x, -1600.);
    assert_eq!(w[0].display, Some(layout.displays[1].id));
    let resources = vec![crate::resources::Resource {
        kind: crate::resources::Kind::Website,
        target: "https://example.org/docs".into(),
        name: "Docs".into(),
        delay: 1,
        skip: false,
        enabled: true,
        directory: String::new(),
        code: false,
        new_window: false,
    }];
    let item = crate::resources::save(&mut db, id, &resources).unwrap();
    assert_eq!(item.layout.as_ref().unwrap().id, summary.id);
    let copy = workspace::apply(&mut db, Change::Duplicate { id })
        .unwrap()
        .unwrap();
    let copied = copy.layout.unwrap().id;
    assert_ne!(summary.id, copied);
    let mut session = Session::new(fixture(3)).unwrap();
    let target = || Target::Existing {
        id,
        replace: Some(summary.id),
    };
    let token = session.token;
    db.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON layouts BEGIN SELECT raise(ABORT,'fail'); END;",
    )
    .unwrap();
    assert!(session
        .save(&mut db, token, &[pick(vec![0])], target())
        .is_err());
    assert!(session
        .save(&mut db, token, &[pick(vec![0])], new())
        .is_err());
    assert_eq!(workspace::load(&db).unwrap().items.len(), 2);
    assert_eq!(
        workspace::existing(&db, id).unwrap().modified,
        item.modified
    );
    assert!(load(&db, summary.id).is_ok());
    db.execute_batch("DROP TRIGGER fail").unwrap();
    let updated = session
        .save(&mut db, token, &[pick(vec![0])], target())
        .unwrap();
    assert!(updated.modified > item.modified);
    assert!(load(&db, summary.id).is_err());
    let mut stale = Session::new(fixture(1)).unwrap();
    assert!(stale
        .save(&mut db, stale.token, &[pick(vec![0])], target())
        .is_err());
    assert!(clear(&mut db, id, updated.layout.unwrap().id)
        .unwrap()
        .layout
        .is_none());
    assert_eq!(load(&db, copied).unwrap().apps[0].windows.len(), 3);
    assert_eq!(crate::resources::read(&db, id).unwrap(), resources);
    assert_eq!(crate::resources::read(&db, copy.id).unwrap(), resources);
    workspace::apply(&mut db, Change::Delete { id: copy.id }).unwrap();
    assert!(load(&db, copied).is_err());
}
#[test]
fn bad_selections_and_expiry() {
    let mut db = initialize(Path::new(":memory:")).unwrap();
    let mut s = Session::new(fixture(1)).unwrap();
    for selection in [
        vec![],
        vec![pick(vec![])],
        vec![pick(vec![0, 0])],
        vec![pick(vec![2])],
        vec![pick(vec![0]), pick(vec![0])],
        vec![Selection {
            app: 99,
            windows: vec![],
        }],
    ] {
        assert!(s.save(&mut db, s.token, &selection, new()).is_err());
    }
    assert!(
        serde_json::from_str::<Selection>(r#"{"app":0,"windows":[0],"path":"unexpected"}"#)
            .is_err()
    );
    assert!(s
        .save(&mut db, Uuid::new_v4(), &[pick(vec![0])], new())
        .is_err());
    s.started -= Duration::from_secs(301);
    assert!(s.save(&mut db, s.token, &[pick(vec![0])], new()).is_err());
    assert!(workspace::load(&db).unwrap().items.is_empty());
}
#[test]
fn partial_full_and_ambiguous() {
    let mut report = fixture(2);
    report.apps[0].locator = None;
    let mut s = Session::new(report).unwrap();
    let selection = [
        pick(vec![0, 1]),
        Selection {
            app: 1,
            windows: vec![],
        },
    ];
    assert!(matches!(
        s.project(&selection).unwrap().0.apps[0].kind,
        Kind::Ambiguous
    ));
    s.report.access = Access::Limited;
    s.report.issues.insert(Issue::Timeout);
    s.report.apps[0].identity = Some("org.example.Editor".into());
    let (l, p) = s.project(&selection).unwrap();
    assert!(p.is_empty() && l.units == "pt" && l.issues.contains(&Issue::Timeout));
    assert!(matches!(l.apps[0].kind, Kind::Bundle));
    assert!(matches!(l.apps[1].kind, Kind::Unavailable));
}
#[test]
fn capture_scale() {
    let mut db = initialize(Path::new(":memory:")).unwrap();
    for n in [10, 50, 100, 500] {
        let s = Session::new(fixture(n)).unwrap();
        let selection = [pick((0..n).collect())];
        let mut samples = vec![];
        for i in 0..11 {
            let start = Instant::now();
            let (l, p) = s.project(&selection).unwrap();
            let projected = Instant::now();
            let body = serde_json::to_string(&l).unwrap();
            let paths = serde_json::to_string(&p).unwrap();
            let serialized = Instant::now();
            let w = s
                .write(
                    &mut db,
                    Target::New(format!("{n}-{i}")),
                    1,
                    n,
                    &body,
                    &paths,
                )
                .unwrap();
            let written = Instant::now();
            let loaded = load(&db, w.layout.unwrap().id).unwrap();
            samples.push([
                projected - start,
                serialized - projected,
                written - serialized,
                written.elapsed(),
            ]);
            assert_eq!(loaded.apps[0].windows.len(), n);
        }
        for k in 0..4 {
            samples.sort_by_key(|row| row[k]);
            println!("{n} windows stage {k} {:?}", samples[5][k])
        }
    }
    let s = Session::new(fixture(10)).unwrap();
    for i in 44..1000 {
        s.write_fixture(&mut db, i);
    }
    let start = Instant::now();
    assert_eq!(workspace::load(&db).unwrap().items.len(), 1000);
    println!("1000 summaries {:?}", start.elapsed());
}
impl Session {
    fn write_fixture(&self, db: &mut Connection, i: usize) {
        let (l, p) = self.project(&[pick((0..10).collect())]).unwrap();
        self.write(
            db,
            Target::New(i.to_string()),
            1,
            10,
            &serde_json::to_string(&l).unwrap(),
            &serde_json::to_string(&p).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn capture_into_new_workspace_is_atomic_and_single_use() {
    let mut db = initialize(Path::new(":memory:")).unwrap();
    let mut session = Session::new(fixture(2)).unwrap();
    let token = session.token;
    let all = [
        pick(vec![0, 1]),
        Selection {
            app: 1,
            windows: vec![],
        },
    ];
    assert!(session
        .save(&mut db, token, &all, Target::New(" ".into()))
        .is_err());
    let item = session.save(&mut db, token, &all, new()).unwrap();
    let summary = item.layout.unwrap();
    assert_eq!((summary.apps, summary.windows), (2, 2));
    let saved = load(&db, summary.id).unwrap();
    assert_eq!(saved.apps.len(), 2);
    assert!(saved.apps[1].windows.is_empty());
    assert!(session
        .save(&mut db, token, &all, Target::New("Replay".into()))
        .is_err());
    let mut conflict = Session::new(fixture(2)).unwrap();
    assert!(conflict.save(&mut db, conflict.token, &all, new()).is_err());
    assert_eq!(workspace::load(&db).unwrap().items.len(), 1);
}

#[test]
fn saved_desktop_survives_undocking_and_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop");
    let mut db = initialize(&path).unwrap();
    let mut report = fixture(1);
    for (i, d) in report.displays.iter_mut().enumerate() {
        d.hint = Some(crate::platform::fingerprint(&i.to_string()));
    }
    let mut displays = report.displays.clone();
    let mut session = Session::new(report).unwrap();
    let key = session
        .save(&mut db, session.token, &[pick(vec![0])], new())
        .unwrap()
        .layout
        .unwrap()
        .id;
    drop(db);
    let db = initialize(&path).unwrap();
    let layout = load(&db, key).unwrap();
    let w = &layout.apps[0].windows[0];
    assert_eq!(w.bounds, Some(displays[1].bounds));
    let fallback = monitors::Plan::new(&layout, key, &displays[..1], None).unwrap();
    assert_eq!(fallback.target(w), Ok(Some(displays[0].bounds)));
    let again = load(&db, key).unwrap();
    displays.reverse();
    let original = monitors::Plan::new(&again, key, &displays, None).unwrap();
    assert_eq!(original.target(&again.apps[0].windows[0]), Ok(w.bounds));
    assert_eq!(again.displays[1].hint, displays[0].hint);
}

#[test]
fn edit_preserves_private_fields_and_rejects_stale_or_invalid_patches() {
    use super::editor::{save_for, Edit};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("editor.sqlite");
    let mut db = initialize(&path).unwrap();
    let mut report = fixture(3);
    report.apps[0].locator = Some(r"C:\Apps\Editor.exe".into());
    report.displays[1].hint = Some("a".repeat(64));
    let mut session = Session::new(report).unwrap();
    let item = session
        .save(&mut db, session.token, &[pick(vec![0, 1, 2])], new())
        .unwrap();
    let header = item.layout.unwrap();
    let id = item.id;
    let key = header.id;
    db.execute("INSERT INTO resource_lists VALUES(?,?)",params![id.to_string(),r#"[{"kind":"Website","target":"https://example.invalid","directory":"","name":"Docs","enabled":true,"delay":0,"skip":false,"code":false,"new_window":false}]"#]).unwrap();
    let saved = load(&db, key).unwrap();
    let windows = &saved.apps[0].windows;
    let edit = || Edit {
        id: windows[0].id,
        display: saved.displays[0].id,
        x: 62.,
        y: -20.,
        width: 820.,
        height: 430.,
    };
    let save = |db: &mut Connection, changes, name| save_for(db, id, key, changes, name, "Windows");
    for changes in [
        vec![],
        vec![edit(), edit()],
        vec![Edit {
            id: Uuid::new_v4(),
            ..edit()
        }],
        vec![Edit {
            id: windows[1].id,
            ..edit()
        }],
        vec![Edit {
            display: Uuid::new_v4(),
            ..edit()
        }],
        vec![Edit {
            width: 40.,
            ..edit()
        }],
        vec![Edit {
            height: f64::NAN,
            ..edit()
        }],
        vec![Edit { x: -1., ..edit() }],
    ] {
        assert!(save(&mut db, changes, None).is_err());
    }
    let hostile = serde_json::json!({"id":windows[0].id,"display":saved.displays[0].id,"x":60,"y":0,"width":400,"height":200,"locator":"ignore"});
    assert!(serde_json::from_value::<Edit>(hostile).is_err());
    let copy = save(&mut db, vec![edit()], Some("Copy".into())).unwrap();
    assert_eq!(copy.resources, 1);
    assert_eq!(
        crate::resources::read(&db, copy.id).unwrap(),
        crate::resources::read(&db, id).unwrap()
    );
    assert_eq!(
        load(&db, key).unwrap().apps[0].windows[0].bounds,
        windows[0].bounds
    );
    db.execute_batch(
        "CREATE TEMP TRIGGER fail BEFORE INSERT ON layouts BEGIN SELECT RAISE(ABORT,'fail'); END;",
    )
    .unwrap();
    assert!(save(&mut db, vec![edit()], None).is_err());
    assert!(load(&db, key).is_ok());
    db.execute_batch("DROP TRIGGER fail").unwrap();
    let updated = save(&mut db, vec![edit()], None).unwrap();
    assert!(updated.modified > item.modified);
    assert_eq!(updated.resources, 1);
    assert_eq!(updated.layout.as_ref().unwrap().captured, header.captured);
    assert!(save(&mut db, vec![edit()], None).is_err());
    assert!(load(&db, key).is_err());
    drop(db);
    let db = initialize(&path).unwrap();
    for k in [updated.layout.unwrap().id, copy.layout.unwrap().id] {
        let (snapshot, _) = restore::read_for(&db, k, "Windows").unwrap();
        let mut displays = fixture(0).displays;
        let route = |revision_key| {
            let preview =
                monitors::details(load(&db, k).unwrap(), revision_key, displays.clone()).unwrap();
            let raw = serde_json::to_value(preview).unwrap();
            serde_json::from_value(
                serde_json::json!({"revision":raw["mapping"]["revision"],"choices":[null,0]}),
            )
            .unwrap()
        };
        assert!(snapshot.check_mapping(&route(key), &displays).is_err());
        let current = route(k);
        snapshot.check_mapping(&current, &displays).unwrap();
        let loaded = snapshot.layout;
        displays.pop();
        displays[0].work = Some(Rect {
            x: 80.,
            y: 20.,
            width: 1280.,
            height: 720.,
        });
        let edited = &loaded.apps[0].windows[0];
        let adapted = || {
            monitors::Plan::new(&loaded, k, &displays, None)
                .unwrap()
                .target(edited)
                .unwrap()
                .unwrap()
        };
        let expected = adapted();
        // Both saved displays are occupied. The right-hand source receives
        // the right 640-unit zone at x=720. Its offset scales by 640/1600.
        assert_eq!(
            expected,
            Rect {
                x: 745.,
                y: 84.,
                width: 328.,
                height: 344.
            }
        );
        for _ in 0..20 {
            assert_eq!(adapted(), expected);
        }
        let restored = fixture(0).displays;
        assert_eq!(
            monitors::Plan::new(&loaded, k, &restored, None)
                .unwrap()
                .target(edited),
            Ok(edited.bounds)
        );
        let w = &loaded.apps[0].windows[0];
        assert_eq!(w.instance, windows[0].instance);
        assert_eq!(w.dpi, windows[0].dpi);
        assert_eq!(w.bounds.unwrap().y, -20.);
        assert_eq!(w.display, Some(saved.displays[0].id));
        assert_eq!(loaded.displays[1].hint, saved.displays[1].hint);
        assert_eq!(loaded.apps[0].windows[2].bounds, windows[2].bounds);
    }
}
