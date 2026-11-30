//! "Disk Management" — READ ONLY. Data comes from `lsblk --json`.
//! Nothing in this module (or anywhere in WinPan) formats, partitions or mounts.

use crate::util::run;
use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct Volume {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: u64,
    pub fstype: String,
    pub label: String,
    pub uuid: String,
    pub mountpoints: Vec<String>,
    pub fsused: Option<u64>,
    pub fsavail: Option<u64>,
    pub parttype: String,
    pub children: Vec<Volume>,
}

impl Volume {
    /// Windows-like "Volume" column: label, else mount point, else device.
    pub fn title(&self) -> String {
        if !self.label.is_empty() {
            format!("{} ({})", self.label, self.name)
        } else if let Some(m) = self.mountpoints.first() {
            format!("{} ({})", m, self.name)
        } else {
            self.name.clone()
        }
    }

    pub fn status(&self) -> String {
        let mut parts = vec![tr!("Healthy").to_string()];
        let pt = self.parttype.to_lowercase();
        if pt.contains("efi")
            || self
                .mountpoints
                .iter()
                .any(|m| m == "/boot/efi" || m == "/efi")
        {
            parts.push(tr!("EFI System Partition").into());
        }
        if self.mountpoints.iter().any(|m| m == "/") {
            parts.push(tr!("Boot (root /)").into());
        }
        if self.fstype == "swap" || pt.contains("swap") {
            parts.push(tr!("Page file (swap)").into());
        }
        if pt.contains("microsoft reserved") {
            parts.push(tr!("Microsoft reserved partition").into());
        }
        if pt.contains("recovery") {
            parts.push(tr!("Recovery partition").into());
        }
        if self.fstype == "crypto_LUKS" {
            parts.push(tr!("Encrypted (LUKS)").into());
        }
        if parts.len() == 1 && self.mountpoints.is_empty() && self.fstype.is_empty() {
            return tr!("Healthy (primary partition)").into();
        }
        if parts.len() == 1 {
            parts.push(tr!("Primary partition").into());
        }
        format!("{} ({})", parts[0], parts[1..].join(", "))
    }

    pub fn fs_display(&self) -> String {
        match self.fstype.as_str() {
            "" => String::new(),
            "vfat" => "FAT32".into(),
            "ntfs" | "ntfs3" => "NTFS".into(),
            "crypto_LUKS" => "LUKS".into(),
            other => other.to_string(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Disk {
    pub index: usize,
    pub volume: Volume,
    pub model: String,
    pub serial: String,
    pub transport: String,
    pub removable: bool,
    pub readonly: bool,
    pub table: String,
}

impl Disk {
    /// Partitions plus the unallocated tail, in disk order.
    pub fn segments(&self) -> Vec<Segment<'_>> {
        let mut v: Vec<Segment> = self.volume.children.iter().map(Segment::Part).collect();
        let used: u64 = self.volume.children.iter().map(|c| c.size).sum();
        if self.volume.children.is_empty() {
            if self.volume.fstype.is_empty() {
                v.push(Segment::Free(self.volume.size));
            } else {
                // A filesystem directly on the disk (no partition table).
                v.push(Segment::Part(&self.volume));
            }
        } else if self.volume.size > used + 16 * 1024 * 1024 {
            v.push(Segment::Free(self.volume.size - used));
        }
        v
    }

    pub fn kind_label(&self) -> &'static str {
        if self.volume.name.starts_with("sr") {
            "CD-ROM"
        } else if self.removable {
            tr!("Removable")
        } else {
            tr!("Basic")
        }
    }
}

pub enum Segment<'a> {
    Part(&'a Volume),
    Free(u64),
}

fn num(v: Option<&Value>) -> Option<u64> {
    match v? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

fn text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.trim().to_string(),
        _ => String::new(),
    }
}

fn boolish(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "1",
        Some(Value::Number(n)) => n.as_u64() == Some(1),
        _ => false,
    }
}

fn parse_volume(v: &Value) -> Volume {
    let mountpoints = match v.get("mountpoints") {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|m| m.as_str().map(str::to_string))
            .collect(),
        _ => {
            let m = text(v.get("mountpoint"));
            if m.is_empty() { vec![] } else { vec![m] }
        }
    };
    Volume {
        name: text(v.get("name")),
        path: text(v.get("path")),
        kind: text(v.get("type")),
        size: num(v.get("size")).unwrap_or(0),
        fstype: text(v.get("fstype")),
        label: text(v.get("label")),
        uuid: text(v.get("uuid")),
        mountpoints,
        fsused: num(v.get("fsused")),
        fsavail: num(v.get("fsavail")),
        parttype: text(v.get("parttypename")),
        children: v
            .get("children")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(parse_volume).collect())
            .unwrap_or_default(),
    }
}

pub fn scan() -> Result<Vec<Disk>, String> {
    const FULL: &str = "NAME,PATH,TYPE,SIZE,FSTYPE,LABEL,UUID,MOUNTPOINTS,FSUSED,FSAVAIL,PARTTYPENAME,MODEL,SERIAL,TRAN,RM,RO,PTTYPE";
    const BASIC: &str = "NAME,TYPE,SIZE,FSTYPE,LABEL,UUID,MOUNTPOINT,MODEL,RM,RO";
    if crate::demo::enabled() {
        return parse(crate::demo::LSBLK);
    }
    let out = run("lsblk", &["--json", "--bytes", "-o", FULL])
        .or_else(|_| run("lsblk", &["--json", "--bytes", "-o", BASIC]))?;
    parse(&out)
}

/// Parses `lsblk --json --bytes` output.
pub fn parse(out: &str) -> Result<Vec<Disk>, String> {
    let json: Value = serde_json::from_str(out).map_err(|e| tr!("Invalid lsblk output: {}", e))?;
    let mut disks = Vec::new();
    for dev in json
        .get("blockdevices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let kind = text(dev.get("type"));
        if kind != "disk" && kind != "rom" {
            continue;
        }
        let mut volume = parse_volume(dev);
        if volume.path.is_empty() {
            volume.path = format!("/dev/{}", volume.name);
        }
        if volume.name.starts_with("zram") || volume.size == 0 {
            continue;
        }
        disks.push(Disk {
            index: disks.len(),
            model: text(dev.get("model")),
            serial: text(dev.get("serial")),
            transport: text(dev.get("tran")),
            removable: boolish(dev.get("rm")),
            readonly: boolish(dev.get("ro")),
            table: text(dev.get("pttype")),
            volume,
        });
    }
    Ok(disks)
}

/// All volumes worth listing in the top table (partitions, and nested LVM/LUKS).
pub fn flat_volumes(disks: &[Disk]) -> Vec<&Volume> {
    fn walk<'a>(v: &'a Volume, out: &mut Vec<&'a Volume>) {
        if v.kind != "disk" || !v.fstype.is_empty() {
            out.push(v);
        }
        for c in &v.children {
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    for d in disks {
        walk(&d.volume, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_demo_lsblk() {
        let disks = parse(crate::demo::LSBLK).unwrap();
        assert_eq!(disks.len(), 3);
        let d0 = &disks[0];
        assert_eq!(d0.volume.children.len(), 3);
        assert!(d0.volume.children[0].status().contains("EFI"));
        assert!(d0.volume.children[1].status().contains("root /"));
        // 512 GB disk minus ~492 GB of partitions leaves an unallocated tail.
        assert!(matches!(d0.segments().last(), Some(Segment::Free(_))));
        assert!(disks[2].removable);
        assert_eq!(flat_volumes(&disks).len(), 6);
    }

    #[test]
    fn parses_old_lsblk_strings() {
        let json = r#"{"blockdevices":[{"name":"sda","type":"disk","size":"1000","rm":"1","ro":"0","mountpoint":null,
            "children":[{"name":"sda1","type":"part","size":"1000","fstype":"vfat","mountpoint":"/boot/efi"}]}]}"#;
        let disks = parse(json).unwrap();
        assert_eq!(disks[0].volume.size, 1000);
        assert!(disks[0].removable);
        assert_eq!(disks[0].volume.children[0].mountpoints, vec!["/boot/efi"]);
        assert_eq!(disks[0].volume.children[0].fs_display(), "FAT32");
    }
}
