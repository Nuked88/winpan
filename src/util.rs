//! Small helpers shared by every section.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc;

/// Reads a sysfs attribute and trims it. Returns `None` when missing or empty.
pub fn read_attr(path: impl AsRef<Path>) -> Option<String> {
    let s = fs::read_to_string(path).ok()?;
    let s = s.trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// Human readable size, Windows style ("476,94 GB").
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["byte", "KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return format!("{bytes} byte");
    }
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    format!("{:.2} {}", v, UNITS[i]).replace('.', ",")
}

/// Runs a command and returns stdout, or a readable error.
pub fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("Impossibile eseguire {cmd}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("{cmd} è terminato con {}", out.status)
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A background job whose result the UI polls every frame.
pub struct Task<T> {
    rx: Option<mpsc::Receiver<Result<T, String>>>,
}

impl<T> Default for Task<T> {
    fn default() -> Self {
        Self { rx: None }
    }
}

impl<T: Send + 'static> Task<T> {
    pub fn spawn(
        ctx: &egui::Context,
        f: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
        Self { rx: Some(rx) }
    }

    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    pub fn poll(&mut self) -> Option<Result<T, String>> {
        let rx = self.rx.as_ref()?;
        match rx.try_recv() {
            Ok(v) => {
                self.rx = None;
                Some(v)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.rx = None;
                Some(Err("Operazione interrotta".into()))
            }
        }
    }
}

/// Vendor/product database in the pci.ids / usb.ids format.
#[derive(Default)]
pub struct IdDb {
    vendors: HashMap<u16, String>,
    devices: HashMap<(u16, u16), String>,
}

impl IdDb {
    pub fn load(candidates: &[&str]) -> Self {
        let mut db = IdDb::default();
        let Some(text) = candidates.iter().find_map(|p| fs::read_to_string(p).ok()) else {
            return db;
        };
        let mut vendor: Option<u16> = None;
        for line in text.lines() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            // Class lists and other sections come after the vendor list.
            if line.starts_with("C ") || line.starts_with("AT ") || line.starts_with("HID ") {
                break;
            }
            if let Some(rest) = line.strip_prefix('\t') {
                if rest.starts_with('\t') {
                    continue; // subsystem entries
                }
                if let (Some(v), Some((id, name))) = (vendor, rest.split_once("  "))
                    && let Ok(id) = u16::from_str_radix(id.trim(), 16)
                {
                    db.devices.insert((v, id), name.trim().to_string());
                }
            } else if let Some((id, name)) = line.split_once("  ") {
                vendor = u16::from_str_radix(id.trim(), 16).ok();
                if let Some(v) = vendor {
                    db.vendors.insert(v, name.trim().to_string());
                }
            }
        }
        db
    }

    pub fn vendor(&self, v: u16) -> Option<&str> {
        self.vendors.get(&v).map(String::as_str)
    }

    pub fn device(&self, v: u16, d: u16) -> Option<&str> {
        self.devices.get(&(v, d)).map(String::as_str)
    }
}

pub fn parse_hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_use_windows_units_and_comma() {
        assert_eq!(human_size(512), "512 byte");
        assert_eq!(human_size(1536), "1,50 KB");
        assert_eq!(human_size(512_110_190_592), "476,94 GB");
    }

    #[test]
    fn parses_ids_file() {
        let dir = std::env::temp_dir().join("winpan-ids-test");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("pci.ids");
        std::fs::write(&f, "# c\n8086  Intel Corporation\n\t0d57  Some Bridge\n\t\t1234 5678  sub\nC 00  Unclassified\n").unwrap();
        let db = IdDb::load(&[f.to_str().unwrap()]);
        assert_eq!(db.vendor(0x8086), Some("Intel Corporation"));
        assert_eq!(db.device(0x8086, 0x0d57), Some("Some Bridge"));
    }
}
