//! "Device Manager": hardware read from sysfs (the same data udev uses),
//! grouped into the categories a Windows user expects.

use crate::util::{IdDb, parse_hex, read_attr};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Category {
    Batteries,
    Bluetooth,
    Cameras,
    Computer,
    AudioControllers,
    StorageControllers,
    UsbControllers,
    SystemDevices,
    HumanInterface,
    Monitors,
    Mice,
    Processors,
    NetworkAdapters,
    DisplayAdapters,
    Keyboards,
    DiskDrives,
    UsbDevices,
    Other,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::Batteries => tr!("Batteries"),
            Category::Bluetooth => "Bluetooth",
            Category::Cameras => tr!("Cameras"),
            Category::Computer => tr!("Computer"),
            Category::AudioControllers => tr!("Sound, video and game controllers"),
            Category::StorageControllers => tr!("Storage controllers"),
            Category::UsbControllers => tr!("Universal Serial Bus controllers"),
            Category::SystemDevices => tr!("System devices"),
            Category::HumanInterface => tr!("Human Interface Devices"),
            Category::Monitors => tr!("Monitors"),
            Category::Mice => tr!("Mice and other pointing devices"),
            Category::Processors => tr!("Processors"),
            Category::NetworkAdapters => tr!("Network adapters"),
            Category::DisplayAdapters => tr!("Display adapters"),
            Category::Keyboards => tr!("Keyboards"),
            Category::DiskDrives => tr!("Disk drives"),
            Category::UsbDevices => tr!("USB devices"),
            Category::Other => tr!("Other devices"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Category::Batteries => "🔋",
            Category::Bluetooth => "📶",
            Category::Cameras => "📷",
            Category::Computer => "💻",
            Category::AudioControllers => "🔊",
            Category::StorageControllers => "🗄",
            Category::UsbControllers | Category::UsbDevices => "🔌",
            Category::SystemDevices => "⚙",
            Category::HumanInterface => "🎮",
            Category::Monitors => "🖵",
            Category::Mice => "🖱",
            Category::Processors => "🔲",
            Category::NetworkAdapters => "🖧",
            Category::DisplayAdapters => "🖼",
            Category::Keyboards => "⌨",
            Category::DiskDrives => "🖴",
            Category::Other => "❓",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Device {
    pub category: Category,
    pub name: String,
    pub manufacturer: String,
    pub location: String,
    pub driver: Option<String>,
    /// Shown with a yellow warning sign, like Windows' "Code 28".
    pub problem: Option<String>,
    /// Extra properties for the "Dettagli" tab.
    pub details: Vec<(String, String)>,
    /// How it is connected ("USB bus", "PCI bus", ...) for the "by connection" view.
    pub bus: String,
}

impl Device {
    fn new(category: Category, name: impl Into<String>) -> Self {
        Self {
            category,
            name: name.into(),
            manufacturer: String::new(),
            location: String::new(),
            driver: None,
            problem: None,
            details: Vec::new(),
            bus: tr!("System").into(),
        }
    }

    /// Identity used to spot devices that appeared or disappeared between two scans.
    pub fn key(&self) -> String {
        format!("{:?}|{}|{}", self.category, self.location, self.name)
    }

    pub fn status_text(&self) -> String {
        match &self.problem {
            Some(p) => p.clone(),
            None => tr!("This device is working properly.").into(),
        }
    }

    pub fn driver_version(&self) -> Option<String> {
        let d = self.driver.as_ref()?;
        read_attr(format!("/sys/module/{d}/version"))
    }
}

fn driver_of(dev: &Path) -> Option<String> {
    fs::read_link(dev.join("driver"))
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
}

fn entries(dir: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn scan() -> Vec<Device> {
    // The id databases are big: parse them once, scans happen every few seconds.
    static PCI: std::sync::OnceLock<IdDb> = std::sync::OnceLock::new();
    static USB: std::sync::OnceLock<IdDb> = std::sync::OnceLock::new();
    let pci_db = PCI.get_or_init(|| {
        IdDb::load(&[
            "/usr/share/hwdata/pci.ids",
            "/usr/share/misc/pci.ids",
            "/usr/share/pci.ids",
        ])
    });
    let usb_db = USB.get_or_init(|| {
        IdDb::load(&[
            "/usr/share/hwdata/usb.ids",
            "/usr/share/misc/usb.ids",
            "/var/lib/usbutils/usb.ids",
        ])
    });

    let mut out = Vec::new();
    scan_computer(&mut out);
    scan_cpus(&mut out);
    scan_pci(pci_db, &mut out);
    scan_usb(usb_db, &mut out);
    scan_input(&mut out);
    scan_block(&mut out);
    scan_monitors(&mut out);
    scan_batteries(&mut out);
    if crate::demo::enabled() {
        out.extend(crate::demo::hotplug_device());
    }
    out.sort_by(|a, b| {
        a.category
            .label()
            .cmp(b.category.label())
            .then(a.name.cmp(&b.name))
    });
    out
}

fn scan_computer(out: &mut Vec<Device>) {
    let dmi = "/sys/class/dmi/id";
    let vendor = read_attr(format!("{dmi}/sys_vendor")).unwrap_or_default();
    let product = read_attr(format!("{dmi}/product_name"));
    let arch = std::env::consts::ARCH;
    let mut d = Device::new(Category::Computer, tr!("{}-based PC", arch));
    d.bus = tr!("System (motherboard)").into();
    d.manufacturer = vendor;
    if let Some(p) = product {
        d.details.push((tr!("Model").into(), p));
    }
    for (label, attr) in [
        (tr!("Motherboard"), "board_name"),
        (tr!("BIOS/UEFI version"), "bios_version"),
        (tr!("BIOS/UEFI date"), "bios_date"),
    ] {
        if let Some(v) = read_attr(format!("{dmi}/{attr}")) {
            d.details.push((label.into(), v));
        }
    }
    d.details.push((
        "Firmware".into(),
        if Path::new("/sys/firmware/efi").exists() {
            tr!("UEFI").into()
        } else {
            tr!("Legacy BIOS").into()
        },
    ));
    out.push(d);
}

fn scan_cpus(out: &mut Vec<Device>) {
    let Ok(info) = fs::read_to_string("/proc/cpuinfo") else {
        return;
    };
    for (i, block) in info
        .split("\n\n")
        .filter(|b| b.contains("processor"))
        .enumerate()
    {
        let field = |k: &str| {
            block.lines().find_map(|l| {
                let (a, b) = l.split_once(':')?;
                (a.trim() == k).then(|| b.trim().to_string())
            })
        };
        let name = field("model name")
            .or_else(|| field("Model"))
            .unwrap_or_else(|| tr!("Processor").into());
        let mut d = Device::new(Category::Processors, name);
        d.bus = tr!("Processor (CPU)").into();
        d.manufacturer = field("vendor_id").unwrap_or_default();
        d.location = format!("CPU {i}");
        if let Some(mhz) = field("cpu MHz") {
            d.details.push((tr!("Current frequency (MHz)").into(), mhz));
        }
        if let Some(c) = field("cpu cores") {
            d.details.push((tr!("Physical cores").into(), c));
        }
        d.driver = read_attr(format!(
            "/sys/devices/system/cpu/cpu{i}/cpufreq/scaling_driver"
        ));
        out.push(d);
    }
}

fn scan_pci(db: &IdDb, out: &mut Vec<Device>) {
    for dev in entries("/sys/bus/pci/devices") {
        let class = read_attr(dev.join("class"))
            .and_then(|c| parse_hex(&c))
            .unwrap_or(0);
        let vendor = read_attr(dev.join("vendor"))
            .and_then(|c| parse_hex(&c))
            .unwrap_or(0) as u16;
        let device = read_attr(dev.join("device"))
            .and_then(|c| parse_hex(&c))
            .unwrap_or(0) as u16;
        let base = (class >> 16) as u8;
        let sub = ((class >> 8) & 0xff) as u8;
        let category = match (base, sub) {
            (0x01, _) => Category::StorageControllers,
            (0x02, _) | (0x0d, _) => Category::NetworkAdapters,
            (0x03, _) => Category::DisplayAdapters,
            (0x04, _) => Category::AudioControllers,
            (0x0c, 0x03) => Category::UsbControllers,
            (0x05, _) | (0x06, _) | (0x08, _) | (0x0c, _) | (0x11, _) => Category::SystemDevices,
            _ => Category::Other,
        };
        let vname = db.vendor(vendor).map(str::to_string);
        let name = db
            .device(vendor, device)
            .map(str::to_string)
            .or_else(|| read_attr(dev.join("label")))
            .unwrap_or_else(|| {
                tr!(
                    "PCI device {}:{}",
                    format!("{:04x}", vendor),
                    format!("{:04x}", device)
                )
            });
        let mut d = Device::new(category, name);
        d.bus = tr!("PCI bus").into();
        d.manufacturer = vname.unwrap_or_else(|| tr!("Vendor {}", format!("{:04x}", vendor)));
        let addr = file_name(&dev);
        d.location = tr!("PCI bus {}", addr);
        d.driver = driver_of(&dev);
        let needs_driver = matches!(
            category,
            Category::NetworkAdapters
                | Category::DisplayAdapters
                | Category::AudioControllers
                | Category::UsbControllers
                | Category::StorageControllers
                | Category::Other
        );
        if d.driver.is_none() && needs_driver {
            d.problem =
                Some(tr!("The drivers for this device are not installed. (Code 28)").into());
        }
        d.details.push((
            tr!("Hardware IDs").into(),
            format!("PCI\\VEN_{vendor:04X}&DEV_{device:04X}"),
        ));
        d.details
            .push((tr!("Class").into(), format!("{class:06x}")));
        if let Some(m) = read_attr(dev.join("modalias")) {
            d.details.push(("Modalias".into(), m));
        }
        d.details
            .push((tr!("sysfs path").into(), dev.display().to_string()));
        out.push(d);
    }
}

fn scan_usb(db: &IdDb, out: &mut Vec<Device>) {
    for dev in entries("/sys/bus/usb/devices") {
        let id = file_name(&dev);
        if id.contains(':') {
            continue; // interfaces, not devices
        }
        let vendor = read_attr(dev.join("idVendor"))
            .and_then(|c| parse_hex(&c))
            .unwrap_or(0) as u16;
        let product = read_attr(dev.join("idProduct"))
            .and_then(|c| parse_hex(&c))
            .unwrap_or(0) as u16;
        let root_hub = id.starts_with("usb");
        let dev_class = read_attr(dev.join("bDeviceClass"))
            .and_then(|c| parse_hex(&c))
            .unwrap_or(0);

        // Interface classes decide the category (HID, audio, video, ...).
        let mut ifaces: Vec<(u32, u32)> = Vec::new();
        for iface in entries(&dev.display().to_string()) {
            if !file_name(&iface).contains(':') {
                continue;
            }
            let c = read_attr(iface.join("bInterfaceClass"))
                .and_then(|c| parse_hex(&c))
                .unwrap_or(0);
            let p = read_attr(iface.join("bInterfaceProtocol"))
                .and_then(|c| parse_hex(&c))
                .unwrap_or(0);
            ifaces.push((c, p));
        }
        let has = |c: u32| ifaces.iter().any(|(ic, _)| *ic == c);
        let category = if root_hub || dev_class == 0x09 {
            Category::UsbControllers
        } else if has(0x0e) {
            Category::Cameras
        } else if has(0xe0) {
            Category::Bluetooth
        } else if has(0x01) {
            Category::AudioControllers
        } else if has(0x03) {
            Category::HumanInterface
        } else {
            Category::UsbDevices
        };

        let name = if root_hub {
            let ver = read_attr(dev.join("version")).unwrap_or_default();
            tr!("USB Root Hub (USB {})", ver.trim())
        } else if dev_class == 0x09 {
            tr!("Generic USB Hub").into()
        } else {
            read_attr(dev.join("product"))
                .or_else(|| db.device(vendor, product).map(str::to_string))
                .unwrap_or_else(|| {
                    tr!(
                        "USB device {}:{}",
                        format!("{:04x}", vendor),
                        format!("{:04x}", product)
                    )
                })
        };
        let mut d = Device::new(category, name);
        d.bus = tr!("USB bus").into();
        d.manufacturer = read_attr(dev.join("manufacturer"))
            .or_else(|| db.vendor(vendor).map(str::to_string))
            .unwrap_or_default();
        let busnum = read_attr(dev.join("busnum")).unwrap_or_default();
        let devnum = read_attr(dev.join("devnum")).unwrap_or_default();
        d.location = tr!("Port {} (bus {}, device {})", id, busnum, devnum);
        d.driver = driver_of(&dev);
        d.details.push((
            tr!("Hardware IDs").into(),
            format!("USB\\VID_{vendor:04X}&PID_{product:04X}"),
        ));
        if let Some(s) = read_attr(dev.join("speed")) {
            d.details.push((tr!("Speed (Mbit/s)").into(), s));
        }
        if let Some(s) = read_attr(dev.join("serial")) {
            d.details.push((tr!("Serial number").into(), s));
        }
        d.details
            .push((tr!("sysfs path").into(), dev.display().to_string()));
        out.push(d);
    }
}

fn scan_input(out: &mut Vec<Device>) {
    for dev in entries("/sys/class/input") {
        let id = file_name(&dev);
        if !id.starts_with("input") {
            continue;
        }
        let Some(name) = read_attr(dev.join("name")) else {
            continue;
        };
        let lower = name.to_lowercase();
        let has_mouse_handler = entries(&dev.display().to_string())
            .iter()
            .any(|p| file_name(p).starts_with("mouse"));
        let category = if lower.contains("keyboard") {
            Category::Keyboards
        } else if has_mouse_handler
            || lower.contains("mouse")
            || lower.contains("touchpad")
            || lower.contains("trackpoint")
        {
            Category::Mice
        } else if lower.contains("button")
            || lower.contains("lid switch")
            || lower.contains("video bus")
        {
            Category::SystemDevices
        } else {
            Category::HumanInterface
        };
        let mut d = Device::new(category, name);
        d.bus = input_bus(&dev);
        d.location = read_attr(dev.join("phys")).unwrap_or_else(|| id.clone());
        d.driver = driver_of(&dev.join("device"));
        d.details.push((tr!("Input node").into(), id));
        if let Some(m) = read_attr(dev.join("modalias")) {
            d.details.push(("Modalias".into(), m));
        }
        out.push(d);
    }
}

fn scan_block(out: &mut Vec<Device>) {
    for dev in entries("/sys/block") {
        let id = file_name(&dev);
        if ["loop", "ram", "zram", "dm-", "fd", "sr"]
            .iter()
            .any(|p| id.starts_with(p))
        {
            continue;
        }
        let vendor = read_attr(dev.join("device/vendor"))
            .filter(|v| !v.starts_with("0x"))
            .unwrap_or_default();
        let model = read_attr(dev.join("device/model")).unwrap_or_else(|| id.clone());
        let name = format!("{} {}", vendor, model).trim().to_string();
        let mut d = Device::new(Category::DiskDrives, name);
        d.bus = block_bus(&dev);
        d.manufacturer = vendor;
        d.location = format!("/dev/{id}");
        d.driver = driver_of(&dev.join("device")).or_else(|| driver_of(&dev.join("device/device")));
        let sectors: u64 = read_attr(dev.join("size"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        d.details.push((
            tr!("Capacity").into(),
            crate::util::human_size(sectors * 512),
        ));
        let rot = read_attr(dev.join("queue/rotational")).unwrap_or_default();
        d.details.push((
            tr!("Type").into(),
            if rot == "1" {
                tr!("HDD (spinning disk)").into()
            } else {
                tr!("SSD / flash memory").into()
            },
        ));
        if let Some(s) = read_attr(dev.join("device/serial")) {
            d.details.push((tr!("Serial number").into(), s));
        }
        if read_attr(dev.join("removable")).as_deref() == Some("1") {
            d.details.push((tr!("Removable").into(), "Sì".into()));
        }
        out.push(d);
    }
}

/// Reads the monitor name from the EDID "display product name" descriptor.
fn edid_name(edid: &[u8]) -> Option<String> {
    if edid.len() < 128 {
        return None;
    }
    for i in 0..4 {
        let off = 54 + i * 18;
        let blk = &edid[off..off + 18];
        if blk[0] == 0 && blk[1] == 0 && blk[3] == 0xfc {
            let s: String = blk[5..]
                .iter()
                .take_while(|&&c| c != 0x0a)
                .map(|&c| c as char)
                .collect();
            let s = s.trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn scan_monitors(out: &mut Vec<Device>) {
    for dev in entries("/sys/class/drm") {
        let id = file_name(&dev);
        if !id.contains('-') || read_attr(dev.join("status")).as_deref() != Some("connected") {
            continue;
        }
        let connector = id
            .split_once('-')
            .map(|(_, c)| c.to_string())
            .unwrap_or(id.clone());
        let edid = fs::read(dev.join("edid")).unwrap_or_default();
        let name = edid_name(&edid).unwrap_or_else(|| tr!("Generic PnP Monitor").into());
        let mut d = Device::new(Category::Monitors, name);
        d.bus = tr!("Video outputs").into();
        d.location = tr!("Connector {}", connector);
        d.driver = Some("drm".into());
        if let Some(m) = read_attr(dev.join("modes"))
            && let Some(first) = m.lines().next()
        {
            d.details
                .push((tr!("Preferred resolution").into(), first.to_string()));
        }
        out.push(d);
    }
}

fn scan_batteries(out: &mut Vec<Device>) {
    for dev in entries("/sys/class/power_supply") {
        let typ = read_attr(dev.join("type")).unwrap_or_default();
        let id = file_name(&dev);
        let (cat, name) = match typ.as_str() {
            "Battery" => (
                Category::Batteries,
                read_attr(dev.join("model_name")).unwrap_or_else(|| tr!("Battery {}", id)),
            ),
            "Mains" => (Category::Batteries, tr!("AC adapter").to_string()),
            _ => continue,
        };
        let mut d = Device::new(cat, name);
        d.bus = tr!("Power supply").into();
        d.manufacturer = read_attr(dev.join("manufacturer")).unwrap_or_default();
        d.location = id;
        if let Some(c) = read_attr(dev.join("capacity")) {
            d.details.push((tr!("Charge (%)").into(), c));
        }
        if let Some(s) = read_attr(dev.join("status")) {
            d.details.push((tr!("Status").into(), s));
        }
        out.push(d);
    }
}

fn input_bus(dev: &Path) -> String {
    let phys = read_attr(dev.join("phys")).unwrap_or_default();
    if phys.contains("usb") {
        tr!("USB bus").into()
    } else if phys.contains("bluetooth")
        || read_attr(dev.join("id/bustype")).as_deref() == Some("0005")
    {
        "Bluetooth".into()
    } else if phys.contains("i2c") || phys.contains("serio") || phys.starts_with("isa") {
        tr!("Internal (PS/2, I2C)").into()
    } else {
        tr!("Virtual and system buttons").into()
    }
}

fn block_bus(dev: &Path) -> String {
    let target = fs::canonicalize(dev)
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    if target.contains("/usb") {
        tr!("USB bus").into()
    } else if target.contains("/nvme") {
        tr!("PCI bus (NVMe)").into()
    } else if target.contains("/virtio") {
        tr!("Virtual and system buttons").into()
    } else {
        "SATA / SCSI".into()
    }
}
