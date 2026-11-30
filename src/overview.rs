//! Summary shown on the root node ("Computer Management (Local)").

use crate::util::{human_size, read_attr};
use std::fs;

#[derive(Clone, Debug, Default)]
pub struct Overview {
    pub rows: Vec<(String, String)>,
}

fn os_release() -> Option<String> {
    let text = fs::read_to_string("/etc/os-release")
        .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
        .ok()?;
    text.lines().find_map(|l| {
        l.strip_prefix("PRETTY_NAME=")
            .map(|v| v.trim_matches('"').to_string())
    })
}

fn uptime() -> Option<String> {
    let s = fs::read_to_string("/proc/uptime").ok()?;
    let secs: f64 = s.split_whitespace().next()?.parse().ok()?;
    let secs = secs as u64;
    let (d, h, m) = (secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60);
    Some(if d > 0 {
        tr!("{} d {} h {} min", d, h, m)
    } else {
        tr!("{} h {} min", h, m)
    })
}

fn meminfo(key: &str) -> Option<u64> {
    let s = fs::read_to_string("/proc/meminfo").ok()?;
    s.lines().find_map(|l| {
        let rest = l.strip_prefix(key)?.strip_prefix(':')?;
        rest.trim()
            .trim_end_matches("kB")
            .trim()
            .parse::<u64>()
            .ok()
            .map(|k| k * 1024)
    })
}

impl Overview {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.rows
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn load() -> Self {
        let mut rows = Vec::new();
        let mut push = |k: &str, v: Option<String>| {
            if let Some(v) = v {
                rows.push((k.to_string(), v));
            }
        };
        push(tr!("Computer name"), read_attr("/proc/sys/kernel/hostname"));
        push(tr!("Operating system"), os_release());
        push(
            "Kernel",
            read_attr("/proc/sys/kernel/osrelease").map(|r| format!("Linux {r}")),
        );
        push(
            tr!("Architecture"),
            Some(std::env::consts::ARCH.to_string()),
        );
        let cpu = fs::read_to_string("/proc/cpuinfo").ok().and_then(|c| {
            c.lines().find_map(|l| {
                l.strip_prefix("model name")
                    .and_then(|r| r.split_once(':'))
                    .map(|(_, v)| v.trim().to_string())
            })
        });
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        push(
            tr!("Processor"),
            cpu.map(|c| tr!("{} ({} threads)", c, threads)),
        );
        push(
            tr!("Installed memory (RAM)"),
            meminfo("MemTotal").map(|t| {
                let avail = meminfo("MemAvailable").unwrap_or(0);
                tr!("{} ({} available)", human_size(t), human_size(avail))
            }),
        );
        push(
            tr!("Manufacturer / model"),
            match (
                read_attr("/sys/class/dmi/id/sys_vendor"),
                read_attr("/sys/class/dmi/id/product_name"),
            ) {
                (Some(a), Some(b)) => Some(format!("{a} {b}")),
                (Some(a), None) | (None, Some(a)) => Some(a),
                _ => None,
            },
        );
        push(tr!("Uptime"), uptime());
        push(
            tr!("Desktop"),
            std::env::var("XDG_CURRENT_DESKTOP")
                .ok()
                .filter(|s| !s.is_empty()),
        );
        Overview { rows }
    }
}
