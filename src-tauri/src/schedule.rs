//! Local civil time is the occurrence key. UTC seconds are only timer deadlines.
use crate::{
    platform::{Display, Rect},
    workspace::Result,
};
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, TimeZone};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const BAD: &str = "Invalid automation rule";
const DB: &str = "Could not update automation";
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Trigger {
    Once,
    Daily,
    Weekly,
    Startup,
    Login,
    Wake,
    Connected,
    Disconnected,
    Layout,
}
use Trigger::*;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub trigger: Trigger,
    pub time: String,
    pub date: String,
    pub days: u8,
    pub automatic: bool,
    pub catchup: bool,
    pub enabled: bool,
}
#[derive(Serialize, Clone)]
pub struct Rule {
    pub id: Uuid,
    pub owner: Uuid,
    pub spec: Spec,
    #[serde(skip)]
    since: i64,
    #[serde(skip)]
    claimed: i32,
    pub status: String,
    pub updated: i64,
    pub next: Option<i64>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Due {
    pub day: i32,
    pub at: i64,
    pub expired: bool,
}

impl Spec {
    pub fn display(&self) -> bool {
        matches!(self.trigger, Connected | Disconnected | Layout)
    }
    fn timed(&self) -> bool {
        matches!(self.trigger, Once | Daily | Weekly)
    }
    pub(crate) fn validate(&self) -> Result<()> {
        if self.days > 127
            || self.trigger == Weekly && self.days == 0
            || self.time.len() != 5
            || NaiveTime::parse_from_str(&self.time, "%H:%M").is_err()
            || (self.trigger == Once || !self.date.is_empty())
                && (self.date.len() != 10 || self.date.parse::<NaiveDate>().is_err())
        {
            return Err(BAD);
        }
        Ok(())
    }
}
impl Rule {
    pub fn acknowledge(&mut self, d: Due) {
        self.claimed = self.claimed.max(d.day)
    }
    // Select only the newest missed occurrence. A gap is skipped and a fold fires
    // on its first instant only. Never step through a long offline interval.
    pub fn plan<T: TimeZone>(&mut self, now: &DateTime<T>) -> Option<Due> {
        self.next = None;
        let s = &self.spec;
        if !s.enabled || !s.timed() {
            return None;
        }
        let time = NaiveTime::parse_from_str(&s.time, "%H:%M").ok()?;
        let today = now.date_naive();
        let zone = now.timezone();
        let mut due = None;
        let mut consider = |date: NaiveDate| -> bool {
            let day = date.num_days_from_ce();
            if day <= self.claimed
                || (s.trigger == Weekly
                    && s.days & (1 << date.weekday().num_days_from_monday()) == 0)
            {
                return false;
            }
            let Some(dt) = zone.from_local_datetime(&date.and_time(time)).earliest() else {
                return false;
            };
            let at = dt.timestamp();
            if at <= self.since {
                return false;
            }
            let age = now.timestamp() - at;
            if age >= 0 {
                due = Some(Due {
                    day,
                    at,
                    expired: age >= if s.catchup { 86400 } else { 60 },
                })
            } else {
                self.next = Some(at);
                return true;
            }
            false
        };
        if s.trigger == Once {
            consider(s.date.parse().ok()?);
        } else {
            // A westbound clock jump must not replay an already claimed day.
            let first = today
                .max(zone.timestamp_opt(self.since, 0).single()?.date_naive())
                .checked_sub_days(Days::new(1))?
                .max(NaiveDate::from_num_days_from_ce_opt(self.claimed)?.succ_opt()?);
            for offset in 0..=16 {
                if consider(first.checked_add_days(Days::new(offset))?) {
                    break;
                }
            }
        }
        due
    }
}

pub fn load(db: &Connection) -> Result<Vec<Rule>> {
    let mut stmt = db
        .prepare("SELECT id,owner,spec,since,claimed,status,updated FROM automation ORDER BY rowid")
        .map_err(|_| DB)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })
        .map_err(|_| DB)?;
    rows.map(|row| {
        let (id, owner, body, since, claimed, status, updated) = row.map_err(|_| DB)?;
        let spec: Spec = serde_json::from_str(&body).map_err(|_| BAD)?;
        spec.validate()?;
        Ok(Rule {
            id: id.parse().map_err(|_| BAD)?,
            owner: owner.parse().map_err(|_| BAD)?,
            spec,
            since,
            claimed,
            status,
            updated,
            next: None,
        })
    })
    .collect()
}
pub fn save(db: &Connection, id: Option<Uuid>, owner: Uuid, spec: &Spec, now: i64) -> Result<()> {
    spec.validate()?;
    let body = serde_json::to_string(spec).map_err(|_| BAD)?;
    let n = if let Some(id) = id {
        db.execute(
            "UPDATE automation SET owner=?1,spec=?2,since=?3,status='',updated=0,
             claimed=CASE WHEN json_extract(spec,'$.time')=json_extract(?2,'$.time')
                AND json_extract(spec,'$.trigger')=json_extract(?2,'$.trigger')
                AND owner=?1 THEN claimed ELSE 0 END WHERE id=?4",
            params![owner.to_string(), body, now, id.to_string()],
        )
    } else {
        db.execute(
            "INSERT INTO automation(id,owner,spec,since)
             SELECT ?,?,?,? WHERE (SELECT count(*) FROM automation)<1000",
            params![Uuid::new_v4().to_string(), owner.to_string(), body, now],
        )
    }
    .map_err(|_| DB)?;
    if n != 1 {
        return Err("Rule missing or limit reached");
    }
    Ok(())
}
pub fn remove(db: &Connection, id: Uuid) -> Result<()> {
    db.execute("DELETE FROM automation WHERE id=?", [id.to_string()])
        .map_err(|_| DB)?;
    Ok(())
}
pub fn paused(db: &Connection) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM preferences WHERE key='automationPaused' AND value='yes')",
        [],
        |r| r.get(0),
    )
    .map_err(|_| DB)
}
pub fn pause(db: &mut Connection, value: bool, now: i64) -> Result<()> {
    let tx = db.transaction().map_err(|_| DB)?;
    if !value && paused(&tx)? {
        tx.execute("UPDATE automation SET since=?", [now])
            .map_err(|_| DB)?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO preferences VALUES('automationPaused',?)",
        [if value { "yes" } else { "no" }],
    )
    .map_err(|_| DB)?;
    tx.commit().map_err(|_| DB)
}
pub fn mark(db: &Connection, id: Uuid, day: Option<i32>, status: &str, now: i64) -> Result<bool> {
    db.execute(
        "UPDATE automation SET claimed=coalesce(?1,claimed),status=?2,updated=?3
         WHERE id=?4 AND (?1 IS NULL OR claimed<?1)",
        params![day, status, now, id.to_string()],
    )
    .map(|n| n == 1)
    .map_err(|_| DB)
}

// Compare a multiset of physical hints and geometry. Runtime IDs and work
// areas (which change when the dock hides) never constitute a new display.
#[derive(Deserialize)]
struct Saved {
    hint: Option<String>,
    bounds: Rect,
    primary: bool,
    scale: Option<f64>,
}
fn same(a: &Saved, b: &Display) -> bool {
    a.bounds == b.bounds
        && a.primary == b.primary
        && a.scale == b.scale
        && (a.hint.is_none() || a.hint == b.hint)
}
pub fn matches_layout(db: &Connection, owner: Uuid, live: &[Display]) -> bool {
    let Ok(json) = db.query_row(
        "SELECT json_extract(body,'$.displays') FROM layouts JOIN snapshots USING(snapshot) WHERE workspace=?",
        [owner.to_string()], |r|r.get::<_,String>(0),
    ) else {return false};
    let Ok(saved) = serde_json::from_str::<Vec<Saved>>(&json) else {
        return false;
    };
    let mut pool: Vec<_> = live.iter().collect();
    !live.is_empty()
        && pool.len() == saved.len()
        && saved.iter().all(|a| {
            pool.iter().position(|b| same(a, b)).is_some_and(|i| {
                pool.swap_remove(i);
                true
            })
        })
}
pub fn normalized(mut displays: Vec<Display>) -> Vec<Display> {
    for d in &mut displays {
        d.id = None;
        d.work = None
    }
    displays.sort_by(|a, b| {
        a.bounds
            .x
            .total_cmp(&b.bounds.x)
            .then(a.bounds.y.total_cmp(&b.bounds.y))
            .then(a.hint.cmp(&b.hint))
    });
    displays
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Timelike, Utc};
    use chrono_tz::America::{Los_Angeles, New_York};
    fn rule() -> Rule {
        Rule {
            id: Uuid::new_v4(),
            owner: Uuid::new_v4(),
            since: 0,
            claimed: 0,
            next: None,
            status: String::new(),
            updated: 0,
            spec: Spec {
                trigger: Weekly,
                time: "09:00".into(),
                date: String::new(),
                days: 31,
                enabled: true,
                catchup: false,
                automatic: false,
            },
        }
    }
    #[test]
    fn local_weekdays_weekends_and_clock_changes() {
        let mut r = rule();
        let fri = New_York.with_ymd_and_hms(2026, 3, 6, 9, 0, 1).unwrap();
        let d = r.plan(&fri).unwrap();
        assert!(!d.expired);
        let next = New_York.timestamp_opt(r.next.unwrap(), 0).unwrap();
        assert_eq!((next.day(), next.hour()), (9, 9));
        r.acknowledge(d);
        assert!(r.plan(&(fri - chrono::Duration::minutes(90))).is_none());
        assert_eq!(r.next, Some(next.timestamp()));
        assert!(r.plan(&fri.with_timezone(&Los_Angeles)).is_none());
        assert_eq!(r.next, Some(next.timestamp() + 10800));
        r.spec.days = 96;
        r.plan(&fri);
        assert_eq!(New_York.timestamp_opt(r.next.unwrap(), 0).unwrap().day(), 7);
        r.spec.enabled = false;
        assert!(r.plan(&next).is_none() && r.next.is_none());
    }
    #[test]
    fn spring_gap_and_first_fall_fold() {
        let mut r = rule();
        r.spec.trigger = Daily;
        r.spec.time = "02:30".into();
        let before = New_York.with_ymd_and_hms(2026, 3, 8, 1, 0, 0).unwrap();
        r.plan(&before);
        assert_eq!(
            r.next,
            Some(
                New_York
                    .with_ymd_and_hms(2026, 3, 9, 2, 30, 0)
                    .unwrap()
                    .timestamp()
            )
        );
        r.spec.time = "01:30".into();
        let fold = New_York.with_ymd_and_hms(2026, 11, 1, 1, 30, 0);
        let d = r.plan(&fold.earliest().unwrap()).unwrap();
        assert_eq!(d.at, fold.earliest().unwrap().timestamp());
        r.acknowledge(d);
        assert!(r.plan(&fold.latest().unwrap()).is_none());
    }
    #[test]
    fn one_time_sleep_and_bounded_catchup() {
        let mut r = rule();
        r.spec.trigger = Once;
        r.spec.date = "2026-04-15".into();
        let late = Utc.with_ymd_and_hms(2026, 4, 15, 12, 0, 0).unwrap();
        assert!(r.plan(&late).unwrap().expired);
        r.spec.catchup = true;
        assert!(
            r.plan(&(late + chrono::Duration::hours(21)))
                .unwrap()
                .expired
        );
        let d = r.plan(&late).unwrap();
        assert!(!d.expired);
        r.acknowledge(d);
        assert!(r.plan(&late).is_none() && r.next.is_none());
    }
    #[test]
    fn upgrade_persistence_duplicate_claim_and_cascade() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let db = Connection::open(&path).unwrap();
        for sql in [
            include_str!("../migrations/001.sql"),
            include_str!("../migrations/002.sql"),
            include_str!("../migrations/003.sql"),
            include_str!("../migrations/004.sql"),
        ] {
            db.execute_batch(sql).unwrap()
        }
        db.execute_batch("PRAGMA user_version=4").unwrap();
        let mut r = rule();
        db.execute(
            "INSERT INTO workspaces VALUES(?,'Desk','desk','','Code','Blue',0,1,1)",
            [r.owner.to_string()],
        )
        .unwrap();
        drop(db);
        let db = crate::database::initialize(&path).unwrap();
        r.spec.days = 0;
        assert!(save(&db, None, r.owner, &r.spec, 0).is_err());
        r.spec.days = 31;
        save(&db, None, r.owner, &r.spec, 0).unwrap();
        let mut r = load(&db).unwrap().remove(0);
        let time = Utc.with_ymd_and_hms(2026, 4, 15, 9, 0, 0).unwrap();
        let d = r.plan(&time).unwrap();
        assert!(mark(&db, r.id, Some(d.day), "Requested", d.at).unwrap());
        assert!(!mark(&db, r.id, Some(d.day), "Duplicate", d.at).unwrap());
        drop(db);
        let mut db = crate::database::initialize(&path).unwrap();
        let mut loaded = load(&db).unwrap().remove(0);
        assert!(loaded.plan(&time).is_none());
        assert_eq!(loaded.status, "Requested");
        pause(&mut db, true, d.at).unwrap();
        assert!(paused(&db).unwrap());
        pause(&mut db, false, d.at + 86401).unwrap();
        assert!(load(&db).unwrap()[0]
            .plan(&(time + chrono::Duration::days(1)))
            .is_none());
        use crate::workspace::{apply, Change};
        apply(&mut db, Change::Duplicate { id: r.owner }).unwrap();
        assert_eq!(load(&db).unwrap().len(), 1);
        apply(&mut db, Change::Delete { id: r.owner }).unwrap();
        assert!(load(&db).unwrap().is_empty());
        assert!(save(&db, Some(r.id), r.owner, &r.spec, 0).is_err());
    }
    #[test]
    fn scheduler_scale() {
        let now = New_York.with_ymd_and_hms(2026, 3, 6, 12, 1, 0).unwrap();
        for count in [10, 100, 1000] {
            let mut batch = vec![rule(); count];
            for (i, r) in batch.iter_mut().enumerate() {
                r.spec.time = format!("{:02}:{:02}", i % 24, i % 60);
                r.spec.days = 1 + (i % 127) as u8;
            }
            let mut samples = [0; 11];
            for sample in &mut samples {
                let start = std::time::Instant::now();
                for r in &mut batch {
                    std::hint::black_box(r.plan(&now));
                }
                *sample = start.elapsed().as_micros();
            }
            assert!(batch.iter().all(|r| r.next.unwrap() > now.timestamp()));
            samples.sort();
            println!(
                "schedule {count} median {} max {} us",
                samples[5], samples[10]
            );
        }
    }
}
