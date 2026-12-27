use super::*;
use crate::platform::{synthetic, synthetic_ticket, Scan, DENIED};
use std::cell::{Cell, RefCell};
#[derive(Default)]
struct Fake {
    windows: RefCell<Vec<Window>>,
    generation: Cell<usize>,
    denied: Cell<bool>,
    writes: Cell<usize>,
    displays: Vec<Display>,
}
fn window(pid: u32, x: usize) -> Window {
    Window {
        pid,
        title: Some("Private".to_string()),
        bounds: Some(Rect {
            x: x as f64,
            y: 20.,
            width: 400.,
            height: 300.,
        }),
        state: Some(State::Normal),
        dpi: Some(96),
        display: Some(0),
        visible: None,
    }
}
impl Operations for Fake {
    fn start(_: Scan) -> Result<Self> {
        unreachable!()
    }
    fn displays(&self) -> &[Display] {
        &self.displays
    }
    fn running(&self, key: &str) -> Result<Vec<u32>> {
        if self.denied.get() {
            return Err(DENIED);
        }
        Ok(vec![key.parse().unwrap()])
    }
    fn windows(&self, pids: &[u32]) -> Result<Vec<Live>> {
        Ok(self
            .windows
            .borrow()
            .iter()
            .filter(|w| pids.contains(&w.pid))
            .cloned()
            .map(synthetic)
            .collect())
    }
    fn eligible(&self, l: &Live) -> bool {
        l.window.pid != 999
    }
    fn others(&self, _: &dyn Fn() -> bool) -> Vec<String> {
        vec!["3".into(), "4".into(), "999".into()]
    }
    fn ticket(&self, l: &Live) -> Option<Ticket> {
        Some(synthetic_ticket(
            self.generation.get() + l.window.pid as usize * 1000 + l.window.dpi.unwrap() as usize,
        ))
    }
    fn observe(&self, _: &str, l: &Live) -> Result<Window> {
        self.windows
            .borrow()
            .iter()
            .find(|w| w.pid == l.window.pid && w.dpi == l.window.dpi)
            .cloned()
            .ok_or(CHANGED)
    }
    fn launch(&self, _: &str, _: Option<&str>, _: &dyn Fn() -> bool) -> Result<()> {
        panic!("unexpected dispatch")
    }
    fn place(
        &self,
        _: &str,
        l: &Live,
        b: Option<Rect>,
        s: &Option<State>,
        stop: &dyn Fn() -> bool,
    ) -> Result<()> {
        assert!(!stop());
        let mut all = self.windows.borrow_mut();
        let w = all
            .iter_mut()
            .find(|w| unchanged(w, &l.window))
            .ok_or(CHANGED)?;
        if let Some(b) = b {
            w.bounds = Some(b)
        }
        w.state = s.clone();
        self.writes.set(self.writes.get() + 1);
        Ok(())
    }
}
impl Fake {
    fn context(&self) -> Context<'_, Self> {
        Context {
            desktop: self,
            stop: &|| false,
            inventory: &|| Ok(vec![]),
            fixture: None,
        }
    }
    fn sample(n: usize) -> Self {
        Self {
            windows: RefCell::new(
                (0..n)
                    .map(|i| Window {
                        dpi: Some(96 + (i % 5) as u32),
                        ..window((i / 5 + 1) as u32, i * 10)
                    })
                    .collect(),
            ),
            ..Self::default()
        }
    }
    fn trace(&self, n: usize) -> Outcome {
        let mut o = Outcome {
            activated: true,
            ..Default::default()
        };
        for w in self.windows.borrow().iter().take(n) {
            let l = synthetic(w.clone());
            let key = w.pid.to_string();
            o.trace.keys.insert(key.clone());
            assert!(o
                .trace
                .record(self, &key, &l, self.ticket(&l), w.bounds, &w.state, true));
        }
        assert!(o
            .trace
            .records
            .iter()
            .all(|r| r.after.title.is_none() && r.before.title.is_none()));
        o
    }
}
fn policy(mode: Mode) -> Policies {
    Policies {
        global: Policy {
            mode,
            ..Default::default()
        },
        ..Default::default()
    }
}
fn activate(s: &mut Session, d: &Fake, id: Uuid, p: &Policies, mut out: Outcome) -> Outcome {
    s.finish(
        id,
        p,
        Some(d.context()),
        None,
        HashSet::new(),
        false,
        &mut out,
    );
    out
}
#[test]
fn exclusive_shared_multiple_and_return() {
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let d = Fake::sample(10);
    let mut s = Session::default();
    let p = policy(Mode::Previous);
    activate(&mut s, &d, a, &p, d.trace(7));
    activate(&mut s, &d, b, &p, d.trace(1));
    assert_eq!(s.view.previous, Some(a));
    // One shared placement protects every window of that app. Only two
    // verified members of app 2 were tracked, even though it has five.
    assert_eq!(d.writes.get(), 2);
    activate(&mut s, &d, b, &p, d.trace(1));
    assert!(s.view.undo && !s.view.partial);
    assert_eq!(d.writes.get(), 2);
    assert_eq!(s.undo(d.context()).unwrap().restored, 2);
    assert_eq!(s.view.active, Some(a));
    assert!(!s.view.undo);
    activate(&mut s, &d, b, &p, d.trace(1));
    assert_eq!(d.writes.get(), 6);
    activate(&mut s, &d, a, &p, d.trace(1));
    assert_eq!(s.view.previous, Some(b));
    assert_eq!(s.view.active, Some(a));
    assert!(s.undo(d.context()).is_err());
}
#[test]
fn policy_exclusions_protected_and_ambiguous() {
    let d = Fake::sample(10);
    d.windows
        .borrow_mut()
        .extend([window(3, 20), window(4, 30), window(4, 40), window(999, 50)]);
    let mut s = Session::default();
    let id = Uuid::new_v4();
    let mut p = policy(Mode::Previous);
    p.overrides.insert(id, policy(Mode::Others).global);
    p.exclude = "2, CODE.exe".into();
    assert!(p.protected(r"C:\bin\Code.exe"));
    assert!(p.protected("com.apple.finder"));
    assert!(p.validate(&HashSet::new()).is_err());
    activate(&mut s, &d, Uuid::nil(), &p, d.trace(10));
    activate(&mut s, &d, id, &p, d.trace(2));
    assert_eq!(d.writes.get(), 1);
    assert_eq!(d.windows.borrow()[10].state, Some(State::Minimized));
}
#[test]
fn user_changes_replaced_identity_and_revocation() {
    for cause in 0..5 {
        let mut d = Fake::sample(2);
        let mut s = Session::default();
        let p = policy(Mode::Previous);
        activate(&mut s, &d, Uuid::nil(), &p, d.trace(1));
        activate(&mut s, &d, Uuid::new_v4(), &p, d.trace(0));
        match cause {
            0 => d.windows.borrow_mut()[0].bounds.as_mut().unwrap().x += 1.,
            1 => d.generation.set(1),
            2 => d.denied.set(true),
            3 => d.windows.borrow_mut().clear(),
            _ => {
                d.displays.push(Display {
                    hint: None,
                    id: None,
                    bounds: window(1, 0).bounds.unwrap(),
                    work: None,
                    primary: true,
                    scale: None,
                });
                assert!(s.undo(d.context()).is_err());
                assert!(s.view.undo);
                continue;
            }
        }
        assert_eq!(s.undo(d.context()).unwrap().failed, 1);
        assert_eq!(d.writes.get(), 1);
        assert!(s.view.active.is_none());
    }
}
#[test]
fn partial_before_approval_cancel_retry_and_failure() {
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let token = Some(Uuid::new_v4());
    let d = Fake::sample(6);
    let mut s = Session::default();
    let p = policy(Mode::Previous);
    activate(&mut s, &d, a, &p, d.trace(6));
    activate(
        &mut s,
        &d,
        b,
        &p,
        Outcome {
            failed: 1,
            ..Default::default()
        },
    );
    assert_eq!(s.view.active, Some(a));
    let mut result = d.trace(1);
    result.failed = 1;
    result.confirm = token;
    result.trace.records[0].before.bounds.as_mut().unwrap().x = 88.;
    activate(&mut s, &d, b, &p, result);
    assert!(s.view.partial && s.view.undo);
    assert_eq!(d.writes.get(), 0);
    let mut approved = d.trace(1);
    s.finish(
        b,
        &p,
        Some(d.context()),
        token,
        HashSet::new(),
        false,
        &mut approved,
    );
    assert_eq!(s.undo.len(), 2);
    let stop = || d.writes.get() == 2;
    let result = s
        .undo(Context {
            stop: &stop,
            ..d.context()
        })
        .unwrap();
    assert_eq!((result.restored, result.failed), (1, 1));
    assert!(s.view.undo);
    assert_eq!(s.undo(d.context()).unwrap().restored, 1);
    assert_eq!(d.windows.borrow()[5].state, Some(State::Normal));
    assert_eq!(d.windows.borrow()[0].bounds.unwrap().x, 88.);
}
#[test]
fn switching_scale() {
    for n in [10, 50, 100, 500] {
        let mut samples = vec![];
        let mut reverse = vec![];
        for _ in 0..11 {
            let d = Fake::sample(n);
            let mut s = Session::default();
            let p = policy(Mode::Previous);
            activate(&mut s, &d, Uuid::nil(), &p, d.trace(n));
            let id = Uuid::new_v4();
            let t = Instant::now();
            activate(&mut s, &d, id, &p, d.trace(n / 2));
            samples.push(t.elapsed().as_micros());
            let t = Instant::now();
            let out = s.undo(d.context()).unwrap();
            reverse.push(t.elapsed().as_micros());
            assert_eq!(out.restored, n / 5 / 2 * 5);
            assert_eq!(out.failed, 0);
        }
        samples.sort();
        reverse.sort();
        println!(
            "{n} windows switch/undo us median {}/{} max {}/{}",
            samples[5], reverse[5], samples[10], reverse[10]
        );
    }
}

#[test]
fn dock_change_requires_same_displays_and_safe_original_bounds() {
    let mut d = Fake::sample(1);
    let b = Rect {
        x: 0.,
        y: 0.,
        width: 1024.,
        height: 768.,
    };
    let display = Display {
        id: Some("display".into()),
        hint: None,
        scale: Some(2.),
        primary: true,
        bounds: b,
        work: Some(b),
    };
    d.displays.push(display.clone());
    let mut s = Session::default();
    let p = policy(Mode::Previous);
    let inventory = || Ok(d.displays.clone());
    for (id, mut out) in [(Uuid::nil(), d.trace(1)), (Uuid::new_v4(), d.trace(0))] {
        s.finish(
            id,
            &p,
            Some(Context {
                inventory: &inventory,
                ..d.context()
            }),
            None,
            HashSet::new(),
            false,
            &mut out,
        )
    }
    assert!(s.view.undo);
    for current in [
        Display {
            scale: Some(1.),
            ..display.clone()
        },
        Display {
            work: Some(Rect { height: 200., ..b }),
            ..display.clone()
        },
        Display {
            id: Some("other".into()),
            ..display.clone()
        },
    ] {
        let out = s
            .undo(Context {
                inventory: &|| Ok(vec![current.clone()]),
                ..d.context()
            })
            .unwrap();
        assert_eq!((out.restored, out.failed), (0, 1));
        assert!(s.view.undo);
    }
    let dock = Display {
        work: Some(Rect { height: 710., ..b }),
        ..display
    };
    let out = s
        .undo(Context {
            inventory: &|| Ok(vec![dock.clone()]),
            ..d.context()
        })
        .unwrap();
    assert_eq!((out.restored, out.failed), (1, 0));
    assert!(!s.view.undo);
}
