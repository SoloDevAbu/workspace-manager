use super::*;
use crate::{database::initialize, schedule};
use archive::{Archive, Choice, Decision::*};
use std::{path::Path, process::Command};

fn db() -> Connection {
    initialize(Path::new(":memory:")).unwrap()
}
fn create(db: &mut Connection, name: &str) -> Uuid {
    workspace::apply(
        db,
        Change::Create {
            data: Draft {
                name: name.into(),
                description: String::new(),
                icon: "Code".into(),
                color: "Blue".into(),
                favorite: false,
            },
        },
    )
    .unwrap()
    .unwrap()
    .id
}
fn web(n: usize) -> Resource {
    Resource {
        kind: resources::Kind::Website,
        target: format!("https://example.invalid/{n}"),
        name: String::new(),
        directory: String::new(),
        code: false,
        new_window: false,
        enabled: true,
        delay: 0,
        skip: true,
    }
}
fn choice(decision: archive::Decision) -> Choice {
    Choice {
        decision,
        edits: Default::default(),
    }
}
fn report(n: usize) -> Report {
    let mut report = super::super::tests::fixture(n);
    for a in &mut report.apps {
        if a.locator.is_some() {
            a.locator = Some(r"C:\Program Files\Fixture\Editor.exe".into())
        }
    }
    report
}
fn enable(db: &mut Connection) {
    Options {
        recovery: true,
        minutes: 5,
        ..Default::default()
    }
    .save(db)
    .unwrap()
}

#[test]
fn history_dedup_pin_release_rollback_and_copy() {
    let mut db = db();
    let id = create(&mut db, "Desk");
    resources::save(&mut db, id, &[web(1)]).unwrap();
    point(&mut db, id, "Pinned".into()).unwrap();
    let key = list(&db, id).unwrap()[0].id;
    resources::save(&mut db, id, &[web(1)]).unwrap();
    resources::save(&mut db, id, &[web(2)]).unwrap();
    assert_eq!(list(&db, id).unwrap().len(), 2);
    let old = preview(&db, id, key).unwrap();
    resources::save(&mut db, id, &[web(3)]).unwrap();
    assert!(revert(&mut db, id, key, old.current, None).is_err());
    let current = preview(&db, id, key).unwrap().current;
    db.execute_batch("CREATE TRIGGER interrupted BEFORE INSERT ON resource_lists BEGIN SELECT RAISE(ABORT,'failure');END").unwrap();
    assert!(revert(&mut db, id, key, current.clone(), None).is_err());
    assert_eq!(resources::read(&db, id).unwrap(), [web(3)]);
    assert_eq!(list(&db, id).unwrap().len(), 3);
    db.execute_batch("DROP TRIGGER interrupted").unwrap();
    let copy = revert(&mut db, id, key, current.clone(), Some("Copy".into())).unwrap();
    assert_ne!(copy.id, id);
    assert_eq!(resources::read(&db, copy.id).unwrap(), [web(1)]);
    revert(&mut db, id, key, current, None).unwrap();
    let rows = list(&db, id).unwrap();
    assert_eq!(preview(&db, id, rows[0].id).unwrap().resources, [web(3)]);
    assert_eq!(resources::read(&db, id).unwrap(), [web(1)]);
    Options {
        count: 1,
        ..Default::default()
    }
    .save(&mut db)
    .unwrap();
    assert_eq!(list(&db, id).unwrap().len(), 2);
    release(&mut db, id, key).unwrap();
    assert_eq!(list(&db, id).unwrap().len(), 1);
}
#[test]
fn age_and_bytes_exempt_pins() {
    let mut db = db();
    let id = create(&mut db, "Desk");
    point(&mut db, id, "Baseline".into()).unwrap();
    for i in 0..3 {
        resources::save(&mut db, id, &[web(i)]).unwrap();
    }
    db.execute("UPDATE revisions SET stamp=1", []).unwrap();
    point(&mut db, id, "Current".into()).unwrap();
    assert_eq!(list(&db, id).unwrap().len(), 3);
    let large: Vec<_> = (0..500)
        .map(|i| Resource {
            target: format!("https://example.invalid/{}", "x".repeat(2300)),
            ..web(i)
        })
        .collect();
    resources::save(&mut db, id, &large).unwrap();
    resources::save(&mut db, id, &[web(9)]).unwrap();
    Options {
        mib: 1,
        ..Default::default()
    }
    .save(&mut db)
    .unwrap();
    assert_eq!(list(&db, id).unwrap().len(), 3);
    assert!(list(&db, id).unwrap()[0].bytes > MIB);
}
#[test]
fn process_exit_leaves_only_committed_checkpoint() {
    const KEY: &str = "WM_TEST_CRASH_DIRECTORY";
    if let Ok(dir) = std::env::var(KEY) {
        let mut db = initialize(&Path::new(&dir).join("interrupted.sqlite")).unwrap();
        enable(&mut db);
        let id = create(&mut db, "Original");
        recovery::remember(&db, id).unwrap();
        assert!(recovery::record(&db, recovery::project(report(4)).unwrap()).unwrap());
        let n = db.total_changes();
        assert!(!recovery::record(&db, recovery::project(report(4)).unwrap()).unwrap());
        assert_eq!(n, db.total_changes());
        db.execute_batch("BEGIN IMMEDIATE; DELETE FROM checkpoints;")
            .unwrap();
        std::process::exit(23);
    }
    let dir = tempfile::tempdir().unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .arg("process_exit_leaves_only_committed_checkpoint")
        .env(KEY, dir.path())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(23));
    let mut db = initialize(&dir.path().join("interrupted.sqlite")).unwrap();
    assert!(recovery::begin(&mut db).unwrap());
    let state = recovery::state(&db).unwrap();
    assert!(state.active.is_some());
    let key = state.pending.unwrap();
    let layout = recovery::preview(&db, key).unwrap();
    let raw = json(&layout).unwrap();
    assert!(!raw.contains("SECRET") && !raw.contains("700001") && !raw.contains("temporary"));
    let w = layout.apps[0].windows[1].id;
    assert!(recovery::recover(&mut db, key, vec![w, w], "Bad".into(), true).is_err());
    let recovered = recovery::recover(&mut db, key, vec![w], "Chosen".into(), true).unwrap();
    assert_eq!(recovered.layout.unwrap().windows, 1);
    assert!(recovery::state(&db).unwrap().pending.is_none());
    recovery::record(&db, recovery::project(report(3)).unwrap()).unwrap();
    recovery::clean(&mut db).unwrap();
    assert!(recovery::state(&db).unwrap().pending.is_some());
    assert!(!recovery::begin(&mut db).unwrap());
    Options::default().save(&mut db).unwrap();
    assert!(recovery::state(&db).unwrap().active.is_none());
}
#[test]
fn portable_rules_disabled_and_all_imports_atomic() {
    let mut source = db();
    let a = create(&mut source, "A");
    create(&mut source, "B");
    resources::save(&mut source, a, &[web(1)]).unwrap();
    let rule = schedule::Spec {
        trigger: schedule::Trigger::Startup,
        enabled: true,
        automatic: true,
        time: "09:00".into(),
        days: 31,
        date: String::new(),
        catchup: false,
    };
    schedule::save(&source, None, a, &rule, 0).unwrap();
    let bytes = archive::export(&source, None).unwrap();
    let mut dest = db();
    let apply = |d: &mut Connection, choices| {
        let file = Archive::parse(&bytes)?;
        let summary = file.summary(d)?;
        file.import(d, &summary, choices, true)
    };
    dest.execute_batch("CREATE TRIGGER interrupted BEFORE INSERT ON workspaces WHEN NEW.name='B' BEGIN SELECT RAISE(ABORT,'failure');END").unwrap();
    assert!(apply(&mut dest, vec![choice(Copy), choice(Copy)]).is_err());
    assert!(workspace::load(&dest).unwrap().items.is_empty());
    dest.execute_batch("DROP TRIGGER interrupted").unwrap();
    assert_eq!(
        apply(&mut dest, vec![choice(Copy), choice(Copy)]).unwrap(),
        2
    );
    let rules = schedule::load(&dest).unwrap();
    assert_eq!(rules.len(), 1);
    assert!(!rules[0].spec.enabled);
    assert_eq!(resources::read(&dest, rules[0].owner).unwrap(), [web(1)]);
    assert_eq!(
        apply(&mut dest, vec![choice(Replace), choice(Replace)]).unwrap(),
        2
    );
    assert_eq!(schedule::load(&dest).unwrap().len(), 1);
    assert_eq!(
        apply(&mut dest, vec![choice(Copy), choice(Skip)]).unwrap(),
        1
    );
    assert_eq!(workspace::load(&dest).unwrap().items.len(), 3);
}
fn mutate(bytes: &[u8], change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let mut env: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    let mut body: serde_json::Value = decode(env["payload"].as_str().unwrap()).unwrap();
    change(&mut body);
    let payload = json(&body).unwrap();
    env["sha256"] = fingerprint(&payload).into();
    env["payload"] = payload.into();
    json(&env).unwrap().into_bytes()
}
#[test]
fn resource_count_is_bounded_during_decoding() {
    let mut db = db();
    let id = create(&mut db, "Boundary");
    resources::save(&mut db, id, &[web(1)]).unwrap();
    let bytes = archive::export(&db, Some(vec![id])).unwrap();
    for count in [500, 501] {
        let file = mutate(&bytes, |body| {
            let list = &mut body["entries"][0]["version"]["resources"];
            *list = serde_json::Value::Array(vec![list[0].clone(); count]);
        });
        let env: serde_json::Value = serde_json::from_slice(&file).unwrap();
        // Check the decoder directly, before semantic validation or import.
        let decoded = serde_json::from_str::<Archive>(env["payload"].as_str().unwrap());
        assert_eq!(decoded.is_ok(), count == 500);
    }
    assert_eq!(resources::read(&db, id).unwrap(), [web(1)]);
}

#[test]
fn malformed_references_checksum_and_cross_platform_paths() {
    let mut db = db();
    let id = create(&mut db, "Desk");
    resources::save(&mut db, id, &[web(1)]).unwrap();
    let bytes = archive::export(&db, Some(vec![id])).unwrap();
    let stale = Archive::parse(&bytes).unwrap();
    let before = stale.summary(&db).unwrap();
    resources::save(&mut db, id, &[web(2)]).unwrap();
    assert!(stale
        .import(&mut db, &before, vec![choice(Replace)], false)
        .is_err());
    assert_eq!(resources::read(&db, id).unwrap(), [web(2)]);
    let mut bad: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    bad["version"] = 2.into();
    assert!(Archive::parse(json(&bad).unwrap().as_bytes()).is_err());
    bad["version"] = 1.into();
    bad["sha256"] = "invalid".into();
    assert!(Archive::parse(json(&bad).unwrap().as_bytes()).is_err());
    for input in [b"{}".as_slice(), &bytes[..30]] {
        assert!(Archive::parse(input).is_err())
    }
    let duplicate = mutate(&bytes, |b| {
        let e = b["entries"][0].clone();
        b["entries"].as_array_mut().unwrap().push(e)
    });
    assert!(Archive::parse(&duplicate).is_err());
    let malicious = mutate(&bytes, |b| {
        b["entries"][0]["version"]["resources"][0]["target"] = "javascript:alert(1)".into()
    });
    assert!(Archive::parse(&malicious).is_err());
    let foreign = mutate(&bytes, |b| {
        b["os"] = if cfg!(windows) { "macOS" } else { "Windows" }.into();
        let r = &mut b["entries"][0]["version"]["resources"][0];
        r["kind"] = "Folder".into();
        r["target"] = if cfg!(windows) {
            "/Users/Example"
        } else {
            r"C:\Example"
        }
        .into()
    });
    let file = Archive::parse(&foreign).unwrap();
    let preview = file.summary(&db).unwrap();
    assert!(file
        .import(&mut db, &preview, vec![choice(Copy)], false)
        .is_err());
    let mut c = choice(Copy);
    c.edits.insert("0".into(), None);
    Archive::parse(&foreign)
        .unwrap()
        .import(&mut db, &preview, vec![c], false)
        .unwrap();
}
#[test]
fn atomic_files_and_managed_retention() {
    let mut db = db();
    let id = create(&mut db, "Desk");
    let dir = tempfile::tempdir().unwrap();
    db.execute(
        "INSERT INTO preferences VALUES('backupFolder',?)",
        [dir.path().to_str().unwrap()],
    )
    .unwrap();
    Options {
        backups: true,
        copies: 1,
        ..Default::default()
    }
    .save(&mut db)
    .unwrap();
    let path = dir.path().join("manual.wmb");
    let bytes = archive::export(&db, None).unwrap();
    archive::write(&path, &bytes).unwrap();
    assert!(archive::write(&path, &bytes[..10]).is_err());
    for n in 0..2 {
        resources::save(&mut db, id, &[web(n)]).unwrap();
        let job = archive::Plan::prepare(&db)
            .unwrap()
            .unwrap()
            .encode()
            .unwrap()
            .unwrap();
        let job = job.publish().unwrap();
        job.register(&db).unwrap();
        assert!(archive::Plan::prepare(&db)
            .unwrap()
            .unwrap()
            .encode()
            .unwrap()
            .is_none());
    }
    assert!(archive::write(&path, &archive::export(&db, None).unwrap()).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let older = archive::expired(&db).unwrap();
    assert_eq!(older.len(), 1);
    older.into_iter().next().unwrap().remove().unwrap();
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}
#[test]
fn protection_scale() {
    for n in [10, 100, 500] {
        let mut samples = vec![];
        for _ in 0..5 {
            let mut db = db();
            let id = create(&mut db, "Desk");
            resources::save(&mut db, id, &(0..n).map(web).collect::<Vec<_>>()).unwrap();
            let start = Instant::now();
            point(&mut db, id, "Point".into()).unwrap();
            let created = start.elapsed().as_micros();
            let t = Instant::now();
            let rows = list(&db, id).unwrap();
            let metadata = t.elapsed().as_micros();
            let t = Instant::now();
            let bytes = archive::export(&db, None).unwrap();
            Archive::parse(&bytes).unwrap();
            let backup = t.elapsed().as_micros();
            let t = Instant::now();
            let key = rows[0].id;
            let digest = preview(&db, id, key).unwrap().current;
            revert(&mut db, id, key, digest, None).unwrap();
            let restore = t.elapsed().as_micros();
            let t = Instant::now();
            release(&mut db, id, key).unwrap();
            let cleanup = t.elapsed().as_micros();
            enable(&mut db);
            let input = report(n);
            let t = Instant::now();
            recovery::record(&db, recovery::project(input).unwrap()).unwrap();
            samples.push([
                created,
                metadata,
                cleanup,
                backup,
                restore,
                t.elapsed().as_micros(),
            ]);
        }
        let mut values = [0; 6];
        for i in 0..6 {
            samples.sort_by_key(|s| s[i]);
            values[i] = samples[2][i]
        }
        println!("protection {n} median us {values:?}");
    }
}

#[test]
#[ignore = "large archive profiling, run alone"]
fn large_archive() {
    let mut source = db();
    let items: Vec<_> = (0..500)
        .map(|i| Resource {
            target: format!("https://example.invalid/{i}/{}", "x".repeat(3900)),
            ..web(i)
        })
        .collect();
    let list = json(&items).unwrap();
    for n in 0..31 {
        let id = create(&mut source, &format!("Group {n}"));
        source
            .execute(
                "INSERT INTO resource_lists(owner,body) VALUES(?,?)",
                params![id.to_string(), list],
            )
            .unwrap();
    }
    let start = Instant::now();
    let data = archive::export(&source, None).unwrap();
    assert!((60 * MIB..=64 * MIB).contains(&data.len()));
    println!("encoded {} bytes in {:?}", data.len(), start.elapsed());
    let start = Instant::now();
    let file = Archive::parse(&data).unwrap();
    drop(data);
    drop(source);
    let mut dest = db();
    let summary = file.summary(&dest).unwrap();
    println!("parsed and summarized in {:?}", start.elapsed());
    let start = Instant::now();
    assert_eq!(
        file.import(
            &mut dest,
            &summary,
            (0..31).map(|_| choice(Copy)).collect(),
            true
        )
        .unwrap(),
        31
    );
    println!("committed in {:?}", start.elapsed());
    let id = workspace::load(&dest).unwrap().items[0].id;
    assert_eq!(resources::read(&dest, id).unwrap(), items);
}

#[test]
fn interrupted_publication_and_registration_keep_prior_files() {
    use std::{
        fs,
        io::{ErrorKind, Write},
    };
    let mut db = db();
    let id = create(&mut db, "Desk");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("local");
    fs::create_dir(&dir).unwrap();
    db.execute(
        "INSERT INTO preferences VALUES('backupFolder',?)",
        [dir.to_str().unwrap()],
    )
    .unwrap();
    Options {
        backups: true,
        copies: 1,
        ..Default::default()
    }
    .save(&mut db)
    .unwrap();
    let manual = dir.join("manual.wmb");
    let bytes = archive::export(&db, None).unwrap();
    archive::write(&manual, &bytes).unwrap();
    let failed = dir.join("partial.wmb");
    assert!(archive::publish_with(&failed, |file| {
        file.write_all(&bytes[..50])?;
        Err(ErrorKind::StorageFull.into())
    })
    .is_err());
    assert!(!failed.exists());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let prepare = |db: &Connection| archive::Plan::prepare(db).unwrap().unwrap().encode();
    let first = prepare(&db).unwrap().unwrap();
    let first = first.publish().unwrap();
    first.register(&db).unwrap();
    let key: String = db
        .query_row("SELECT id FROM local_backups", [], |r| r.get(0))
        .unwrap();
    let path = dir.join(format!("Workspace-{key}.wmb"));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    resources::save(&mut db, id, &[web(1)]).unwrap();
    let second = prepare(&db).unwrap().unwrap();
    let second = second.publish().unwrap();
    db.execute_batch(
        "CREATE TRIGGER stop BEFORE INSERT ON local_backups BEGIN SELECT RAISE(ABORT,'full'); END;",
    )
    .unwrap();
    assert!(second.register(&db).is_err());
    assert!(archive::expired(&db).unwrap().is_empty());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    db.execute_batch("DROP TRIGGER stop").unwrap();
    resources::save(&mut db, id, &[]).unwrap();
    fs::write(&path, b"unrelated").unwrap();
    // A matching manifest is insufficient if the newest file has changed.
    let repair = prepare(&db).unwrap().unwrap();
    let repair = repair.publish().unwrap();
    repair.register(&db).unwrap();
    let expired = || archive::expired(&db).unwrap().pop().unwrap();
    assert!(expired().remove().is_err());
    assert_eq!(fs::read(&path).unwrap(), b"unrelated");
    #[cfg(unix)]
    {
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&manual, &path).unwrap();
        assert!(expired().remove().is_err());
        assert!(path.is_symlink());
    }
    assert_eq!(fs::read(&manual).unwrap(), bytes);
    fs::rename(&dir, temp.path().join("unavailable")).unwrap();
    assert!(prepare(&db).is_err());
}
#[test]
fn sqlite_full_preserves_configuration_and_protected_point() {
    let mut db = db();
    let id = create(&mut db, "Desk");
    resources::save(&mut db, id, &[web(1)]).unwrap();
    point(&mut db, id, "Baseline".into()).unwrap();
    let key = list(&db, id).unwrap()[0].id;
    let pages: u32 = db.query_row("PRAGMA page_count", [], |r| r.get(0)).unwrap();
    db.query_row(&format!("PRAGMA max_page_count={pages}"), [], |r| {
        r.get::<_, u32>(0)
    })
    .unwrap();
    assert!(resources::save(&mut db, id, &(0..500).map(web).collect::<Vec<_>>()).is_err());
    assert_eq!(resources::read(&db, id).unwrap(), [web(1)]);
    assert_eq!(list(&db, id).unwrap()[0].id, key);
    assert_eq!(preview(&db, id, key).unwrap().resources, [web(1)]);
}
#[test]
fn checkpoint_stability_and_manual_review_preserve_schedules() {
    let mut db = db();
    enable(&mut db);
    let id = create(&mut db, "Desk");
    db.execute(
        "INSERT INTO automation(id,owner,spec,since) VALUES(?,?,'{}',42)",
        params![Uuid::new_v4().to_string(), id.to_string()],
    )
    .unwrap();
    let cutoff = || {
        db.query_row("SELECT since FROM automation", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    recovery::resolve(&db, false, false).unwrap();
    assert_eq!(cutoff(), 42);
    recovery::resolve(&db, false, true).unwrap();
    assert!(cutoff() > 42);
    for n in 0..100 {
        let count = 2 + n / 10;
        assert_eq!(
            recovery::record(&db, recovery::project(report(count)).unwrap()).unwrap(),
            n % 10 == 0
        );
    }
    for issue in [Issue::Timeout, Issue::Displays] {
        let mut partial = report(1);
        partial.issues.insert(issue);
        assert!(recovery::project(partial).is_err());
    }
    assert!(recovery::begin(&mut db).unwrap());
    let pending = recovery::state(&db).unwrap().pending.unwrap();
    assert_eq!(
        recovery::preview(&db, pending).unwrap().apps[0]
            .windows
            .len(),
        11
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM checkpoints", [], |r| r
            .get::<_, u32>(0))
            .unwrap(),
        1
    );
}
#[test]
fn import_cannot_shorten_existing_retention_or_expand_preview() {
    let mut dest = db();
    let id = create(&mut dest, "Local");
    point(&mut dest, id, "Base".into()).unwrap();
    let mut source = db();
    let foreign = create(&mut source, "Other");
    resources::save(&mut source, foreign, &[web(9)]).unwrap();
    Options {
        count: 1,
        days: 1,
        copies: 1,
        mib: 1,
        ..Default::default()
    }
    .save(&mut source)
    .unwrap();
    let file = Archive::parse(&archive::export(&source, None).unwrap()).unwrap();
    let summary = file.summary(&dest).unwrap();
    assert!(!json(&summary).unwrap().contains("example.invalid"));
    assert_eq!(file.resources(0).unwrap(), [web(9)]);
    assert!(file.resources(1).is_err());
    file.import(&mut dest, &summary, vec![choice(Copy)], true)
        .unwrap();
    assert!(Options::read(&dest).unwrap() == Options::default());
}

#[test]
fn canonical_stream_preserves_v1_bytes_and_escapes() {
    let mut source = db();
    let owner = create(&mut source, "Layout \"A\" 🗂");
    resources::save(&mut source, owner, &[web(1)]).unwrap();
    create(&mut source, "Second");
    for ids in [None, Some(vec![owner])] {
        let bytes = archive::export(&source, ids).unwrap();
        let data = Archive::parse(&bytes).unwrap();
        let mut canonical = serde_json::to_value(data).unwrap();
        canonical.sort_all_objects();
        let payload = json(&canonical).unwrap();
        let expected = format!(
            r#"{{"format":"workspace-manager","version":1,"sha256":"{}","payload":{}}}"#,
            fingerprint(&payload),
            json(&payload).unwrap()
        );
        assert_eq!(bytes, expected.into_bytes());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("roundtrip.wmb");
        archive::write(&path, &bytes).unwrap();
        assert!(archive::open(&path).is_ok());
    }
}
