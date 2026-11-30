//! "Cartelle condivise": Samba (rete Windows) and NFS shares, read only.

use crate::util::run;
use std::fs;

#[derive(Clone, Debug, Default)]
pub struct Share {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub comment: String,
    pub access: String,
    pub source: String,
}

pub struct Shares {
    pub shares: Vec<Share>,
    pub samba_installed: bool,
    pub notes: Vec<String>,
}

pub fn load() -> Shares {
    if crate::demo::enabled() {
        return crate::demo::shares();
    }
    let mut shares = Vec::new();
    let mut notes = Vec::new();
    let samba_installed = std::path::Path::new("/etc/samba/smb.conf").exists();
    if let Ok(text) = fs::read_to_string("/etc/samba/smb.conf") {
        shares.extend(parse_smb_conf(&text, "/etc/samba/smb.conf"));
    }
    // Shares made from the file manager ("Local Network Share").
    match run("net", &["usershare", "info", "*"]) {
        Ok(out) => shares.extend(parse_smb_conf(&out, tr!("User share"))),
        Err(_) => {
            if let Ok(rd) = fs::read_dir("/var/lib/samba/usershares") {
                for e in rd.flatten() {
                    if let Ok(text) = fs::read_to_string(e.path()) {
                        let name = e.file_name().to_string_lossy().into_owned();
                        let body = format!("[{name}]\n{text}");
                        shares.extend(parse_smb_conf(&body, tr!("User share")));
                    }
                }
            }
        }
    }
    if let Ok(text) = fs::read_to_string("/etc/exports") {
        shares.extend(parse_exports(&text));
    }
    if !samba_installed {
        notes.push(
            tr!("Samba is not installed: this computer does not share folders with Windows PCs.")
                .into(),
        );
    }
    Shares {
        shares,
        samba_installed,
        notes,
    }
}

pub fn parse_smb_conf(text: &str, source: &str) -> Vec<Share> {
    let mut out: Vec<Share> = Vec::new();
    let mut cur: Option<Share> = None;
    let mut read_only = true;
    let mut guest = false;
    let finish = |s: Option<Share>, ro: bool, guest: bool, out: &mut Vec<Share>| {
        if let Some(mut s) = s {
            let mut a = if ro {
                tr!("Read only")
            } else {
                tr!("Read and write")
            }
            .to_string();
            if guest {
                a.push_str(tr!(", guest access"));
            }
            s.access = a;
            out.push(s);
        }
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            finish(cur.take(), read_only, guest, &mut out);
            let name = line[1..line.len() - 1].trim().to_string();
            read_only = true;
            guest = false;
            if name.eq_ignore_ascii_case("global") {
                continue;
            }
            let kind = if name == "printers" || name == "print$" {
                tr!("Printers (SMB)")
            } else {
                tr!("Windows network (SMB)")
            };
            cur = Some(Share {
                name,
                kind,
                source: source.into(),
                ..Default::default()
            });
            continue;
        }
        let Some(s) = cur.as_mut() else { continue };
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim().to_lowercase();
        let v = v.trim();
        let yes = matches!(v.to_lowercase().as_str(), "yes" | "true" | "1");
        match k.as_str() {
            "path" => s.path = v.into(),
            "comment" => s.comment = v.into(),
            "read only" | "readonly" => read_only = yes,
            "writable" | "writeable" | "write ok" => read_only = !yes,
            "guest ok" | "public" => guest = yes,
            "usershare_acl" => {
                if v.contains(":F") || v.contains(":f") {
                    read_only = false;
                }
            }
            "guest_ok" => guest = v == "y",
            _ => {}
        }
    }
    finish(cur, read_only, guest, &mut out);
    out
}

pub fn parse_exports(text: &str) -> Vec<Share> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let path = it.next()?.trim_matches('"').to_string();
            let clients: Vec<&str> = it.collect();
            let rw = clients.iter().any(|c| c.contains("rw"));
            Some(Share {
                name: path.rsplit('/').next().unwrap_or(&path).to_string(),
                path,
                kind: "NFS (Linux/Unix)",
                comment: clients.join(" "),
                access: if rw {
                    tr!("Read and write")
                } else {
                    tr!("Read only")
                }
                .into(),
                source: "/etc/exports".into(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_smb_conf_shares() {
        let conf = "[global]\n workgroup = WORKGROUP\n[Musica]\n path = /home/m/Musica\n comment = La mia musica\n read only = no\n guest ok = yes\n[printers]\n path = /var/spool/samba\n";
        let s = parse_smb_conf(conf, "smb.conf");
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].name, "Musica");
        assert_eq!(s[0].access, "Read and write, guest access");
        assert_eq!(s[1].kind, "Printers (SMB)");
        assert_eq!(s[1].access, "Read only");
    }

    #[test]
    fn parses_nfs_exports() {
        let s = parse_exports("# c\n/srv/dati 192.168.1.0/24(rw,sync)\n");
        assert_eq!(s[0].name, "dati");
        assert_eq!(s[0].access, "Read and write");
    }
}
