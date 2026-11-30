//! "Performance": live CPU, memory, disk and network usage from /proc,
//! sampled once a second by a background thread.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const HISTORY: usize = 60;

#[derive(Clone, Debug, Default)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub mem: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub cpu: VecDeque<f32>,
    pub mem: VecDeque<f32>,
    pub disk_read: VecDeque<f32>,
    pub disk_write: VecDeque<f32>,
    pub net_rx: VecDeque<f32>,
    pub net_tx: VecDeque<f32>,
    pub cores: Vec<f32>,
    pub mem_total: u64,
    pub mem_used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub load: [f32; 3],
    pub procs: usize,
    pub top: Vec<Proc>,
    pub samples: u64,
}

fn push(q: &mut VecDeque<f32>, v: f32) {
    if q.len() == HISTORY {
        q.pop_front();
    }
    q.push_back(v);
}

pub struct Sampler {
    pub state: Arc<Mutex<Snapshot>>,
    pub paused: Arc<Mutex<bool>>,
    /// The Performance page is on screen: only then a new sample redraws the window.
    pub visible: Arc<AtomicBool>,
}

impl Sampler {
    pub fn start(ctx: egui::Context) -> Self {
        let state = Arc::new(Mutex::new(Snapshot::default()));
        let paused = Arc::new(Mutex::new(false));
        let visible = Arc::new(AtomicBool::new(true));
        let (s, p, v) = (state.clone(), paused.clone(), visible.clone());
        std::thread::spawn(move || {
            let mut prev = Raw::read();
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let now = Raw::read();
                if !*p.lock().unwrap() {
                    let mut snap = s.lock().unwrap();
                    update(&mut snap, &prev, &now, 1.0);
                    if v.load(Ordering::Relaxed) {
                        ctx.request_repaint();
                    }
                }
                prev = now;
            }
        });
        Sampler {
            state,
            paused,
            visible,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.state.lock().unwrap().clone()
    }

    pub fn toggle_pause(&self) -> bool {
        let mut p = self.paused.lock().unwrap();
        *p = !*p;
        *p
    }

    pub fn is_paused(&self) -> bool {
        *self.paused.lock().unwrap()
    }
}

#[derive(Default)]
struct Raw {
    cpu: Vec<(u64, u64)>, // (busy, total) — index 0 is the total line
    mem: HashMap<String, u64>,
    disk: (u64, u64), // sectors read, written
    net: (u64, u64),
    procs: HashMap<u32, (String, u64, u64)>, // pid -> (name, ticks, rss bytes)
    load: [f32; 3],
}

impl Raw {
    fn read() -> Raw {
        let mut r = Raw::default();
        if let Ok(stat) = fs::read_to_string("/proc/stat") {
            for line in stat.lines().filter(|l| l.starts_with("cpu")) {
                let v: Vec<u64> = line
                    .split_whitespace()
                    .skip(1)
                    .filter_map(|x| x.parse().ok())
                    .collect();
                if v.len() >= 5 {
                    let idle = v[3] + v[4];
                    let total: u64 = v.iter().take(8).sum();
                    r.cpu.push((total - idle, total));
                }
            }
        }
        if let Ok(m) = fs::read_to_string("/proc/meminfo") {
            for l in m.lines() {
                if let Some((k, v)) = l.split_once(':') {
                    let kb: u64 = v.trim().trim_end_matches(" kB").parse().unwrap_or(0);
                    r.mem.insert(k.to_string(), kb * 1024);
                }
            }
        }
        if let Ok(d) = fs::read_to_string("/proc/diskstats") {
            for l in d.lines() {
                let f: Vec<&str> = l.split_whitespace().collect();
                if f.len() < 10 {
                    continue;
                }
                let name = f[2];
                // Whole physical disks only (no partitions, loops, ram).
                let whole = std::path::Path::new(&format!("/sys/block/{name}/device")).exists();
                if !whole {
                    continue;
                }
                r.disk.0 += f[5].parse::<u64>().unwrap_or(0);
                r.disk.1 += f[9].parse::<u64>().unwrap_or(0);
            }
        }
        if let Ok(n) = fs::read_to_string("/proc/net/dev") {
            for l in n.lines().skip(2) {
                let Some((iface, rest)) = l.split_once(':') else {
                    continue;
                };
                if iface.trim() == "lo" {
                    continue;
                }
                let f: Vec<u64> = rest
                    .split_whitespace()
                    .filter_map(|x| x.parse().ok())
                    .collect();
                if f.len() >= 9 {
                    r.net.0 += f[0];
                    r.net.1 += f[8];
                }
            }
        }
        if let Ok(l) = fs::read_to_string("/proc/loadavg") {
            let v: Vec<f32> = l
                .split_whitespace()
                .take(3)
                .filter_map(|x| x.parse().ok())
                .collect();
            if v.len() == 3 {
                r.load = [v[0], v[1], v[2]];
            }
        }
        let page = 4096u64;
        if let Ok(rd) = fs::read_dir("/proc") {
            for e in rd.flatten() {
                let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else {
                    continue;
                };
                let Ok(stat) = fs::read_to_string(e.path().join("stat")) else {
                    continue;
                };
                // name is in parentheses and may contain spaces
                let (Some(a), Some(b)) = (stat.find('('), stat.rfind(')')) else {
                    continue;
                };
                let name = stat[a + 1..b].to_string();
                let rest: Vec<&str> = stat[b + 2..].split_whitespace().collect();
                if rest.len() < 22 {
                    continue;
                }
                let ticks =
                    rest[11].parse::<u64>().unwrap_or(0) + rest[12].parse::<u64>().unwrap_or(0);
                let rss = rest[21].parse::<u64>().unwrap_or(0) * page;
                r.procs.insert(pid, (name, ticks, rss));
            }
        }
        r
    }
}

fn update(s: &mut Snapshot, prev: &Raw, now: &Raw, secs: f32) {
    let pct = |p: (u64, u64), n: (u64, u64)| {
        let dt = n.1.saturating_sub(p.1) as f32;
        if dt > 0.0 {
            (n.0.saturating_sub(p.0) as f32 / dt * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        }
    };
    if let (Some(p), Some(n)) = (prev.cpu.first(), now.cpu.first()) {
        push(&mut s.cpu, pct(*p, *n));
    }
    s.cores = prev
        .cpu
        .iter()
        .zip(&now.cpu)
        .skip(1)
        .map(|(p, n)| pct(*p, *n))
        .collect();
    let g = |k: &str| now.mem.get(k).copied().unwrap_or(0);
    s.mem_total = g("MemTotal");
    s.mem_used = s.mem_total.saturating_sub(g("MemAvailable"));
    s.swap_total = g("SwapTotal");
    s.swap_used = s.swap_total.saturating_sub(g("SwapFree"));
    push(
        &mut s.mem,
        if s.mem_total > 0 {
            s.mem_used as f32 / s.mem_total as f32 * 100.0
        } else {
            0.0
        },
    );
    let rate = |a: u64, b: u64, mul: u64| (b.saturating_sub(a) * mul) as f32 / secs;
    push(&mut s.disk_read, rate(prev.disk.0, now.disk.0, 512));
    push(&mut s.disk_write, rate(prev.disk.1, now.disk.1, 512));
    push(&mut s.net_rx, rate(prev.net.0, now.net.0, 1));
    push(&mut s.net_tx, rate(prev.net.1, now.net.1, 1));
    s.load = now.load;
    s.procs = now.procs.len();

    // CPU % per process over the interval (100 % = one full core).
    let hz = 100.0f32;
    let mut top: Vec<Proc> = now
        .procs
        .iter()
        .map(|(pid, (name, ticks, rss))| {
            let before = prev.procs.get(pid).map(|p| p.1).unwrap_or(*ticks);
            Proc {
                pid: *pid,
                name: name.clone(),
                cpu: ticks.saturating_sub(before) as f32 / hz / secs * 100.0,
                mem: *rss,
            }
        })
        .collect();
    top.sort_by(|a, b| {
        b.cpu
            .partial_cmp(&a.cpu)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.mem.cmp(&a.mem))
    });
    top.truncate(12);
    s.top = top;
    s.samples += 1;
}

/// "1.2 MB/s"
pub fn rate_label(bytes_per_sec: f32) -> String {
    format!("{}/s", crate::util::human_size(bytes_per_sec as u64))
}
