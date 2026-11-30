//! Shortcut in the menu that opens with a right-click on the desktop's applications button,
//! the Linux counterpart of the Windows Start button's Win+X menu (where "Computer
//! Management" lives). Supported: Dash to Panel (GNOME), which reads two string lists,
//! `show-apps-button-context-menu-commands` and `-titles`, every time the menu opens.

use std::path::{Path, PathBuf};
use std::process::Command;

const DTP_SCHEMA: &str = "org.gnome.shell.extensions.dash-to-panel";
const DTP_UUID: &str = "dash-to-panel@jderose9.github.com";
const COMMANDS: &str = "show-apps-button-context-menu-commands";
const TITLES: &str = "show-apps-button-context-menu-titles";

/// gsettings, pointed at the extension's own schemas when they are not installed system-wide
/// (extensions installed from extensions.gnome.org keep them in their folder).
struct Gsettings {
    schemadir: Option<PathBuf>,
}

impl Gsettings {
    fn cmd(&self) -> Command {
        let mut c = Command::new("gsettings");
        if let Some(d) = &self.schemadir {
            c.arg("--schemadir").arg(d);
        }
        c
    }

    fn get(&self, key: &str) -> Option<Vec<String>> {
        let out = self.cmd().args(["get", DTP_SCHEMA, key]).output().ok()?;
        out.status
            .success()
            .then(|| parse_strv(&String::from_utf8_lossy(&out.stdout)))
            .flatten()
    }

    fn set(&self, key: &str, v: &[String]) -> bool {
        self.cmd()
            .args(["set", DTP_SCHEMA, key, &format_strv(v)])
            .output()
            .is_ok_and(|o| o.status.success())
    }
}

fn dash_to_panel() -> Option<Gsettings> {
    let mut dirs: Vec<Option<PathBuf>> = vec![None];
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.map(|h| h.join(".local/share")));
    for base in data
        .into_iter()
        .chain(["/usr/share".into(), "/usr/local/share".into()])
    {
        let d = base
            .join("gnome-shell/extensions")
            .join(DTP_UUID)
            .join("schemas");
        if d.join("gschemas.compiled").exists() {
            dirs.push(Some(d));
        }
    }
    dirs.into_iter()
        .map(|schemadir| Gsettings { schemadir })
        .find(|g| g.get(COMMANDS).is_some() && g.get(TITLES).is_some())
}

/// Parses gsettings' text form of a string list: `@as []` or `['a', "b's"]`.
fn parse_strv(s: &str) -> Option<Vec<String>> {
    let s = s.trim().trim_start_matches("@as").trim();
    let inner = s.strip_prefix('[')?.strip_suffix(']')?;
    let mut out = vec![];
    let mut chars = inner.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| c.is_whitespace() || *c == ',') {
            chars.next();
        }
        let Some(q) = chars.next() else {
            return Some(out);
        };
        if q != '\'' && q != '"' {
            return None;
        }
        let mut item = String::new();
        loop {
            match chars.next()? {
                '\\' => item.push(chars.next()?),
                c if c == q => break,
                c => item.push(c),
            }
        }
        out.push(item);
    }
}

fn format_strv(v: &[String]) -> String {
    let items: Vec<String> = v
        .iter()
        .map(|s| format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'")))
        .collect();
    format!("[{}]", items.join(", "))
}

/// Entries that run WinPan (whatever its path).
fn is_ours(cmd: &str) -> bool {
    cmd.split(' ')
        .next()
        .is_some_and(|p| p.rsplit('/').next() == Some("winpan"))
}

/// Adds "Computer Management" to the applications button's right-click menu. Returns
/// whether a supported menu was found.
pub fn add_shortcut(program: &Path) -> bool {
    let Some(g) = dash_to_panel() else {
        return false;
    };
    let (Some(mut cmds), Some(mut titles)) = (g.get(COMMANDS), g.get(TITLES)) else {
        return false;
    };
    // The two lists go in pairs; drop an older WinPan entry first.
    if cmds.len() == titles.len() {
        let keep: Vec<bool> = cmds.iter().map(|c| !is_ours(c)).collect();
        let mut k = keep.iter();
        cmds.retain(|_| *k.next().unwrap());
        let mut k = keep.iter();
        titles.retain(|_| *k.next().unwrap());
    } else {
        // Dash to Panel ignores mismatched lists anyway: start them again.
        cmds.clear();
        titles.clear();
    }
    // Commands are split on spaces, so a path with spaces cannot be used.
    let program = program.to_string_lossy();
    if program.contains(' ') {
        return false;
    }
    cmds.push(program.into_owned());
    titles.push(crate::i18n::t("Computer Management").to_string());
    // Titles first: lists of different length are ignored until both are written.
    g.set(TITLES, &titles) && g.set(COMMANDS, &cmds)
}

/// `None` without a supported menu, otherwise whether WinPan is in it.
pub fn has_shortcut() -> Option<bool> {
    let g = dash_to_panel()?;
    Some(g.get(COMMANDS)?.iter().any(|c| is_ours(c)))
}

/// Removes what `add_shortcut` added.
pub fn remove_shortcut() {
    let Some(g) = dash_to_panel() else {
        return;
    };
    let (Some(cmds), Some(titles)) = (g.get(COMMANDS), g.get(TITLES)) else {
        return;
    };
    if cmds.len() != titles.len() || !cmds.iter().any(|c| is_ours(c)) {
        return;
    }
    let (c, t): (Vec<String>, Vec<String>) = cmds
        .into_iter()
        .zip(titles)
        .filter(|(c, _)| !is_ours(c))
        .unzip();
    g.set(COMMANDS, &c);
    g.set(TITLES, &t);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_gsettings_lists() {
        assert_eq!(parse_strv("@as []\n"), Some(vec![]));
        assert_eq!(
            parse_strv("['/home/a/.local/bin/winpan', \"it's\"]"),
            Some(vec!["/home/a/.local/bin/winpan".into(), "it's".into()])
        );
        let v = vec!["a b".to_string(), "it's".to_string()];
        assert_eq!(parse_strv(&format_strv(&v)), Some(v));
        assert!(is_ours("/usr/local/bin/winpan"));
        assert!(!is_ours("gnome-disks"));
    }
}
