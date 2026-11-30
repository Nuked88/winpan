//! `winpan --install`: puts WinPan where the desktop finds it (binary, menu entry, icon),
//! so a single downloaded file is all that is needed. `--system` installs for every user
//! (through pkexec), `--uninstall` removes what was installed.

use std::fs;
use std::path::{Path, PathBuf};

const ICON: &str = include_str!("../assets/winpan.svg");

/// Where the files go.
struct Places {
    bin: PathBuf,
    desktop: PathBuf,
    icon: PathBuf,
}

fn places(system: bool) -> Result<Places, String> {
    if system {
        return Ok(Places {
            bin: "/usr/local/bin/winpan".into(),
            desktop: "/usr/share/applications/winpan.desktop".into(),
            icon: "/usr/share/icons/hicolor/scalable/apps/winpan.svg".into(),
        });
    }
    let home = PathBuf::from(std::env::var("HOME").map_err(|_| tr!("HOME is not set."))?);
    let data = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|d| d.starts_with('/'))
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    Ok(Places {
        bin: home.join(".local/bin/winpan"),
        desktop: data.join("applications/winpan.desktop"),
        icon: data.join("icons/hicolor/scalable/apps/winpan.svg"),
    })
}

/// The menu entry, with the name in every language WinPan speaks.
fn desktop_entry(exec: &Path) -> String {
    use crate::i18n::Lang;
    let mut s = String::from("[Desktop Entry]\nType=Application\nName=Computer Management\n");
    for l in Lang::ALL.into_iter().filter(|l| *l != Lang::En) {
        s.push_str(&format!(
            "Name[{}]={}\n",
            l.code(),
            crate::i18n::t_in(l, "Computer Management")
        ));
    }
    s.push_str("GenericName=WinPan\nComment=Devices, services, events, disks and accounts, Windows-style\n");
    for l in Lang::ALL.into_iter().filter(|l| *l != Lang::En) {
        s.push_str(&format!(
            "Comment[{}]={}\n",
            l.code(),
            crate::i18n::t_in(
                l,
                "Devices, services, events, disks and accounts, Windows-style"
            )
        ));
    }
    s.push_str(&format!(
        "Exec={}\nIcon=winpan\nTerminal=false\nCategories=System;Settings;Monitor;\n\
         Keywords=compmgmt;device manager;services;events;log;disks;users;groups;\n\
         StartupWMClass=winpan\n",
        exec.display()
    ));
    s
}

fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

fn refresh_caches(p: &Places) {
    if let Some(dir) = p.desktop.parent() {
        let _ = std::process::Command::new("update-desktop-database")
            .arg(dir)
            .output();
    }
    if let Some(theme) = p.icon.ancestors().nth(3) {
        let _ = std::process::Command::new("gtk-update-icon-cache")
            .args(["-q", "-t", "-f"])
            .arg(theme)
            .output();
    }
}

/// Installs for the current user, or for everyone with `system` (asks for the password).
pub fn install(system: bool) -> Result<String, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if system && crate::users::current_uid() != Some(0) {
        // Run this same command again as administrator.
        let out = std::process::Command::new("pkexec")
            .arg(&me)
            .args(["--install", "--system"])
            .status()
            .map_err(|e| tr!("Cannot run {}: {}", "pkexec", e))?;
        return if out.success() {
            // The taskbar menu belongs to this user's desktop, not to root's.
            let mut msg = tr!("WinPan was installed for all users.").to_string();
            if crate::menus::add_shortcut(&places(true)?.bin) {
                msg.push('\n');
                msg.push_str(tr!(
                    "Also added to the right-click menu of the applications button."
                ));
            }
            Ok(msg)
        } else {
            Err(
                tr!("Authorization denied or cancelled: the administrator password is required.")
                    .into(),
            )
        };
    }
    let p = places(system)?;
    if me != p.bin {
        let data = fs::read(&me).map_err(|e| format!("{}: {e}", me.display()))?;
        // Write next to it and rename, so a running copy is not overwritten in place.
        let tmp = p.bin.with_extension("new");
        write(&tmp, &data)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
        fs::rename(&tmp, &p.bin).map_err(|e| format!("{}: {e}", p.bin.display()))?;
    }
    write(&p.desktop, desktop_entry(&p.bin).as_bytes())?;
    write(&p.icon, ICON.as_bytes())?;
    refresh_caches(&p);
    let mut msg = tr!(
        "WinPan is installed: look for \"{}\" in the applications menu.\nProgram: {}",
        crate::i18n::t("Computer Management"),
        p.bin.display()
    );
    // Not as root: the taskbar menu belongs to the desktop of the person installing.
    if crate::users::current_uid() != Some(0) && crate::menus::add_shortcut(&p.bin) {
        msg.push('\n');
        msg.push_str(tr!(
            "Also added to the right-click menu of the applications button."
        ));
    }
    Ok(msg)
}

pub fn uninstall(system: bool) -> Result<String, String> {
    if system && crate::users::current_uid() != Some(0) {
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let ok = std::process::Command::new("pkexec")
            .arg(&me)
            .args(["--uninstall", "--system"])
            .status()
            .is_ok_and(|s| s.success());
        return if ok {
            crate::menus::remove_shortcut();
            Ok(tr!("WinPan was removed.").into())
        } else {
            Err(
                tr!("Authorization denied or cancelled: the administrator password is required.")
                    .into(),
            )
        };
    }
    let p = places(system)?;
    if crate::users::current_uid() != Some(0) {
        crate::menus::remove_shortcut();
    }
    for f in [&p.desktop, &p.icon, &p.bin] {
        let _ = fs::remove_file(f);
    }
    refresh_caches(&p);
    Ok(tr!("WinPan was removed.").into())
}

/// Adds the taskbar shortcut for an installed WinPan (for example from a .deb or .rpm,
/// which cannot change the desktop settings of each user).
pub fn add_taskbar_shortcut() -> bool {
    let program = [
        places(false).ok().map(|p| p.bin),
        Some("/usr/local/bin/winpan".into()),
    ]
    .into_iter()
    .flatten()
    .chain([PathBuf::from("/usr/bin/winpan")])
    .find(|p| p.exists());
    program.is_some_and(|p| crate::menus::add_shortcut(&p))
}

/// What WinPan could still add to the desktop: (applications menu, taskbar menu).
pub fn missing() -> (bool, bool) {
    (!installed(), crate::menus::has_shortcut() == Some(false))
}

/// Whether WinPan is already in the applications menu (for this user or for everyone).
pub fn installed() -> bool {
    [false, true]
        .into_iter()
        .filter_map(|s| places(s).ok())
        .any(|p| p.desktop.exists())
}

/// Handles `--install`, `--uninstall` (and `--system`). Returns true when one was given.
pub fn handle_args() -> bool {
    let args: Vec<String> = std::env::args().collect();
    let system = args.iter().any(|a| a == "--system");
    let r = if args.iter().any(|a| a == "--install") {
        install(system)
    } else if args.iter().any(|a| a == "--uninstall") {
        uninstall(system)
    } else {
        return false;
    };
    match r {
        Ok(m) => println!("{m}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_entry_is_translated() {
        let d = desktop_entry(Path::new("/home/a/.local/bin/winpan"));
        assert!(d.contains("Name=Computer Management\n"));
        assert!(d.contains("Name[it]=Gestione computer\n"));
        assert!(d.contains("Exec=/home/a/.local/bin/winpan\n"));
    }
}
