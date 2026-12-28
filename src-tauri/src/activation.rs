//! Durable access preferences. Only workspace UUIDs and named actions are stored.
use crate::workspace::Result;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub keys: BTreeMap<String, String>,
    pub tray: bool,
    #[serde(default)]
    pub switching: crate::capture::switching::Policies,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            keys: [
                ("switch", "Ctrl+Alt+Space"),
                ("capture", "Ctrl+Alt+C"),
                ("toggle", "Ctrl+Alt+W"),
            ]
            .into_iter()
            .map(|(a, k)| (a.into(), k.into()))
            .collect(),
            tray: false,
            switching: Default::default(),
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Preferences {
    pub config: Config,
    pub recent: Vec<Uuid>,
}
impl Preferences {
    pub fn load(db: &Connection) -> Result<Self> {
        let raw: Option<String> = db
            .query_row(
                "SELECT value FROM preferences WHERE key='activation'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| "Shortcut storage unavailable")?;
        match raw {
            Some(s) => serde_json::from_str(&s).map_err(|_| "Invalid shortcut settings"),
            None => Ok(Self::default()),
        }
    }
    pub fn save(&self, db: &Connection) -> Result<()> {
        let body = serde_json::to_string(self).map_err(|_| "Invalid settings")?;
        db.execute("INSERT INTO preferences(key,value) VALUES('activation',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[body]).map_err(|_|"Could not save shortcuts")?;
        Ok(())
    }
    pub fn used(&mut self, id: Uuid) {
        self.recent.retain(|v| *v != id);
        self.recent.insert(0, id);
        self.recent.truncate(5);
    }
    pub fn prune(&mut self, ids: &HashSet<Uuid>) {
        self.config
            .keys
            .retain(|action, _| valid_action(action, ids));
        self.config
            .switching
            .overrides
            .retain(|id, _| ids.contains(id));
        self.recent.retain(|id| ids.contains(id));
        self.recent.truncate(5);
    }
}
fn valid_action(action: &str, ids: &HashSet<Uuid>) -> bool {
    matches!(
        action,
        "switch" | "toggle" | "capture" | "previous" | "undo"
    ) || Uuid::parse_str(action).is_ok_and(|id| ids.contains(&id) && id.to_string() == action)
}
impl Config {
    pub fn validate(&self, ids: &HashSet<Uuid>) -> Result<()> {
        self.validate_for(ids, cfg!(target_os = "macos"))
    }
    pub(crate) fn validate_for(&self, ids: &HashSet<Uuid>, mac: bool) -> Result<()> {
        self.switching.validate(ids)?;
        let mut seen = HashSet::new();
        for (a, k) in &self.keys {
            if !valid_action(a, ids) {
                return Err("Workspace unavailable");
            }
            let (mods, key) = k.rsplit_once('+').ok_or("Use a modified shortcut")?;
            if !(key == "Space"
                || key.len() == 1
                    && key
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
                || !matches!(
                    mods,
                    "Ctrl+Alt"
                        | "Ctrl+Shift"
                        | "Alt+Shift"
                        | "Ctrl+Alt+Shift"
                        | "Cmd+Alt"
                        | "Cmd+Shift"
                        | "Ctrl+Cmd"
                        | "Ctrl+Cmd+Alt"
                        | "Ctrl+Cmd+Shift"
                        | "Cmd+Alt+Shift"
                        | "Ctrl+Cmd+Alt+Shift"
                )
                || (mods.contains("Cmd") && !mac)
                || matches!(
                    k.as_str(),
                    "Cmd+Shift+Q"
                        | "Ctrl+Cmd+Q"
                        | "Cmd+Alt+Space"
                        | "Ctrl+Shift+Space"
                        | "Cmd+Shift+3"
                        | "Cmd+Shift+4"
                        | "Cmd+Shift+5"
                )
            {
                return Err(
                    "Use two modifiers with a letter, digit or Space. Avoid system shortcuts.",
                );
            }
            if !seen.insert(k) {
                return Err("Shortcut already assigned");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_survive_reopen_without_orphans() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("db");
        let id = Uuid::new_v4();
        let mut prefs = Preferences::default();
        prefs.config.tray = true;
        prefs.config.switching.overrides.insert(
            id,
            crate::capture::switching::Policy {
                keep: true,
                ..Default::default()
            },
        );
        prefs.config.switching.exclude = "code.exe".into();
        prefs
            .config
            .keys
            .insert(id.to_string(), "Ctrl+Alt+K".into());
        for _ in 0..10 {
            prefs.used(Uuid::new_v4())
        }
        prefs.used(id);
        prefs.used(id);
        assert_eq!(prefs.recent.len(), 5);
        prefs
            .save(&crate::database::initialize(&p).unwrap())
            .unwrap();
        let mut copy = Preferences::load(&crate::database::initialize(&p).unwrap()).unwrap();
        assert_eq!(copy.config, prefs.config);
        copy.prune(&[id].into());
        assert_eq!(copy.recent, [id]);
        copy.prune(&HashSet::new());
        assert_eq!(copy.config.keys, Config::default().keys);
        assert!(copy.recent.is_empty());
        assert!(copy.config.switching.overrides.is_empty());
        let mut legacy: Config = serde_json::from_str(r#"{"tray":false,"keys":{}}"#).unwrap();
        assert_eq!(legacy.switching, Default::default());
        legacy.keys.insert("undo".into(), "Ctrl+Alt+U".into());
        legacy.keys.insert("previous".into(), "Ctrl+Alt+P".into());
        legacy.validate(&HashSet::new()).unwrap();
    }
    #[test]
    fn reject_conflicts_unmodified_keys_and_unknown_actions() {
        let mut config = Config::default();
        let ids = HashSet::new();
        for bad in [
            "Ctrl+Alt+C",
            "A",
            "Ctrl+A",
            "Ctrl+Alt+F4",
            "Alt+Ctrl+C",
            "Cmd+Shift+Q",
        ] {
            config.keys.insert("switch".into(), bad.into());
            assert!(config.validate(&ids).is_err())
        }
        config.keys.remove("switch");
        config.keys.insert("toggle".into(), "Ctrl+Alt+Space".into());
        config.validate(&ids).unwrap();
        config.keys.insert("quit".into(), "Ctrl+Alt+K".into());
        assert!(config.validate(&ids).is_err())
    }
}
