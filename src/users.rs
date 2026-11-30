//! "Utenti e gruppi locali": read from /etc/passwd and /etc/group (read only).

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
}

impl User {
    pub fn account_type(&self) -> &'static str {
        if self.uid == 0 {
            "Super amministratore (root)"
        } else if self.system {
            "Account di sistema"
        } else if self.is_admin {
            "Amministratore"
        } else {
            "Utente standard"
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
                "Amministratori: possono usare sudo e modificare il sistema"
            }
            "adm" => "Lettura dei registri di sistema",
            "systemd-journal" => "Lettura di tutti gli eventi (journald)",
            "lpadmin" => "Gestione delle stampanti",
            "lp" => "Uso delle stampanti",
            "plugdev" => "Accesso ai dispositivi rimovibili",
            "audio" => "Accesso diretto ai dispositivi audio",
            "video" => "Accesso diretto alla scheda video e webcam",
            "render" => "Accelerazione grafica (GPU)",
            "input" => "Accesso diretto a tastiere, mouse e controller",
            "dialout" | "uucp" => "Porte seriali e modem",
            "cdrom" | "optical" => "Unità CD/DVD",
            "docker" => "Usare Docker senza sudo",
            "libvirt" | "libvirtd" => "Gestione delle macchine virtuali",
            "kvm" => "Virtualizzazione hardware (KVM)",
            "sambashare" => "Condividere cartelle in rete (Samba)",
            "netdev" => "Configurazione della rete",
            "bluetooth" => "Accesso al Bluetooth",
            "storage" | "disk" => "Accesso diretto ai dischi",
            "users" => "Utenti del sistema",
            "games" => "Giochi installati per tutti",
            "vboxusers" => "Usare VirtualBox",
            "wireshark" => "Catturare il traffico di rete",
            "dip" => "Connessioni dial-up",
            _ if self.system => "Gruppo di sistema",
            _ => "",
        }
    }
}

pub struct Accounts {
    pub users: Vec<User>,
    pub groups: Vec<Group>,
}

fn is_admin_group(g: &str) -> bool {
    matches!(g, "sudo" | "wheel" | "admin")
}

pub fn load() -> Result<Accounts, String> {
    if crate::demo::enabled() {
        return Ok(crate::demo::accounts());
    }
    let passwd = fs::read_to_string("/etc/passwd")
        .map_err(|e| format!("Impossibile leggere /etc/passwd: {e}"))?;
    let group = fs::read_to_string("/etc/group").unwrap_or_default();
    Ok(parse(&passwd, &group, &login_defs_uid_min()))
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
    Err("Non ho trovato le impostazioni degli account di questo desktop.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_users_like_windows() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\ndaemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin\nmanuel:x:1000:1000:Manuel,,,:/home/manuel:/bin/bash\nospite:x:1001:1001::/home/ospite:/bin/bash\n";
        let group = "root:x:0:\nsudo:x:27:manuel\nmanuel:x:1000:\nospite:x:1001:\ndocker:x:999:manuel,ospite\n";
        let a = parse(passwd, group, &(1000, 60000));
        let m = a.users.iter().find(|u| u.name == "manuel").unwrap();
        assert_eq!(m.full_name, "Manuel");
        assert_eq!(m.account_type(), "Amministratore");
        assert!(m.groups.contains(&"docker".to_string()));
        let o = a.users.iter().find(|u| u.name == "ospite").unwrap();
        assert_eq!(o.account_type(), "Utente standard");
        let d = a.users.iter().find(|u| u.name == "daemon").unwrap();
        assert!(d.system && !d.can_login);
        let docker = a.groups.iter().find(|g| g.name == "docker").unwrap();
        assert_eq!(docker.description(), "Usare Docker senza sudo");
    }
}
