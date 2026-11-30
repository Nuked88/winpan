//! "Local Users and Groups": read from /etc/passwd and /etc/group, changed with the
//! standard tools (useradd, usermod, gpasswd, …) run as administrator through pkexec.

use std::fs;

#[derive(Clone, Debug, Default)]
pub struct User {
    pub name: String,
    pub uid: u32,
    pub full_name: String,
    pub home: String,
    pub shell: String,
    pub primary_group: String,
    pub groups: Vec<String>,
    pub is_admin: bool,
    pub system: bool,
    pub can_login: bool,
    /// Locked by an administrator ("Account is disabled" in Windows).
    pub disabled: bool,
}

impl User {
    /// root and the person running WinPan: deleting, disabling or demoting them could
    /// lock everyone out of the computer.
    pub fn protected(&self) -> bool {
        self.uid == 0 || Some(self.uid) == current_uid()
    }

    pub fn account_type(&self) -> &'static str {
        if self.uid == 0 {
            tr!("Super administrator (root)")
        } else if self.system {
            tr!("System account")
        } else if self.is_admin {
            tr!("Administrator")
        } else {
            tr!("Standard user")
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub name: String,
    pub gid: u32,
    pub members: Vec<String>,
    pub system: bool,
}

impl Group {
    /// What a well-known group lets its members do, in plain words.
    pub fn description(&self) -> &'static str {
        match self.name.as_str() {
            "sudo" | "wheel" | "admin" => {
                tr!("Administrators: can use sudo and change the system")
            }
            "adm" => tr!("Read system logs"),
            "systemd-journal" => tr!("Read all events (journald)"),
            "lpadmin" => tr!("Manage printers"),
            "lp" => tr!("Use printers"),
            "plugdev" => tr!("Access removable devices"),
            "audio" => tr!("Direct access to audio devices"),
            "video" => tr!("Direct access to the graphics card and webcam"),
            "render" => tr!("Graphics acceleration (GPU)"),
            "input" => tr!("Direct access to keyboards, mice and controllers"),
            "dialout" | "uucp" => tr!("Serial ports and modems"),
            "cdrom" | "optical" => tr!("CD/DVD drives"),
            "docker" => tr!("Use Docker without sudo"),
            "libvirt" | "libvirtd" => tr!("Manage virtual machines"),
            "kvm" => tr!("Hardware virtualization (KVM)"),
            "sambashare" => tr!("Share folders on the network (Samba)"),
            "netdev" => tr!("Network configuration"),
            "bluetooth" => tr!("Bluetooth access"),
            "storage" | "disk" => tr!("Direct access to disks"),
            "users" => tr!("System users"),
            "games" => tr!("Games installed for everyone"),
            "vboxusers" => tr!("Use VirtualBox"),
            "wireshark" => tr!("Capture network traffic"),
            "dip" => tr!("Dial-up connections"),
            _ if self.system => tr!("System group"),
            _ => "",
        }
    }
}

pub struct Accounts {
    pub users: Vec<User>,
    pub groups: Vec<Group>,
}

impl Accounts {
    /// The group that gives administrator rights on this distribution.
    pub fn admin_group(&self) -> Option<&str> {
        ["sudo", "wheel", "admin"]
            .into_iter()
            .find(|n| self.groups.iter().any(|g| g.name == *n))
    }

    /// Groups that are some user's primary group cannot be deleted.
    pub fn is_primary_group(&self, group: &str) -> bool {
        self.users.iter().any(|u| u.primary_group == group)
    }
}

fn is_admin_group(g: &str) -> bool {
    matches!(g, "sudo" | "wheel" | "admin")
}

pub fn load() -> Result<Accounts, String> {
    if crate::demo::enabled() {
        return Ok(crate::demo::accounts());
    }
    let passwd =
        fs::read_to_string("/etc/passwd").map_err(|e| tr!("Cannot read /etc/passwd: {}", e))?;
    let group = fs::read_to_string("/etc/group").unwrap_or_default();
    let mut a = parse(&passwd, &group, &login_defs_uid_min());
    let locked = locked_users();
    for u in &mut a.users {
        if locked.contains(&u.name) {
            u.disabled = true;
            u.can_login = false;
        }
    }
    Ok(a)
}

/// Name of the person running WinPan.
pub fn current_user_name() -> Option<String> {
    let uid = current_uid()?.to_string();
    let passwd = fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() > 2 && f[2] == uid).then(|| f[0].to_string())
    })
}

/// Whether /etc/group lists the current user as a member of `group`.
pub fn current_user_in_group(group: &str) -> bool {
    let (Some(me), Ok(text)) = (current_user_name(), fs::read_to_string("/etc/group")) else {
        return false;
    };
    text.lines().any(|l| {
        let f: Vec<&str> = l.split(':').collect();
        f.len() > 3 && f[0] == group && f[3].split(',').any(|m| m == me)
    })
}

/// UID of the person running WinPan.
pub fn current_uid() -> Option<u32> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find_map(|l| l.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Locked accounts. /etc/shadow is readable only by root, so ask AccountsService
/// (present on GNOME, KDE, Cinnamon, …); without it every account shows as enabled.
fn locked_users() -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    if let Ok(shadow) = fs::read_to_string("/etc/shadow") {
        for l in shadow.lines() {
            let f: Vec<&str> = l.split(':').collect();
            let locked_pw = f
                .get(1)
                .is_some_and(|p| p.starts_with('!') && *p != "!" && *p != "!*");
            let expired = f.get(7).is_some_and(|e| *e == "1");
            if locked_pw || expired {
                out.insert(f[0].to_string());
            }
        }
        return out;
    }
    let _ = zbus::block_on(async {
        let conn = zbus::Connection::system().await?;
        let reply = conn
            .call_method(
                Some("org.freedesktop.Accounts"),
                "/org/freedesktop/Accounts",
                Some("org.freedesktop.Accounts"),
                "ListCachedUsers",
                &(),
            )
            .await?;
        let paths: Vec<zbus::OwnedObjectPath> = reply.body().deserialize()?;
        for p in paths {
            let get = |prop: &'static str| {
                let conn = &conn;
                let p = &p;
                async move {
                    let r = conn
                        .call_method(
                            Some("org.freedesktop.Accounts"),
                            p.as_str(),
                            Some("org.freedesktop.DBus.Properties"),
                            "Get",
                            &("org.freedesktop.Accounts.User", prop),
                        )
                        .await?;
                    r.body().deserialize::<zbus::OwnedVariant>()
                }
            };
            let locked = get("Locked")
                .await
                .ok()
                .and_then(|v| bool::try_from(&*v).ok());
            let name = get("UserName")
                .await
                .ok()
                .and_then(|v| <&str>::try_from(&*v).ok().map(str::to_string));
            if let (Some(true), Some(n)) = (locked, name) {
                out.insert(n);
            }
        }
        Ok::<(), zbus::Error>(())
    });
    out
}

// ------------------------------------------------------------------ changes

/// One change to accounts. Several are applied together, with a single password prompt.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    CreateUser {
        name: String,
        full_name: String,
        admin_group: Option<String>,
    },
    DeleteUser {
        name: String,
        remove_home: bool,
    },
    SetFullName {
        name: String,
        full_name: String,
    },
    /// Sets the password; it is passed on standard input, never on the command line.
    SetPassword {
        name: String,
        password: String,
    },
    SetEnabled {
        name: String,
        enabled: bool,
    },
    AddToGroup {
        user: String,
        group: String,
    },
    RemoveFromGroup {
        user: String,
        group: String,
    },
    CreateGroup {
        name: String,
    },
    DeleteGroup {
        name: String,
    },
}

/// Names the tools accept: lowercase letter or _, then letters, digits, _ and -.
pub fn valid_name(name: &str) -> bool {
    let mut c = name.chars();
    name.len() <= 32
        && c.next().is_some_and(|f| f.is_ascii_lowercase() || f == '_')
        && c.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-')
}

/// Full names go in a ':'-separated file with ',' sub-fields.
pub fn valid_full_name(s: &str) -> bool {
    !s.contains([':', ',', '\n', '='])
}

/// Quotes a word for `sh -c`.
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The shell commands for a list of changes, and what goes on standard input.
pub fn script(ops: &[Op]) -> (String, String) {
    let mut lines = vec!["set -e".to_string()];
    let mut stdin = String::new();
    let shell = ["/bin/bash", "/usr/bin/bash", "/bin/sh"]
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())
        .unwrap_or("/bin/sh");
    for op in ops {
        let q = quote;
        lines.push(match op {
            Op::CreateUser {
                name,
                full_name,
                admin_group,
            } => {
                let mut l = format!(
                    "useradd -m -s {} -c {} -- {}",
                    q(shell),
                    q(full_name),
                    q(name)
                );
                if let Some(g) = admin_group {
                    l.push_str(&format!("\ngpasswd -a {} {} >/dev/null", q(name), q(g)));
                }
                l
            }
            Op::DeleteUser { name, remove_home } => format!(
                "userdel {}-- {}",
                if *remove_home { "-r " } else { "" },
                q(name)
            ),
            Op::SetFullName { name, full_name } => {
                format!("usermod -c {} -- {}", q(full_name), q(name))
            }
            Op::SetPassword { name, password } => {
                stdin.push_str(&format!("{name}:{password}\n"));
                continue;
            }
            // Lock the password and expire the account (this also stops SSH keys).
            Op::SetEnabled {
                name,
                enabled: false,
            } => format!("usermod -L -e 1 -- {}", q(name)),
            Op::SetEnabled {
                name,
                enabled: true,
            } => format!("usermod -U -e '' -- {}", q(name)),
            Op::AddToGroup { user, group } => {
                format!("gpasswd -a {} {} >/dev/null", q(user), q(group))
            }
            Op::RemoveFromGroup { user, group } => {
                format!("gpasswd -d {} {} >/dev/null", q(user), q(group))
            }
            Op::CreateGroup { name } => format!("groupadd -- {}", q(name)),
            Op::DeleteGroup { name } => format!("groupdel -- {}", q(name)),
        });
    }
    if !stdin.is_empty() {
        lines.push("chpasswd".into());
    }
    (lines.join("\n"), stdin)
}

/// Applies the changes as administrator. The desktop asks for the password once.
pub fn apply(ops: &[Op]) -> Result<(), String> {
    if ops.is_empty() {
        return Ok(());
    }
    if crate::demo::enabled() {
        return Err(tr!("Demo mode: the changes were not applied.").into());
    }
    let (script, stdin) = script(ops);
    let as_root = current_uid() == Some(0);
    let mut cmd = if as_root {
        std::process::Command::new("/bin/sh")
    } else {
        let mut c = std::process::Command::new("pkexec");
        c.arg("/bin/sh");
        c
    };
    cmd.arg("-c")
        .arg(&script)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            tr!("pkexec is not installed: it is needed to ask for the administrator password.")
                .to_string()
        } else {
            tr!("Cannot run {}: {}", "pkexec", e)
        }
    })?;
    if let Some(mut si) = child.stdin.take() {
        use std::io::Write;
        let _ = si.write_all(stdin.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    // pkexec: 126 = dialog dismissed, 127 = not authorized.
    let hint = match out.status.code() {
        Some(126) | Some(127) if !as_root => {
            tr!("Authorization denied or cancelled: the administrator password is required.")
        }
        _ if err.contains("currently used by process")
            || err.contains("is currently logged in") =>
        {
            tr!("The user is signed in right now: sign them out first.")
        }
        _ if err.contains("already exists") => tr!("That name is already in use."),
        _ if err.contains("primary group") => {
            tr!("The group is the main group of a user and cannot be deleted.")
        }
        _ if err.contains("BAD PASSWORD") || err.contains("chpasswd") => {
            tr!("The password was not accepted by the system rules.")
        }
        _ => tr!("The operation failed."),
    };
    Err(tr!("{}\n\nTechnical details: {}", hint, err))
}

fn login_defs_uid_min() -> (u32, u32) {
    let text = fs::read_to_string("/etc/login.defs").unwrap_or_default();
    let get = |k: &str, d: u32| {
        text.lines()
            .find_map(|l| {
                let mut it = l.split_whitespace();
                (it.next() == Some(k)).then(|| it.next()?.parse().ok())?
            })
            .unwrap_or(d)
    };
    (get("UID_MIN", 1000), get("UID_MAX", 60000))
}

pub fn parse(passwd: &str, group: &str, (uid_min, uid_max): &(u32, u32)) -> Accounts {
    let mut groups: Vec<Group> = group
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            if f.len() < 4 {
                return None;
            }
            let gid: u32 = f[2].parse().ok()?;
            Some(Group {
                name: f[0].to_string(),
                gid,
                members: f[3]
                    .split(',')
                    .filter(|m| !m.is_empty())
                    .map(str::to_string)
                    .collect(),
                system: gid < *uid_min || gid > *uid_max,
            })
        })
        .collect();

    let mut users: Vec<User> = passwd
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            if f.len() < 7 {
                return None;
            }
            let uid: u32 = f[2].parse().ok()?;
            let gid: u32 = f[3].parse().ok()?;
            let shell = f[6].to_string();
            let can_login =
                !shell.ends_with("nologin") && !shell.ends_with("false") && !shell.is_empty();
            Some(User {
                name: f[0].to_string(),
                uid,
                full_name: f[4].split(',').next().unwrap_or("").to_string(),
                home: f[5].to_string(),
                shell,
                primary_group: groups
                    .iter()
                    .find(|g| g.gid == gid)
                    .map(|g| g.name.clone())
                    .unwrap_or_else(|| gid.to_string()),
                system: uid != 0 && (uid < *uid_min || uid > *uid_max),
                can_login,
                ..Default::default()
            })
        })
        .collect();

    for u in &mut users {
        let mut gs: Vec<String> = vec![u.primary_group.clone()];
        for g in &groups {
            if g.members.contains(&u.name) && !gs.contains(&g.name) {
                gs.push(g.name.clone());
            }
        }
        u.is_admin = u.uid == 0 || gs.iter().any(|g| is_admin_group(g));
        u.groups = gs;
    }
    // Users whose primary group is a group are members of it too.
    for g in &mut groups {
        for u in &users {
            if u.primary_group == g.name && !g.members.contains(&u.name) && !u.system {
                g.members.push(u.name.clone());
            }
        }
    }
    users.sort_by_key(|u| (u.system, u.uid));
    groups.sort_by(|a, b| a.name.cmp(&b.name));
    Accounts { users, groups }
}

/// Opens the desktop's own "Users" settings, where accounts can be changed safely.
pub fn open_settings() -> Result<(), String> {
    let candidates: [(&str, &[&str]); 5] = [
        ("gnome-control-center", &["users"]),
        ("systemsettings", &["kcm_users"]),
        ("cinnamon-settings", &["users"]),
        ("mate-users-admin", &[]),
        ("users-admin", &[]),
    ];
    for (cmd, args) in candidates {
        if std::process::Command::new(cmd).args(args).spawn().is_ok() {
            return Ok(());
        }
    }
    Err(tr!("Could not find the account settings of this desktop.").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_names_like_useradd() {
        assert!(valid_name("anna"));
        assert!(valid_name("_svc-1"));
        assert!(!valid_name("Anna"));
        assert!(!valid_name("1anna"));
        assert!(!valid_name("anna;rm"));
        assert!(!valid_name(""));
        assert!(valid_full_name("Anna Rossi"));
        assert!(!valid_full_name("a:b"));
    }

    #[test]
    fn builds_a_safe_script() {
        let (script, stdin) = script(&[
            Op::CreateUser {
                name: "anna".into(),
                full_name: "Anna D'Amico".into(),
                admin_group: Some("sudo".into()),
            },
            Op::SetPassword {
                name: "anna".into(),
                password: "s3cret 'x'".into(),
            },
            Op::RemoveFromGroup {
                user: "anna".into(),
                group: "docker".into(),
            },
        ]);
        assert!(script.starts_with("set -e\n"));
        assert!(script.contains("-c 'Anna D'\\''Amico' -- 'anna'"));
        assert!(script.contains("gpasswd -a 'anna' 'sudo'"));
        assert!(script.contains("gpasswd -d 'anna' 'docker'"));
        assert!(script.ends_with("\nchpasswd"));
        // The password never appears in the command line.
        assert!(!script.contains("s3cret"));
        assert_eq!(stdin, "anna:s3cret 'x'\n");
    }

    #[test]
    fn classifies_users_like_windows() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\ndaemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin\nmanuel:x:1000:1000:Manuel,,,:/home/manuel:/bin/bash\nguest:x:1001:1001::/home/guest:/bin/bash\n";
        let group = "root:x:0:\nsudo:x:27:manuel\nmanuel:x:1000:\nguest:x:1001:\ndocker:x:999:manuel,guest\n";
        let a = parse(passwd, group, &(1000, 60000));
        let m = a.users.iter().find(|u| u.name == "manuel").unwrap();
        assert_eq!(m.full_name, "Manuel");
        assert_eq!(m.account_type(), "Administrator");
        assert!(m.groups.contains(&"docker".to_string()));
        let o = a.users.iter().find(|u| u.name == "guest").unwrap();
        assert_eq!(o.account_type(), "Standard user");
        let d = a.users.iter().find(|u| u.name == "daemon").unwrap();
        assert!(d.system && !d.can_login);
        let docker = a.groups.iter().find(|g| g.name == "docker").unwrap();
        assert_eq!(docker.description(), "Use Docker without sudo");
    }
}
