//! "Task Scheduler": systemd timers (system and user) and cron jobs.

use crate::util::run;
use std::fs;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Timer,
    UserTimer,
    Cron,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Timer => tr!("System timer"),
            Kind::UserTimer => tr!("User timer"),
            Kind::Cron => "Cron",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Job {
    pub kind: Kind,
    /// Unit name for timers, a short label for cron jobs.
    pub name: String,
    pub description: String,
    /// Human readable trigger ("Ogni giorno alle 03:00").
    pub trigger: String,
    pub next: String,
    pub last: String,
    /// The service a timer starts, or the cron command.
    pub action: String,
    pub enabled: bool,
    pub source: String,
    pub user: String,
}

impl Job {
    pub fn status(&self) -> &'static str {
        if self.enabled {
            tr!("Ready")
        } else {
            tr!("Disabled")
        }
    }
}

pub fn list() -> Result<Vec<Job>, String> {
    if crate::demo::enabled() {
        return Ok(crate::demo::jobs());
    }
    let mut jobs = Vec::new();
    let mut errors = Vec::new();
    match timers(false) {
        Ok(mut t) => jobs.append(&mut t),
        Err(e) => errors.push(e),
    }
    if let Ok(mut t) = timers(true) {
        jobs.append(&mut t);
    }
    jobs.append(&mut cron_jobs());
    if jobs.is_empty()
        && let Some(e) = errors.into_iter().next()
    {
        return Err(e);
    }
    Ok(jobs)
}

fn timers(user: bool) -> Result<Vec<Job>, String> {
    let mut args = vec![];
    if user {
        args.push("--user");
    }
    args.extend([
        "list-units",
        "--type=timer",
        "--all",
        "--plain",
        "--no-legend",
        "--no-pager",
    ]);
    let out = run("systemctl", &args)?;
    let names: Vec<String> = out
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .filter(|n| n.ends_with(".timer"))
        .map(str::to_string)
        .collect();
    if names.is_empty() {
        return Ok(vec![]);
    }
    let mut args: Vec<&str> = vec![];
    if user {
        args.push("--user");
    }
    args.extend([
        "show",
        "--no-pager",
        "-p",
        "Id,Description,Unit,NextElapseUSecRealtime,LastTriggerUSec,TimersCalendar,TimersMonotonic,UnitFileState,FragmentPath",
        "--",
    ]);
    args.extend(names.iter().map(String::as_str));
    let out = run("systemctl", &args)?;
    Ok(parse_show(
        &out,
        if user { Kind::UserTimer } else { Kind::Timer },
    ))
}

/// Parses `systemctl show` output for several timers (blocks separated by blank lines).
pub fn parse_show(out: &str, kind: Kind) -> Vec<Job> {
    let user = if kind == Kind::UserTimer {
        std::env::var("USER").unwrap_or_default()
    } else {
        "root".into()
    };
    out.split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .map(|block| {
            let get = |k: &str| {
                block
                    .lines()
                    .find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix('=')))
                    .unwrap_or("")
                    .trim()
                    .to_string()
            };
            let cal = get("TimersCalendar");
            let mono = get("TimersMonotonic");
            let trigger = describe_timer(&cal, &mono);
            let state = get("UnitFileState");
            Job {
                kind,
                name: get("Id"),
                description: get("Description"),
                trigger,
                next: clean_ts(&get("NextElapseUSecRealtime")),
                last: clean_ts(&get("LastTriggerUSec")),
                action: get("Unit"),
                enabled: !matches!(state.as_str(), "disabled" | "masked"),
                source: get("FragmentPath"),
                user: user.clone(),
            }
        })
        .filter(|j| !j.name.is_empty())
        .collect()
}

fn clean_ts(s: &str) -> String {
    if s.is_empty() || s == "n/a" || s == "0" {
        "—".into()
    } else {
        s.to_string()
    }
}

/// `{ OnCalendar=daily ; next_elapse=... }` → "Ogni giorno".
pub fn describe_timer(calendar: &str, monotonic: &str) -> String {
    let mut parts = Vec::new();
    for entry in calendar.split('{').skip(1) {
        if let Some(v) = entry
            .split(';')
            .next()
            .and_then(|s| s.trim().strip_prefix("OnCalendar="))
        {
            parts.push(describe_calendar(v.trim()));
        }
    }
    for entry in monotonic.split('{').skip(1) {
        let first = entry.split(';').next().unwrap_or("").trim();
        if let Some((k, v)) = first.split_once('=') {
            let v = v.trim();
            parts.push(match k.trim() {
                "OnBootUSec" => tr!("{} after boot", v),
                "OnStartupUSec" => tr!("{} after the service manager started", v),
                "OnUnitActiveUSec" => tr!("Every {}", v),
                "OnUnitInactiveUSec" => tr!("{} after the last run", v),
                "OnActiveUSec" => tr!("{} after activation", v),
                other => format!("{other}={v}"),
            });
        }
    }
    if parts.is_empty() {
        "—".into()
    } else {
        parts.join("; ")
    }
}

fn describe_calendar(v: &str) -> String {
    match v {
        "minutely" | "*-*-* *:*:00" => tr!("Every minute").into(),
        "hourly" | "*-*-* *:00:00" => tr!("Every hour").into(),
        "daily" | "*-*-* 00:00:00" => tr!("Every day at midnight").into(),
        "weekly" | "Mon *-*-* 00:00:00" => tr!("Every week (Monday)").into(),
        "monthly" | "*-*-01 00:00:00" => tr!("Every month (day 1)").into(),
        "yearly" | "annually" | "*-01-01 00:00:00" => tr!("Every year").into(),
        "quarterly" => tr!("Every quarter").into(),
        _ => {
            // "*-*-* 06,18:00:00" or "*-*-* 03:10:00"
            if let Some(time) = v.strip_prefix("*-*-* ") {
                let hm: Vec<&str> = time.split(':').collect();
                if hm.len() >= 2 && !hm[0].contains(['*', '/']) && !hm[1].contains(['*', '/', ','])
                {
                    return tr!("Every day at {}:{}", hm[0], hm[1]);
                }
            }
            tr!("Calendar: {}", v)
        }
    }
}

fn cron_jobs() -> Vec<Job> {
    let mut jobs = Vec::new();
    let mut files: Vec<(String, bool)> = vec![("/etc/crontab".into(), true)];
    if let Ok(rd) = fs::read_dir("/etc/cron.d") {
        let mut v: Vec<_> = rd
            .flatten()
            .map(|e| e.path().display().to_string())
            .collect();
        v.sort();
        files.extend(v.into_iter().map(|p| (p, true)));
    }
    for (path, system) in files {
        if let Ok(text) = fs::read_to_string(&path) {
            jobs.extend(parse_crontab(&text, system, &path, "root"));
        }
    }
    if let Ok(text) = run("crontab", &["-l"]) {
        let me = std::env::var("USER").unwrap_or_default();
        jobs.extend(parse_crontab(&text, false, "crontab -l", &me));
    }
    for (dir, label) in [
        ("/etc/cron.hourly", tr!("Every hour")),
        ("/etc/cron.daily", tr!("Every day")),
        ("/etc/cron.weekly", tr!("Every week")),
        ("/etc/cron.monthly", tr!("Every month")),
    ] {
        if let Ok(rd) = fs::read_dir(dir) {
            let mut names: Vec<String> = rd
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| !n.starts_with('.') && n != "placeholder")
                .collect();
            names.sort();
            for n in names {
                jobs.push(Job {
                    kind: Kind::Cron,
                    name: n.clone(),
                    description: tr!("Scripts in {}", dir),
                    trigger: label.into(),
                    next: "—".into(),
                    last: "—".into(),
                    action: format!("{dir}/{n}"),
                    enabled: true,
                    source: dir.into(),
                    user: "root".into(),
                });
            }
        }
    }
    jobs
}

/// Parses a crontab. System crontabs have an extra "user" column.
pub fn parse_crontab(text: &str, system: bool, source: &str, default_user: &str) -> Vec<Job> {
    let mut jobs = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let first = line.split_whitespace().next().unwrap_or("");
        if first.contains('=') && !first.starts_with('@') {
            continue; // environment assignment
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (spec, rest): (String, Vec<&str>) = if first.starts_with('@') {
            (first.to_string(), fields[1..].to_vec())
        } else if fields.len() >= 6 {
            (fields[..5].join(" "), fields[5..].to_vec())
        } else {
            continue;
        };
        let (user, cmd) = if system && rest.len() > 1 {
            (rest[0].to_string(), rest[1..].join(" "))
        } else {
            (default_user.to_string(), rest.join(" "))
        };
        if cmd.is_empty() {
            continue;
        }
        // cron.daily & co. are run through run-parts: listed separately.
        if cmd.contains("run-parts") || cmd.contains("anacron") {
            continue;
        }
        let short = cmd
            .split_whitespace()
            .find(|w| w.starts_with('/') || !w.contains('='))
            .unwrap_or(&cmd)
            .rsplit('/')
            .next()
            .unwrap_or(&cmd)
            .to_string();
        jobs.push(Job {
            kind: Kind::Cron,
            name: short,
            description: String::new(),
            trigger: describe_cron(&spec),
            next: "—".into(),
            last: "—".into(),
            action: cmd,
            enabled: true,
            source: source.into(),
            user,
        });
    }
    jobs
}

pub fn describe_cron(spec: &str) -> String {
    match spec {
        "@reboot" => return tr!("When the computer starts").into(),
        "@hourly" => return tr!("Every hour").into(),
        "@daily" | "@midnight" => return tr!("Every day at midnight").into(),
        "@weekly" => return tr!("Every week").into(),
        "@monthly" => return tr!("Every month").into(),
        "@yearly" | "@annually" => return tr!("Every year").into(),
        _ => {}
    }
    let f: Vec<&str> = spec.split_whitespace().collect();
    if f.len() != 5 {
        return spec.into();
    }
    let num = |s: &str| s.parse::<u32>().ok();
    match (f[0], f[1], f[2], f[3], f[4]) {
        ("*", "*", "*", "*", "*") => tr!("Every minute").into(),
        (m, "*", "*", "*", "*") if m.starts_with("*/") => tr!("Every {} minutes", &m[2..]),
        (m, "*", "*", "*", "*") if num(m).is_some() => tr!("Every hour at minute {}", m),
        (m, h, "*", "*", "*") if num(m).is_some() && num(h).is_some() => {
            tr!(
                "Every day at {}:{}",
                format!("{:02}", num(h).unwrap()),
                format!("{:02}", num(m).unwrap())
            )
        }
        (m, h, "*", "*", d) if num(m).is_some() && num(h).is_some() => {
            let day = match d {
                "0" | "7" => tr!("Sunday"),
                "1" => tr!("Monday"),
                "2" => tr!("Tuesday"),
                "3" => tr!("Wednesday"),
                "4" => tr!("Thursday"),
                "5" => tr!("Friday"),
                "6" => tr!("Saturday"),
                other => other,
            };
            tr!(
                "Every {} at {}:{}",
                day,
                format!("{:02}", num(h).unwrap()),
                format!("{:02}", num(m).unwrap())
            )
        }
        _ => format!("Cron: {spec}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_schedules_in_words() {
        assert_eq!(describe_cron("30 3 * * *"), "Every day at 03:30");
        assert_eq!(describe_cron("*/5 * * * *"), "Every 5 minutes");
        assert_eq!(describe_cron("0 9 * * 1"), "Every Monday at 09:00");
        assert_eq!(describe_cron("@reboot"), "When the computer starts");
        assert_eq!(
            describe_timer("{ OnCalendar=daily ; next_elapse=x }", ""),
            "Every day at midnight"
        );
        assert_eq!(
            describe_timer("", "{ OnBootUSec=15min ; next_elapse=x }"),
            "15min after boot"
        );
    }

    #[test]
    fn parses_system_crontab() {
        let text = "SHELL=/bin/sh\n# comment\n17 * * * * root cd / && run-parts --report /etc/cron.hourly\n30 2 * * * root /usr/local/bin/backup.sh --full\n";
        let jobs = parse_crontab(text, true, "/etc/crontab", "root");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].name, "backup.sh");
        assert_eq!(jobs[0].user, "root");
        assert_eq!(jobs[0].trigger, "Every day at 02:30");
    }

    #[test]
    fn parses_systemctl_show() {
        let out = "Id=fstrim.timer\nDescription=Discard unused blocks once a week\nUnit=fstrim.service\nNextElapseUSecRealtime=Mon 2026-12-07 00:46:38 CET\nLastTriggerUSec=n/a\nTimersCalendar={ OnCalendar=weekly ; next_elapse=Mon 2026-12-07 }\nTimersMonotonic=\nUnitFileState=enabled\n\nId=apt-daily.timer\nUnit=apt-daily.service\nUnitFileState=disabled\n";
        let jobs = parse_show(out, Kind::Timer);
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].trigger, "Every week (Monday)");
        assert_eq!(jobs[0].last, "—");
        assert!(jobs[0].enabled);
        assert!(!jobs[1].enabled);
    }
}
