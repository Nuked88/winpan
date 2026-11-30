//! Demo mode (`winpan --demo` or `WINPAN_DEMO=1`): sample services, events and disks
//! so the UI can be tried and screenshotted on machines without systemd (containers, CI).
//! Device Manager always shows the real hardware. Nothing is ever changed in demo mode.

use crate::services::{Details, Service};
use std::sync::OnceLock;

pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::args().any(|a| a == "--demo")
            || std::env::var("WINPAN_DEMO").is_ok_and(|v| v == "1")
    })
}

pub fn services() -> Vec<Service> {
    let rows: &[(&str, &str, &str, &str, &str)] = &[
        (
            "NetworkManager.service",
            "Network Manager",
            "active",
            "running",
            "enabled",
        ),
        (
            "bluetooth.service",
            "Bluetooth service",
            "active",
            "running",
            "enabled",
        ),
        (
            "cups.service",
            "CUPS Scheduler",
            "inactive",
            "dead",
            "disabled",
        ),
        (
            "cron.service",
            "Regular background program processing daemon",
            "active",
            "running",
            "enabled",
        ),
        (
            "docker.service",
            "Docker Application Container Engine",
            "failed",
            "failed",
            "enabled",
        ),
        (
            "fwupd.service",
            "Firmware update daemon",
            "inactive",
            "dead",
            "static",
        ),
        (
            "gdm.service",
            "GNOME Display Manager",
            "active",
            "running",
            "static",
        ),
        (
            "ssh.service",
            "OpenBSD Secure Shell server",
            "inactive",
            "dead",
            "disabled",
        ),
        (
            "systemd-journald.service",
            "Journal Service",
            "active",
            "running",
            "static",
        ),
        (
            "systemd-resolved.service",
            "Network Name Resolution",
            "active",
            "running",
            "enabled",
        ),
        (
            "systemd-timesyncd.service",
            "Network Time Synchronization",
            "active",
            "running",
            "enabled",
        ),
        (
            "systemd-udevd.service",
            "Rule-based Manager for Device Events and Files",
            "active",
            "running",
            "static",
        ),
        (
            "thermald.service",
            "Thermal Daemon Service",
            "active",
            "running",
            "enabled",
        ),
        (
            "ufw.service",
            "Uncomplicated firewall",
            "active",
            "exited",
            "enabled",
        ),
        (
            "upower.service",
            "Daemon for power management",
            "active",
            "running",
            "disabled",
        ),
        ("snapd.service", "Snap Daemon", "inactive", "dead", "masked"),
    ];
    rows.iter()
        .map(|(n, d, a, s, f)| Service {
            name: n.to_string(),
            description: d.to_string(),
            load_state: "loaded".into(),
            active_state: a.to_string(),
            sub_state: s.to_string(),
            file_state: f.to_string(),
        })
        .collect()
}

pub fn details(unit: &str) -> Details {
    let svc = services()
        .into_iter()
        .find(|s| s.name == unit)
        .unwrap_or_default();
    let mut d = Details::default();
    let bin = unit.trim_end_matches(".service");
    for (k, v) in [
        ("Id", unit.to_string()),
        ("Description", svc.description.clone()),
        ("FragmentPath", format!("/usr/lib/systemd/system/{unit}")),
        (
            "ExecStart",
            format!("{{ path=/usr/sbin/{bin} ; argv[]=/usr/sbin/{bin} --no-daemon ; }}"),
        ),
        ("UnitFileState", svc.file_state.clone()),
        (
            "MainPID",
            if svc.is_running() {
                "1234".into()
            } else {
                "0".into()
            },
        ),
        (
            "ActiveEnterTimestamp",
            if svc.is_running() {
                "lun 2026-11-30 09:12:44 CET".into()
            } else {
                String::new()
            },
        ),
        (
            "MemoryCurrent",
            if svc.is_running() {
                "18874368".into()
            } else {
                "[not set]".into()
            },
        ),
        ("Requires", "dbus.socket system.slice sysinit.target".into()),
        ("Wants", "network.target".into()),
        ("WantedBy", "multi-user.target".into()),
    ] {
        d.props.insert(k.to_string(), v);
    }
    d
}

pub fn journal() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros() as i64)
        .unwrap_or(0);
    let rows: &[(u8, &str, &str, &str)] = &[
        (
            6,
            "NetworkManager",
            "NetworkManager.service",
            "<info>  [1764493964.1234] device (wlp2s0): state change: activated -> connected",
        ),
        (
            4,
            "kernel",
            "",
            "ACPI Warning: \\_SB.PCI0.GPP0: Return type mismatch - found Integer, expected Buffer",
        ),
        (
            3,
            "dockerd",
            "docker.service",
            "failed to start daemon: Error initializing network controller: iptables not found",
        ),
        (
            3,
            "systemd",
            "init.scope",
            "Failed to start docker.service - Docker Application Container Engine.",
        ),
        (
            6,
            "systemd",
            "init.scope",
            "Started cron.service - Regular background program processing daemon.",
        ),
        (
            5,
            "sudo",
            "",
            "manuel : TTY=pts/0 ; PWD=/home/manuel ; USER=root ; COMMAND=/usr/bin/apt update",
        ),
        (
            6,
            "bluetoothd",
            "bluetooth.service",
            "Bluetooth daemon 5.72",
        ),
        (
            4,
            "gnome-shell",
            "gdm.service",
            "Window manager warning: Overwriting existing binding of keysym 31 with keysym 31",
        ),
        (
            2,
            "kernel",
            "",
            "mce: [Hardware Error]: Machine check events logged",
        ),
        (
            6,
            "systemd-resolved",
            "systemd-resolved.service",
            "Using degraded feature set UDP instead of UDP+EDNS0 for DNS server 192.168.1.1.",
        ),
        (
            6,
            "thermald",
            "thermald.service",
            "Thermal DTS: Sensor initialized",
        ),
        (
            4,
            "upowerd",
            "upower.service",
            "treating change event as add on /sys/devices/LNXSYSTM:00/BAT0",
        ),
        (
            6,
            "kernel",
            "",
            "usb 1-3: new high-speed USB device number 4 using xhci_hcd",
        ),
        (
            6,
            "systemd-timesyncd",
            "systemd-timesyncd.service",
            "Contacted time server 185.125.190.57:123 (ntp.ubuntu.com).",
        ),
        (
            7,
            "systemd-udevd",
            "systemd-udevd.service",
            "sda: Device ready for processing",
        ),
    ];
    rows.iter()
        .enumerate()
        .map(|(i, (p, id, unit, msg))| {
            serde_json::json!({
                "PRIORITY": p.to_string(),
                "SYSLOG_IDENTIFIER": id,
                "_SYSTEMD_UNIT": unit,
                "MESSAGE": msg,
                "_PID": (900 + i * 37).to_string(),
                "_HOSTNAME": "manuel-pc",
                "_TRANSPORT": if *id == "kernel" { "kernel" } else { "journal" },
                "__REALTIME_TIMESTAMP": (now - i as i64 * 97_000_000).to_string(),
            })
            .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub const LSBLK: &str = r#"{"blockdevices":[
 {"name":"nvme0n1","path":"/dev/nvme0n1","type":"disk","size":512110190592,"fstype":null,"label":null,"uuid":null,"mountpoints":[null],"fsused":null,"fsavail":null,"parttypename":null,"model":"Samsung SSD 980 PRO 500GB","serial":"S5GXNX0R123456","tran":"nvme","rm":false,"ro":false,"pttype":"gpt",
  "children":[
   {"name":"nvme0n1p1","path":"/dev/nvme0n1p1","type":"part","size":536870912,"fstype":"vfat","label":null,"uuid":"A1B2-C3D4","mountpoints":["/boot/efi"],"fsused":6291456,"fsavail":530579456,"parttypename":"EFI System"},
   {"name":"nvme0n1p2","path":"/dev/nvme0n1p2","type":"part","size":475000000000,"fstype":"ext4","label":"Ubuntu","uuid":"0f6c1e1e-1111-4a1a-9c9c-123456789abc","mountpoints":["/"],"fsused":98000000000,"fsavail":352000000000,"parttypename":"Linux filesystem"},
   {"name":"nvme0n1p3","path":"/dev/nvme0n1p3","type":"part","size":17179869184,"fstype":"swap","label":null,"uuid":"5e5e5e5e-2222-4b4b-8d8d-abcdefabcdef","mountpoints":["[SWAP]"],"fsused":null,"fsavail":null,"parttypename":"Linux swap"}
  ]},
 {"name":"sda","path":"/dev/sda","type":"disk","size":1000204886016,"fstype":null,"label":null,"uuid":null,"mountpoints":[null],"fsused":null,"fsavail":null,"parttypename":null,"model":"WDC WD10EZEX-08W","serial":"WD-WCC6Y1234567","tran":"sata","rm":false,"ro":false,"pttype":"gpt",
  "children":[
   {"name":"sda1","path":"/dev/sda1","type":"part","size":16777216,"fstype":null,"label":null,"uuid":null,"mountpoints":[null],"fsused":null,"fsavail":null,"parttypename":"Microsoft reserved"},
   {"name":"sda2","path":"/dev/sda2","type":"part","size":700000000000,"fstype":"ntfs","label":"Dati","uuid":"7A3C2B1D","mountpoints":["/media/manuel/Dati"],"fsused":412000000000,"fsavail":288000000000,"parttypename":"Microsoft basic data"}
  ]},
 {"name":"sdb","path":"/dev/sdb","type":"disk","size":31914983424,"fstype":null,"label":null,"uuid":null,"mountpoints":[null],"fsused":null,"fsavail":null,"parttypename":null,"model":"SanDisk Ultra","serial":"4C530001","tran":"usb","rm":true,"ro":false,"pttype":"dos",
  "children":[
   {"name":"sdb1","path":"/dev/sdb1","type":"part","size":31913934848,"fstype":"exfat","label":"CHIAVETTA","uuid":"1234-ABCD","mountpoints":["/media/manuel/CHIAVETTA"],"fsused":4000000000,"fsavail":27900000000,"parttypename":"HPFS/NTFS/exFAT"}
  ]}
]}"#;

pub fn jobs() -> Vec<crate::sched::Job> {
    use crate::sched::{Job, Kind};
    let t = |name: &str, desc: &str, trig: &str, next: &str, last: &str, act: &str, en: bool| Job {
        kind: Kind::Timer,
        name: name.into(),
        description: desc.into(),
        trigger: trig.into(),
        next: next.into(),
        last: last.into(),
        action: act.into(),
        enabled: en,
        source: format!("/usr/lib/systemd/system/{name}"),
        user: "root".into(),
    };
    let mut v = vec![
        t(
            "apt-daily.timer",
            "Daily apt download activities",
            tr!("Every day at 06:00"),
            "mar 2026-12-01 06:12:01 CET",
            "lun 2026-11-30 06:40:12 CET",
            "apt-daily.service",
            true,
        ),
        t(
            "apt-daily-upgrade.timer",
            "Daily apt upgrade and clean activities",
            tr!("Every day at 06:00"),
            "mar 2026-12-01 06:31:40 CET",
            "lun 2026-11-30 06:51:03 CET",
            "apt-daily-upgrade.service",
            true,
        ),
        t(
            "fstrim.timer",
            "Discard unused blocks once a week",
            tr!("Every week (Monday)"),
            "lun 2026-12-07 00:46:38 CET",
            "lun 2026-11-30 01:02:11 CET",
            "fstrim.service",
            true,
        ),
        t(
            "logrotate.timer",
            "Daily rotation of log files",
            tr!("Every day at midnight"),
            "mar 2026-12-01 00:00:00 CET",
            "lun 2026-11-30 00:00:04 CET",
            "logrotate.service",
            true,
        ),
        t(
            "man-db.timer",
            "Daily man-db regeneration",
            tr!("Every day at midnight"),
            "mar 2026-12-01 00:10:15 CET",
            "lun 2026-11-30 00:05:47 CET",
            "man-db.service",
            true,
        ),
        t(
            "systemd-tmpfiles-clean.timer",
            "Daily Cleanup of Temporary Directories",
            tr!("15min after boot; Every 1d"),
            "mar 2026-12-01 09:27:44 CET",
            "lun 2026-11-30 09:27:44 CET",
            "systemd-tmpfiles-clean.service",
            true,
        ),
        t(
            "e2scrub_all.timer",
            "Periodic ext4 Online Metadata Check",
            tr!("Calendar: Sun *-*-* 03:10:00"),
            "—",
            "—",
            "e2scrub_all.service",
            false,
        ),
    ];
    v.push(Job {
        kind: Kind::UserTimer,
        user: "manuel".into(),
        source: "~/.config/systemd/user/backup-foto.timer".into(),
        ..t(
            "backup-foto.timer",
            "Back up photos to the Data disk",
            tr!("Every day at 21:30"),
            "lun 2026-11-30 21:30:00 CET",
            "dom 2026-11-29 21:30:02 CET",
            "backup-foto.service",
            true,
        )
    });
    v.extend(crate::sched::parse_crontab(
        "# m h dom mon dow command\n*/15 * * * * /home/manuel/bin/sync-note.sh\n@reboot /home/manuel/bin/avvio.sh\n",
        false,
        "crontab -l",
        "manuel",
    ));
    v
}

pub fn shares() -> crate::shares::Shares {
    let mut shares = crate::shares::parse_smb_conf(
        "[global]\nworkgroup = WORKGROUP\n[Music]\npath = /home/manuel/Music\ncomment = Music for the whole family\nread only = no\nguest ok = yes\n[Documents]\npath = /media/manuel/Data/Documents\ncomment = Shared documents\nread only = yes\n[printers]\npath = /var/spool/samba\ncomment = All printers\n",
        "/etc/samba/smb.conf",
    );
    shares.extend(crate::shares::parse_exports(
        "/srv/backup 192.168.1.0/24(rw,sync,no_subtree_check)\n",
    ));
    crate::shares::Shares {
        shares,
        samba_installed: true,
        notes: vec![],
    }
}

pub fn accounts() -> crate::users::Accounts {
    crate::users::parse(
        "root:x:0:0:root:/root:/bin/bash\ndaemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin\nsyslog:x:104:110::/home/syslog:/usr/sbin/nologin\nmessagebus:x:102:105::/nonexistent:/usr/sbin/nologin\ngdm:x:120:125:Gnome Display Manager:/var/lib/gdm3:/bin/false\nmanuel:x:1000:1000:Manuel,,,:/home/manuel:/bin/bash\ngiulia:x:1001:1001:Giulia:/home/giulia:/bin/bash\nguest:x:1002:1002:Guest:/home/guest:/bin/bash\n",
        "root:x:0:\nadm:x:4:syslog,manuel\ncdrom:x:24:manuel\nsudo:x:27:manuel\ndip:x:30:manuel\nplugdev:x:46:manuel,giulia\nlpadmin:x:122:manuel\nsambashare:x:130:manuel\nsystemd-journal:x:999:\ndocker:x:998:manuel\nmanuel:x:1000:\ngiulia:x:1001:\nguest:x:1002:\n",
        &(1000, 60000),
    )
}

/// A USB stick that is "plugged in" for 10 seconds every 20, to show change highlighting.
pub fn hotplug_device() -> Option<crate::devices::Device> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    if std::env::var("WINPAN_DEMO_HOTPLUG").is_ok_and(|v| v == "0") || (secs / 10) % 2 == 0 {
        return None;
    }
    let mut d = crate::devices::Device {
        category: crate::devices::Category::DiskDrives,
        name: "SanDisk Ultra USB 3.0".into(),
        manufacturer: "SanDisk".into(),
        location: tr!("Port 2-1 (bus 2, device 3)").into(),
        driver: Some("usb-storage".into()),
        problem: None,
        details: vec![(tr!("Hardware IDs").into(), "USB\\VID_0781&PID_5581".into())],
        bus: tr!("USB bus").into(),
    };
    d.details.push((tr!("Capacity").into(), "28.64 GB".into()));
    Some(d)
}
