use std::{path::Path, time::Instant};
use workspace_manager::{
    database::initialize,
    resources::{Kind::*, *},
    workspace::{apply, load, Change::*, Draft},
};
fn make(kind: Kind, target: &str) -> Resource {
    Resource {
        kind,
        target: target.into(),
        directory: String::new(),
        enabled: true,
        delay: 0,
        skip: false,
        code: false,
        new_window: false,
        name: String::new(),
    }
}
fn create(db: &mut rusqlite::Connection) -> uuid::Uuid {
    apply(
        db,
        Create {
            data: Draft {
                name: "Studio".into(),
                description: String::new(),
                favorite: false,
                icon: "Code".into(),
                color: "Blue".into(),
            },
        },
    )
    .unwrap()
    .unwrap()
    .id
}
fn website(i: usize) -> Resource {
    make(Website, &format!("https://example.org/{i}"))
}
#[test]
fn configuration_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("legacy");
    let old = rusqlite::Connection::open(&p).unwrap();
    for sql in [
        include_str!("../migrations/001.sql"),
        include_str!("../migrations/002.sql"),
        include_str!("../migrations/003.sql"),
    ] {
        old.execute_batch(sql).unwrap()
    }
    old.execute_batch("PRAGMA user_version=3; INSERT INTO preferences VALUES('theme','Dark');")
        .unwrap();
    drop(old);
    let mut db = initialize(&p).unwrap();
    assert_eq!(load(&db).unwrap().prefs.theme, "Dark");
    let id = create(&mut db);
    let mut list = vec![website(1), website(2)];
    assert_eq!(save(&mut db, id, &list).unwrap().resources, 2);
    drop(db);
    let mut db = initialize(&p).unwrap();
    assert_eq!(read(&db, id).unwrap(), list);
    let copy = apply(&mut db, Duplicate { id }).unwrap().unwrap();
    assert_eq!(copy.resources, 2);
    list.reverse();
    list[0].name = "Docs".into();
    list[1].enabled = false;
    save(&mut db, id, &list).unwrap();
    assert!(save(&mut db, id, &[make(Website, "file:///tmp/test")]).is_err());
    assert_eq!(read(&db, id).unwrap(), list);
    assert_eq!(read(&db, copy.id).unwrap()[0], website(1));
    apply(&mut db, Delete { id }).unwrap();
    assert!(read(&db, id).unwrap().is_empty());
    assert_eq!(save(&mut db, copy.id, &[]).unwrap().resources, 0);
}
#[test]
fn reject_unsafe_input() {
    let mut db = initialize(Path::new(":memory:")).unwrap();
    let id = create(&mut db);
    for t in [
        "javascript:alert(1)",
        "data:text/plain,x",
        "https://user:pass@example.org",
        "ssh://host",
        "https://example.org\n",
        "http://host\" -foo",
        "file:///etc/passwd",
    ] {
        assert!(save(&mut db, id, &[make(Website, t)]).is_err())
    }
    for ext in [
        "bat", "exe", "com", "lnk", "url", "sh", "ps1", "command", "app", "scr", "js", "md.exe",
    ] {
        let p = std::env::temp_dir().join(format!("test.{ext}"));
        assert!(save(&mut db, id, &[make(File, p.to_str().unwrap())]).is_err())
    }
    let mut r = website(0);
    r.new_window = true;
    assert!(save(&mut db, id, &[r.clone()]).is_err());
    let mut json = serde_json::to_value(r).unwrap();
    json["args"] = serde_json::json!(["--eval"]);
    assert!(serde_json::from_value::<Resource>(json).is_err());
    assert!(save(&mut db, id, &[make(File, "../draft.txt")]).is_err());
}
#[test]
fn development_sequence() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let path = root.to_str().unwrap().trim_start_matches(r"\\?\");
    let note = Path::new(path).join("notes.md");
    let mut doc = make(File, note.to_str().unwrap());
    doc.code = true;
    let mut disabled = website(2);
    disabled.enabled = false;
    let mut missing = doc.clone();
    missing.skip = true;
    let mut project = make(Project, path);
    project.new_window = true;
    let list = [
        project,
        make(Terminal, path),
        website(1),
        disabled,
        website(1),
        missing,
        make(Folder, path),
    ];
    let items = plan(&list);
    assert_eq!(items.len(), 5);
    assert!(review(&items).review);
    let mut seen = vec![];
    let result = execute(&items, &|| false, |r| {
        seen.push(r.kind);
        if r.kind == Terminal {
            Err("unavailable")
        } else {
            Ok("Open requested")
        }
    });
    assert_eq!(seen, [Project, Terminal, Website, Folder]);
    assert_eq!(result.failed, 1);
    assert!(result.rows[3].contains("Skipped"));
    std::fs::write(&note, "fixture").unwrap();
    assert!(doc.available().is_ok());
    let moved = note.with_file_name("readme.md");
    std::fs::rename(note, &moved).unwrap();
    assert!(doc.available().is_err());
    doc.target = moved.to_str().unwrap().into();
    assert!(doc.available().is_ok());
    let mut delayed = website(1);
    delayed.delay = 2;
    let start = Instant::now();
    let out = execute(
        &[&delayed, &doc],
        &|| start.elapsed().as_millis() > 30,
        |_| panic!("cancelled"),
    );
    assert_eq!(out.failed, 1);
    assert!(out.rows[0].contains("Cancelled"));
}
#[test]
fn configuration_scale() {
    let mut db = initialize(Path::new(":memory:")).unwrap();
    let id = create(&mut db);
    for n in [10, 100, 500] {
        let list: Vec<_> = (0..n).map(website).collect();
        save(&mut db, id, &list).unwrap();
        let mut loads = vec![];
        let mut plans = vec![];
        for _ in 0..21 {
            let start = Instant::now();
            let items = read(&db, id).unwrap();
            loads.push(start.elapsed());
            let start = Instant::now();
            let steps = plan(&items);
            plans.push(start.elapsed());
            assert_eq!(steps.len(), n)
        }
        loads.sort();
        plans.sort();
        println!(
            "{n} resources load median {:?} max {:?}, plan median {:?} max {:?}",
            loads[10], loads[20], plans[10], plans[20]
        );
    }
}
