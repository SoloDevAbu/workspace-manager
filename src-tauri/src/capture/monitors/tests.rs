use super::*;
fn fixture(n: usize, count: usize) -> (Layout, Vec<Display>) {
    let mut displays = vec![];
    let mut windows = vec![];
    let mut now = vec![];
    for i in 0..n {
        let bounds = Rect {
            x: (i % 4) as f64 * 1600.,
            y: -900. * (i / 4) as f64,
            width: 1600.,
            height: 900.,
        };
        let hint = Some(fingerprint(&i.to_string()));
        let scale = Some(if i % 2 == 0 { 1. } else { 2. });
        displays.push(Screen {
            hint: hint.clone(),
            id: Uuid::new_v4(),
            bounds,
            work: Some(bounds),
            scale,
            primary: i == 0,
        });
        now.push(Display {
            hint,
            id: None,
            bounds,
            work: Some(bounds),
            scale,
            primary: i == 0,
        });
    }
    let instance = Uuid::new_v4();
    for i in 0..count {
        let d = &displays[i % n];
        windows.push(Placement {
            id: Uuid::new_v4(),
            display: Some(d.id),
            instance,
            bounds: Some(Rect {
                width: 800.,
                height: 450.,
                ..d.bounds
            }),
            state: Some(State::Normal),
            dpi: None,
            visible: None,
        });
    }
    (
        Layout {
            os: "macOS".into(),
            units: "pt".into(),
            issues: HashSet::new(),
            access: Access::Accessibility,
            displays,
            apps: vec![App {
                id: instance,
                name: None,
                kind: Kind::Bundle,
                identity: Some("org.test".into()),
                windows,
            }],
        },
        now,
    )
}
#[test]
fn reorder_dock_and_reconnect() {
    for n in [1, 2, 3, 4, 8] {
        let (l, mut d) = fixture(n, n);
        let original = serde_json::to_vec(&l).unwrap();
        let key = Uuid::new_v4();
        d.reverse();
        let mut laptop = d[0].clone();
        laptop.work = Some(Rect {
            x: -1366.,
            y: -744.,
            width: 1366.,
            height: 704.,
        });
        let single = [laptop];
        let fallback = Plan::new(&l, key, &single, None).unwrap();
        let repeat = Plan::new(&l, key, &single, None).unwrap();
        let restored = Plan::new(&l, key, &d, None).unwrap();
        let mut placed: Vec<Rect> = vec![];
        for (i, w) in l.apps[0].windows.iter().enumerate() {
            assert_eq!(restored.routes[i].to, n - 1 - i);
            assert_eq!(restored.target(w), Ok(w.bounds));
            let b = fallback.target(w).unwrap().unwrap();
            assert_eq!(repeat.target(w), Ok(Some(b)));
            assert!(placed.iter().all(|p| p.overlap(b) == 0.));
            placed.push(b);
        }
        assert_eq!(serde_json::to_vec(&l).unwrap(), original);
    }
}
#[test]
fn changed_primary_rotation_and_scaling() {
    let (l, mut d) = fixture(2, 2);
    d[1].primary = true;
    d[0].primary = false;
    d[0].bounds = Rect {
        x: 0.,
        y: -1920.,
        width: 1080.,
        height: 1920.,
    };
    d[0].scale = Some(2.);
    d[0].work = Some(Rect {
        x: 0.,
        y: -1880.,
        width: 1080.,
        height: 1800.,
    });
    d[1].bounds = l.displays[0].bounds;
    d[1].work = None;
    let p = Plan::new(&l, Uuid::nil(), &d, None).unwrap();
    assert_eq!(
        p.target(&l.apps[0].windows[0]),
        Ok(Some(Rect {
            x: 0.,
            y: -1880.,
            width: 540.,
            height: 900.
        }))
    );
    assert_eq!(
        p.target(&l.apps[0].windows[1]),
        Ok(l.apps[0].windows[0].bounds)
    );
}
#[test]
fn ambiguity_privacy_and_stale_routes() {
    let (mut l, mut d) = fixture(2, 2);
    d[1].hint = d[0].hint.clone();
    let k = Uuid::new_v4();
    let preview = details(
        serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap(),
        k,
        d.clone(),
    )
    .unwrap();
    assert_eq!(preview.mapping.routes[0].reason, "Ambiguous");
    assert!(!serde_json::to_string(&preview)
        .unwrap()
        .contains(d[0].hint.as_ref().unwrap()));
    let choice = |i| {
        Some(Overrides {
            revision: preview.mapping.revision.clone(),
            choices: vec![Some(i), None],
        })
    };
    let override_plan = Plan::new(&l, k, &d, choice(1)).unwrap();
    assert_eq!(override_plan.routes[0].to, 1);
    assert_eq!(override_plan.routes[1].to, 1);
    assert!(Plan::new(&l, k, &d, choice(2)).is_err());
    d.reverse();
    assert!(Plan::new(&l, k, &d, choice(1)).is_err());
    let mut guard = Guard::default();
    assert!(guard.check(&d, &|| Ok(d[..1].to_vec())).is_err());
    assert!(guard.check(&d, &|| panic!()).is_err());
    for s in &mut l.displays {
        s.hint = None
    }
    let bytes = serde_json::to_string(&l).unwrap();
    assert!(!bytes.contains("hint"));
    let old: Layout = serde_json::from_str(&bytes).unwrap();
    assert_eq!(Plan::new(&old, k, &d, None).unwrap().routes[0].to, 1);
}
#[test]
fn accessible_across_aspects() {
    for width in [320., 900., 1920., 5120.] {
        for height in [240., 720., 1440., 2560.] {
            let dest = Rect {
                x: -width,
                y: -height,
                width,
                height,
            };
            let from = Rect {
                x: -1600.,
                y: 20.,
                width: 1600.,
                height: 880.,
            };
            for i in -100..101 {
                let x = f64::from(i) * 53.;
                let b = geometry::fit(
                    Rect {
                        x,
                        y: -x,
                        width: x.abs() + 0.5,
                        height: 203.,
                    },
                    from,
                    dest,
                );
                assert!(
                    b.valid().is_some()
                        && b.x >= dest.x
                        && b.y >= dest.y
                        && b.x + b.width <= 0.
                        && b.y + b.height <= 0.
                );
            }
        }
    }
}
#[test]
fn adaptive_scale() {
    for n in [10, 50, 100, 500] {
        let (l, d) = fixture(8, n);
        let mut times = vec![];
        for _ in 0..21 {
            let start = Instant::now();
            let p = Plan::new(&l, Uuid::nil(), &d[..3], None).unwrap();
            for w in &l.apps[0].windows {
                std::hint::black_box(p.target(w).unwrap());
            }
            times.push(start.elapsed());
        }
        times.sort();
        println!(
            "8 to 3, {n} windows median {:?} max {:?}",
            times[10], times[20]
        );
    }
}

#[test]
fn transient_work_edge_keeps_equivalent_frames_but_respects_exclusions() {
    let (l, mut now) = fixture(1, 1);
    let w = &l.apps[0].windows[0];
    now[0].work = Some(Rect {
        height: 896.,
        ..now[0].bounds
    });
    let target = |d: &[Display]| {
        Plan::new(&l, Uuid::nil(), d, None)
            .unwrap()
            .target(w)
            .unwrap()
            .unwrap()
    };
    assert_eq!(Some(target(&now)), w.bounds);
    now[0].work = Some(Rect {
        height: 896.,
        y: 4.,
        ..now[0].bounds
    });
    assert_eq!(target(&now).y, 4.);
    now[0].work = Some(Rect {
        height: 800.,
        ..now[0].bounds
    });
    assert_eq!(target(&now).height, 400.);
}
