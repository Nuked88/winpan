//! "Event Viewer": entries from the systemd journal via `journalctl -o json`.

use crate::util::run;
use chrono::{Local, TimeZone};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Log {
    /// Everything in the system journal.
    System,
    /// Kernel messages of the current boot (like `dmesg`).
    Kernel,
    /// Only the current boot.
    CurrentBoot,
    /// The user's own session journal (applications).
    User,
}

impl Log {
    pub fn label(self) -> &'static str {
        match self {
            Log::System => tr!("System"),
            Log::Kernel => "Kernel",
            Log::CurrentBoot => tr!("Current boot"),
            Log::User => tr!("Applications (user)"),
        }
    }
}

/// Windows Event Viewer levels mapped onto syslog priorities.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Critical,
    Error,
    Warning,
    Information,
    Verbose,
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::Critical,
        Level::Error,
        Level::Warning,
        Level::Information,
        Level::Verbose,
    ];

    pub fn from_priority(p: u8) -> Self {
        match p {
            0..=2 => Level::Critical,
            3 => Level::Error,
            4 => Level::Warning,
            5 | 6 => Level::Information,
            _ => Level::Verbose,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Level::Critical => tr!("Critical"),
            Level::Error => tr!("Error"),
            Level::Warning => tr!("Warning"),
            Level::Information => tr!("Information"),
            Level::Verbose => tr!("Verbose"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Level::Critical => "⛔",
            Level::Error => "❌",
            Level::Warning => "⚠",
            Level::Information => "ℹ",
            Level::Verbose => "•",
        }
    }

    pub fn index(self) -> usize {
        Level::ALL.iter().position(|l| *l == self).unwrap_or(0)
    }
}

/// True when the user can read the whole system journal (root, or a member of
/// systemd-journal / adm / wheel). Otherwise journalctl silently shows only the user's own entries.
pub fn has_full_access() -> bool {
    if crate::demo::enabled() {
        return true;
    }
    if crate::util::run("id", &["-u"]).is_ok_and(|u| u.trim() == "0") {
        return true;
    }
    if crate::util::run("id", &["-Gn"]).is_ok_and(|g| {
        g.split_whitespace()
            .any(|g| matches!(g, "systemd-journal" | "adm" | "wheel"))
    }) {
        return true;
    }
    // Added to the group after signing in (for example with the button in the Event Viewer):
    // this session does not have the group yet, but `sg` can switch to it without a password.
    if crate::users::current_user_in_group(JOURNAL_GROUP) {
        VIA_SG.store(true, Ordering::Relaxed);
        return true;
    }
    false
}

/// The group that may read the whole journal.
pub const JOURNAL_GROUP: &str = "systemd-journal";

/// Run journalctl through `sg systemd-journal` (see `has_full_access`).
static VIA_SG: AtomicBool = AtomicBool::new(false);

fn journalctl(args: &[&str]) -> Result<String, String> {
    if VIA_SG.load(Ordering::Relaxed) {
        let cmd = std::iter::once("journalctl")
            .chain(args.iter().copied())
            .map(crate::users::quote)
            .collect::<Vec<_>>()
            .join(" ");
        if let Ok(out) = run("sg", &[JOURNAL_GROUP, "-c", &cmd]) {
            return Ok(out);
        }
    }
    run("journalctl", args)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Since {
    Hour,
    Day,
    Week,
    All,
}

impl Since {
    pub const ALL: [Since; 4] = [Since::Hour, Since::Day, Since::Week, Since::All];

    pub fn label(self) -> &'static str {
        match self {
            Since::Hour => tr!("Last hour"),
            Since::Day => tr!("Last 24 hours"),
            Since::Week => tr!("Last 7 days"),
            Since::All => tr!("Any time"),
        }
    }

    fn arg(self) -> Option<&'static str> {
        match self {
            Since::Hour => Some("-1h"),
            Since::Day => Some("-24h"),
            Since::Week => Some("-7d"),
            Since::All => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Query {
    pub log: Log,
    /// Which levels to show, indexed like `Level::ALL`.
    pub levels: [bool; 5],
    pub unit: String,
    pub since: Since,
    pub limit: usize,
}

impl Default for Query {
    fn default() -> Self {
        Self {
            log: Log::System,
            levels: [true, true, true, true, false],
            unit: String::new(),
            since: Since::Day,
            limit: 2000,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Event {
    pub level: Level,
    pub time: String,
    pub source: String,
    pub unit: String,
    pub pid: String,
    pub message: String,
    pub host: String,
    pub fields: Vec<(String, String)>,
}

fn field_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        // Binary fields are arrays of bytes.
        Value::Array(a) if a.iter().all(Value::is_u64) => {
            let bytes: Vec<u8> = a
                .iter()
                .filter_map(|b| b.as_u64().map(|b| b as u8))
                .collect();
            String::from_utf8_lossy(&bytes).into_owned()
        }
        Value::Array(a) => a.iter().map(field_str).collect::<Vec<_>>().join(", "),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub fn fetch(q: &Query) -> Result<Vec<Event>, String> {
    // Ask journalctl for the most severe priority that is still wanted.
    let max_prio = match q.levels.iter().rposition(|on| *on) {
        None => return Ok(Vec::new()),
        Some(4) => 7,
        Some(3) => 6,
        Some(2) => 4,
        Some(1) => 3,
        Some(_) => 2,
    };
    let limit = q.limit.to_string();
    let prio = format!("0..{max_prio}");
    let mut args: Vec<&str> = vec!["-o", "json", "--no-pager", "-r", "-n", &limit, "-p", &prio];
    match q.log {
        Log::System => {}
        Log::Kernel => args.extend(["-k"]),
        Log::CurrentBoot => args.extend(["-b"]),
        Log::User => args.extend(["--user"]),
    }
    if let Some(s) = q.since.arg() {
        args.extend(["--since", s]);
    }
    let unit = q.unit.trim();
    if !unit.is_empty() {
        if q.log == Log::User {
            args.extend(["--user-unit", unit]);
        } else {
            args.extend(["-u", unit]);
        }
    }

    let out = if crate::demo::enabled() {
        crate::demo::journal()
    } else {
        journalctl(&args)?
    };
    Ok(parse(&out, q))
}

/// Parses `journalctl -o json` output (one JSON object per line).
pub fn parse(out: &str, q: &Query) -> Vec<Event> {
    let mut events = Vec::new();
    for line in out.lines() {
        let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let get = |k: &str| obj.get(k).map(field_str).unwrap_or_default();
        let prio: u8 = get("PRIORITY").parse().unwrap_or(6);
        let level = Level::from_priority(prio);
        if !q.levels[level.index()] {
            continue;
        }
        let micros: i64 = get("__REALTIME_TIMESTAMP").parse().unwrap_or(0);
        let time = Local
            .timestamp_micros(micros)
            .single()
            .map(|t| t.format("%d/%m/%Y %H:%M:%S").to_string())
            .unwrap_or_default();
        let mut source = get("SYSLOG_IDENTIFIER");
        if source.is_empty() {
            source = get("_COMM");
        }
        if source.is_empty() && get("_TRANSPORT") == "kernel" {
            source = "kernel".into();
        }
        let mut unit = get("_SYSTEMD_UNIT");
        if unit.is_empty() {
            unit = get("_SYSTEMD_USER_UNIT");
        }
        let mut fields: Vec<(String, String)> = obj
            .iter()
            .filter(|(k, _)| !k.starts_with("__"))
            .map(|(k, v)| (k.clone(), field_str(v)))
            .collect();
        fields.sort();
        events.push(Event {
            level,
            time,
            source,
            unit,
            pid: get("_PID"),
            message: get("MESSAGE"),
            host: get("_HOSTNAME"),
            fields,
        });
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_priorities_like_windows() {
        assert_eq!(Level::from_priority(0), Level::Critical);
        assert_eq!(Level::from_priority(3), Level::Error);
        assert_eq!(Level::from_priority(4), Level::Warning);
        assert_eq!(Level::from_priority(6), Level::Information);
        assert_eq!(Level::from_priority(7), Level::Verbose);
    }

    #[test]
    fn parses_journal_json_and_filters_levels() {
        let out = r#"{"PRIORITY":"3","SYSLOG_IDENTIFIER":"dockerd","_SYSTEMD_UNIT":"docker.service","MESSAGE":"boom","__REALTIME_TIMESTAMP":"1764493964000000"}
{"PRIORITY":"6","_COMM":"foo","MESSAGE":[104,105],"__REALTIME_TIMESTAMP":"1764493964000000"}
not json"#;
        let q = Query::default();
        let ev = parse(out, &q);
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0].level, Level::Error);
        assert_eq!(ev[0].unit, "docker.service");
        assert_eq!(ev[1].message, "hi"); // binary MESSAGE field
        assert_eq!(ev[1].source, "foo");

        let only_errors = Query {
            levels: [true, true, false, false, false],
            ..Query::default()
        };
        assert_eq!(parse(out, &only_errors).len(), 1);
    }
}
