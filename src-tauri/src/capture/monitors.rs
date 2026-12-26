//! Screen indices are scoped to an ordered inventory and one snapshot.
use super::*;
use crate::platform::{fingerprint, Display, UNSUPPORTED};
mod geometry;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overrides {
    revision: String,
    choices: Vec<Option<usize>>,
}
impl Overrides {
    pub(super) fn validate(&self, key: Uuid, count: usize, now: &[Display]) -> Result<()> {
        if revision(key, now) != self.revision || self.choices.len() != count {
            return Err("Displays changed. Reopen details.");
        }
        if self.choices.iter().flatten().any(|&j| j >= now.len()) {
            return Err("Invalid display");
        }
        Ok(())
    }
}
#[derive(Serialize)]
pub struct Details {
    #[serde(flatten)]
    layout: Layout,
    mapping: Preview,
}
#[derive(Serialize)]
struct Preview {
    current: Vec<Display>,
    routes: Vec<Route>,
    revision: String,
}
#[derive(Serialize, Clone)]
struct Route {
    to: usize,
    reason: &'static str,
    #[serde(skip)]
    area: Rect,
}
pub(super) fn revision(key: Uuid, now: &[Display]) -> String {
    let hints: Vec<_> = now.iter().map(|d| &d.hint).collect();
    fingerprint(&serde_json::to_string(&(key, now, hints)).expect("display inventory"))
}
pub fn details(mut layout: Layout, key: Uuid, mut current: Vec<Display>) -> Result<Details> {
    let routes = Plan::new(&layout, key, &current, None)?.routes;
    let revision = revision(key, &current);
    for d in &mut layout.displays {
        d.hint = None
    }
    for d in &mut current {
        d.id = None
    }
    Ok(Details {
        layout,
        mapping: Preview {
            current,
            routes,
            revision,
        },
    })
}
fn position(b: Rect) -> (i64, i64) {
    (b.x as i64, b.y as i64)
}
fn score(s: &Screen, d: &Display) -> i32 {
    let a = s.bounds;
    let b = d.bounds;
    let same_size = a.width == b.width && a.height == b.height;
    80 * i32::from(a == b)
        + 40 * i32::from(same_size)
        + 16 * i32::from((a.width > a.height) == (b.width > b.height))
        + 8 * i32::from(s.scale.is_some() && s.scale == d.scale)
        + 4 * i32::from(
            a.x.total_cmp(&0.) == b.x.total_cmp(&0.) && a.y.total_cmp(&0.) == b.y.total_cmp(&0.),
        )
        + 2 * i32::from(
            s.work
                .zip(d.work)
                .is_some_and(|(x, y)| x.width == y.width && x.height == y.height),
        )
        + i32::from(s.primary == d.primary)
}
pub(super) struct Plan<'a> {
    saved: &'a [Screen],
    now: &'a [Display],
    routes: Vec<Route>,
}
impl<'a> Plan<'a> {
    pub(super) fn new(
        layout: &'a Layout,
        key: Uuid,
        now: &'a [Display],
        manual: Option<Overrides>,
    ) -> Result<Self> {
        let saved = &layout.displays;
        if saved.len() > 128
            || now.len() > 128
            || now
                .iter()
                .any(|d| d.work.unwrap_or(d.bounds).valid().is_none())
        {
            return Err("Invalid displays");
        }
        let mut chosen = vec![None; saved.len()];
        let mut loads = vec![0; now.len()];
        if let Some(m) = &manual {
            m.validate(key, saved.len(), now)?;
        }
        let mut edges = vec![];
        for (i, s) in saved.iter().enumerate() {
            for (j, d) in now.iter().enumerate() {
                let unique = s.hint.is_some()
                    && s.hint == d.hint
                    && saved.iter().filter(|v| v.hint == s.hint).count() == 1
                    && now.iter().filter(|v| v.hint == s.hint).count() == 1;
                let conflict = s.hint.is_some() && d.hint.is_some() && s.hint != d.hint;
                let rank = if unique {
                    2
                } else if conflict {
                    0
                } else {
                    1
                };
                edges.push((
                    std::cmp::Reverse((rank, score(s, d))),
                    position(s.bounds),
                    position(d.bounds),
                    i,
                    j,
                ))
            }
        }
        edges.sort_unstable();
        for (std::cmp::Reverse((rank, value)), _, _, i, j) in edges {
            if chosen[i].is_some() || loads[j] != 0 {
                continue;
            }
            let s = &saved[i];
            let reason = if rank == 2 {
                "Identified"
            } else if rank == 0 {
                "Unmatched"
            } else if now.iter().filter(|d| score(s, d) == value).count() > 1
                || s.hint.is_some() && now.iter().filter(|d| d.hint == s.hint).count() > 1
            {
                "Ambiguous"
            } else if s.bounds == now[j].bounds {
                "Geometry"
            } else {
                "Suggested"
            };
            chosen[i] = Some((j, reason));
            loads[j] += 1;
        }
        let mut routes = vec![];
        if !now.is_empty() {
            for choice in chosen {
                let (to, reason) = choice.unwrap_or_else(|| {
                    let j = (0..now.len())
                        .min_by_key(|&j| (loads[j], !now[j].primary, position(now[j].bounds)))
                        .unwrap();
                    loads[j] += 1;
                    (j, "Missing")
                });
                routes.push(Route {
                    to,
                    reason,
                    area: now[to].work.unwrap_or(now[to].bounds),
                });
            }
            // An explicit override must never silently reroute another Auto row.
            if let Some(m) = manual {
                for (r, choice) in routes.iter_mut().zip(m.choices) {
                    if let Some(j) = choice {
                        r.to = j;
                        r.area = now[j].work.unwrap_or(now[j].bounds);
                        r.reason = "Manual"
                    }
                }
            }
            let occupied: HashSet<_> = layout
                .apps
                .iter()
                .flat_map(|a| &a.windows)
                .filter_map(|w| w.display)
                .collect();
            for j in 0..now.len() {
                let mut group: Vec<_> = (0..saved.len())
                    .filter(|&i| routes[i].to == j && occupied.contains(&saved[i].id))
                    .collect();
                group.sort_by_key(|&i| position(saved[i].bounds));
                if group.len() > 1 {
                    for (k, &i) in group.iter().enumerate() {
                        routes[i].area = geometry::zone(routes[i].area, k, group.len());
                        routes[i].reason = if routes[i].reason == "Missing" {
                            "Missing · tiled"
                        } else {
                            "Shared · tiled"
                        };
                    }
                }
            }
        }
        Ok(Self { saved, now, routes })
    }
    pub(super) fn adjusted(&self) -> bool {
        self.saved
            .iter()
            .zip(&self.routes)
            .any(|(s, r)| s.work.unwrap_or(s.bounds) != r.area)
    }
    pub(super) fn target(&self, w: &Placement) -> Result<Option<Rect>> {
        match w.state {
            Some(State::Fullscreen) => return Err(UNSUPPORTED),
            Some(State::Minimized) => return Ok(None),
            _ => (),
        }
        let b = w.bounds.ok_or(UNSUPPORTED)?;
        let source = self
            .saved
            .iter()
            .position(|s| Some(s.id) == w.display)
            .or_else(|| {
                self.saved
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.bounds.overlap(b) > 0.)
                    .max_by(|(_, a), (_, c)| a.bounds.overlap(b).total_cmp(&c.bounds.overlap(b)))
                    .map(|(i, _)| i)
            });
        let route = source.and_then(|i| self.routes.get(i));
        let d = route
            .map(|r| &self.now[r.to])
            .or_else(|| self.now.iter().find(|d| d.primary))
            .or_else(|| self.now.first())
            .ok_or("No safe display")?;
        let work = d.work.unwrap_or(d.bounds);
        if w.state == Some(State::Maximized) {
            return Ok(Some(work));
        }
        let dest = route.map_or(work, |r| r.area);
        let from = source.map_or(work, |i| self.saved[i].work.unwrap_or(self.saved[i].bounds));
        if from == dest
            && b.y >= dest.y
            && b.y < dest.y + dest.height - 16.
            && b.x + b.width > dest.x + 32.
            && b.x < dest.x + dest.width - 32.
        {
            return Ok(Some(b));
        }
        let fitted = geometry::fit(b, from, dest);
        // A changing Dock can shift the usable edge by a few points during
        // launch. If the saved frame is still fully usable and verification
        // accepts either target, keep the exact frame on the same surface.
        if source.is_some_and(|i| self.saved[i].bounds == d.bounds)
            && dest == work
            && crate::platform::close(b, fitted)
            && b.x >= work.x
            && b.y >= work.y
            && b.x + b.width <= work.x + work.width
            && b.y + b.height <= work.y + work.height
        {
            return Ok(Some(b));
        }
        Ok(Some(fitted))
    }
}

// Recheck immediately before the first mutation and after any slow operation.
// A changed desktop invalidates the entire plan, including matching evidence.
#[derive(Default)]
pub(super) struct Guard {
    checked: Option<Instant>,
    invalid: bool,
}
impl Guard {
    pub(super) fn check(
        &mut self,
        original: &[Display],
        read: &dyn Fn() -> Result<Vec<Display>>,
    ) -> Result<()> {
        if !self.invalid
            && self
                .checked
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(100))
        {
            self.invalid = !read()
                .is_ok_and(|v| v.len() == original.len() && original.iter().all(|d| v.contains(d)));
            self.checked = Some(Instant::now());
        }
        if self.invalid {
            Err("Displays changed. Retry to remap.")
        } else {
            Ok(())
        }
    }
}
#[cfg(test)]
mod tests;
