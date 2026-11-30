//! The main window: console tree on the left, details in the middle,
//! "Actions" pane on the right — the classic Windows MMC layout.

mod acts;
mod page_devices;
mod page_disks;
mod page_events;
mod page_home;
mod page_perf;
mod page_sched;
mod page_services;
mod page_shares;
mod page_users;
use page_users::{AcctDialog, GroupProps, UserProps};
mod widgets;

use acts::{Act, Cmd, Scope};
use widgets::*;

use crate::devices::{self, Category, Device};
use crate::disks::{self, Disk, Segment, Volume};
use crate::events::{self, Event, Level, Log, Query, Since};
use crate::i18n::{self, Lang};
use crate::overview::Overview;
use crate::services::{self, Action, Details, Service};
use crate::shares::{self, Share, Shares};
use crate::theme::{self, Palette, ThemeChoice, pal};
use crate::users::{self, Accounts};
use crate::util::{Task, human_size};
use crate::{perf, sched};
use egui::{Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Ui, vec2};
use egui_extras::{Column, TableBuilder};
use std::collections::HashSet;
use std::time::{Duration, Instant};

// Icon colors: mid-saturation so they read well on light and dark backgrounds.
const IC_BLUE: Color32 = Color32::from_rgb(52, 140, 220);
const IC_ORANGE: Color32 = Color32::from_rgb(232, 145, 40);
const IC_GREEN: Color32 = Color32::from_rgb(70, 170, 90);
const IC_PURPLE: Color32 = Color32::from_rgb(150, 100, 210);
const IC_TEAL: Color32 = Color32::from_rgb(20, 160, 170);
const IC_GRAY: Color32 = Color32::from_rgb(130, 140, 150);
const IC_RED: Color32 = Color32::from_rgb(220, 80, 70);
const IC_YELLOW: Color32 = Color32::from_rgb(225, 175, 30);

const ROW_H: f32 = 24.0;
const KOFI: &str = "https://ko-fi.com/C0C0AJECJ";

/// How often the device list is re-read while Device Manager is open.
const DEV_AUTOSCAN: Duration = Duration::from_secs(2);
/// How long "New"/"Removed" marks stay after a change was first shown.
const DEV_MARK_FOR: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Node {
    Root,
    SystemTools,
    Scheduler,
    EventViewer,
    EventLog(Log),
    Shares,
    LocalUsers,
    Users,
    Groups,
    Perf,
    Devices,
    Storage,
    DiskMgmt,
    ServicesApps,
    Services,
}

impl Node {
    fn label(self) -> String {
        match self {
            Node::Root => tr!("Computer Management (Local)").into(),
            Node::SystemTools => tr!("System Tools").into(),
            Node::Scheduler => tr!("Task Scheduler").into(),
            Node::EventViewer => tr!("Event Viewer").into(),
            Node::EventLog(l) => l.label().into(),
            Node::Shares => tr!("Shared Folders").into(),
            Node::LocalUsers => tr!("Local Users and Groups").into(),
            Node::Users => tr!("Users").into(),
            Node::Groups => tr!("Groups").into(),
            Node::Perf => tr!("Performance").into(),
            Node::Devices => tr!("Device Manager").into(),
            Node::Storage => tr!("Storage").into(),
            Node::DiskMgmt => tr!("Disk Management").into(),
            Node::ServicesApps => tr!("Services and Applications").into(),
            Node::Services => tr!("Services").into(),
        }
    }

    fn icon(self) -> (&'static str, Color32) {
        match self {
            Node::Root => ("💻", IC_BLUE),
            Node::SystemTools => ("🛠", IC_GRAY),
            Node::ServicesApps => ("🛠", IC_GRAY),
            Node::Scheduler => ("🕓", IC_BLUE),
            Node::EventViewer => ("📋", IC_ORANGE),
            Node::EventLog(Log::Kernel) => ("🐧", IC_ORANGE),
            Node::EventLog(Log::User) => ("👤", IC_ORANGE),
            Node::EventLog(_) => ("📄", IC_ORANGE),
            Node::Shares => ("📂", IC_YELLOW),
            Node::LocalUsers => ("👥", IC_BLUE),
            Node::Users => ("👤", IC_BLUE),
            Node::Groups => ("👥", IC_TEAL),
            Node::Perf => ("📈", IC_GREEN),
            Node::Devices => ("🖥", IC_TEAL),
            Node::Storage => ("🗄", IC_PURPLE),
            Node::DiskMgmt => ("🖴", IC_PURPLE),
            Node::Services => ("⚙", IC_GREEN),
        }
    }

    fn children(self) -> Vec<Node> {
        match self {
            Node::Root => vec![Node::SystemTools, Node::Storage, Node::ServicesApps],
            // Same order as Windows.
            Node::SystemTools => vec![
                Node::Scheduler,
                Node::EventViewer,
                Node::Shares,
                Node::LocalUsers,
                Node::Perf,
                Node::Devices,
            ],
            Node::EventViewer => vec![
                Node::EventLog(Log::System),
                Node::EventLog(Log::CurrentBoot),
                Node::EventLog(Log::Kernel),
                Node::EventLog(Log::User),
            ],
            Node::LocalUsers => vec![Node::Users, Node::Groups],
            Node::Storage => vec![Node::DiskMgmt],
            Node::ServicesApps => vec![Node::Services],
            _ => vec![],
        }
    }

    fn description(self) -> &'static str {
        match self {
            Node::Root => tr!("Tools to manage this computer"),
            Node::SystemTools => {
                tr!("Scheduled tasks, events, shares, accounts, performance and hardware")
            }
            Node::Scheduler => tr!("Tasks the system runs on its own (timers and cron)"),
            Node::EventViewer => tr!("System logs: errors, warnings and information"),
            Node::EventLog(Log::System) => tr!("All events logged by the system"),
            Node::EventLog(Log::CurrentBoot) => tr!("Events since the computer was last turned on"),
            Node::EventLog(Log::Kernel) => tr!("Kernel and driver messages"),
            Node::EventLog(Log::User) => tr!("Events from your applications"),
            Node::Shares => tr!("Folders this computer shares on the network"),
            Node::LocalUsers => tr!("Accounts and groups of this computer"),
            Node::Users => tr!("Accounts that can use this computer"),
            Node::Groups => tr!("Groups and the permissions they grant"),
            Node::Perf => tr!("Live processor, memory, disk and network usage"),
            Node::Devices => tr!("Installed hardware and drivers in use"),
            Node::Storage => tr!("Disks and partitions"),
            Node::DiskMgmt => tr!("Disks, partitions and free space (read only)"),
            Node::ServicesApps => tr!("System services"),
            Node::Services => tr!("Start, stop and configure services"),
        }
    }
}

fn category_color(c: Category) -> Color32 {
    match c {
        Category::Batteries => IC_GREEN,
        Category::Bluetooth => IC_BLUE,
        Category::Cameras => IC_GRAY,
        Category::Computer => IC_BLUE,
        Category::AudioControllers => IC_ORANGE,
        Category::StorageControllers => IC_PURPLE,
        Category::UsbControllers | Category::UsbDevices => IC_GRAY,
        Category::SystemDevices => IC_GRAY,
        Category::HumanInterface => IC_TEAL,
        Category::Monitors => IC_BLUE,
        Category::Mice => IC_TEAL,
        Category::Processors => IC_GREEN,
        Category::NetworkAdapters => IC_TEAL,
        Category::DisplayAdapters => IC_BLUE,
        Category::Keyboards => IC_TEAL,
        Category::DiskDrives => IC_PURPLE,
        Category::Other => IC_YELLOW,
    }
}

fn level_color(l: Level, p: &Palette) -> Color32 {
    match l {
        Level::Critical => p.critical,
        Level::Error => p.error,
        Level::Warning => p.warn,
        Level::Information => p.info,
        Level::Verbose => p.text_muted,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SvcSort {
    Name,
    Description,
    Status,
    Startup,
}

/// Device Manager "View": by type (default) or by connection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DevGroup {
    ByType,
    ByConnection,
}

/// Scans the hardware every 2 seconds in a background thread while automatic detection is
/// on and Device Manager is open, and wakes the window only when something changed.
struct DevWatch {
    active: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Fingerprint of the list on screen.
    shown: std::sync::Arc<std::sync::atomic::AtomicU64>,
    rx: std::sync::mpsc::Receiver<Vec<Device>>,
}

fn fingerprint(devices: &[Device]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for d in devices {
        d.key().hash(&mut h);
        d.problem.hash(&mut h);
        d.driver.hash(&mut h);
    }
    h.finish()
}

impl DevWatch {
    fn start(ctx: egui::Context) -> Self {
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        let active = std::sync::Arc::new(AtomicBool::new(false));
        let shown = std::sync::Arc::new(AtomicU64::new(0));
        let (tx, rx) = std::sync::mpsc::channel();
        let (a, s) = (active.clone(), shown.clone());
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(DEV_AUTOSCAN);
                if !a.load(Ordering::Relaxed) {
                    continue;
                }
                let new = devices::scan();
                let f = fingerprint(&new);
                if f != s.load(Ordering::Relaxed) {
                    s.store(f, Ordering::Relaxed);
                    if tx.send(new).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            }
        });
        Self { active, shown, rx }
    }

    fn set_active(&self, on: bool) {
        self.active.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    /// Records what is on screen, so the watcher compares new scans with it.
    fn shown(&self, devices: &[Device]) {
        self.shown
            .store(fingerprint(devices), std::sync::atomic::Ordering::Relaxed);
    }

    /// The latest changed scan, if any.
    fn poll(&self) -> Option<Vec<Device>> {
        self.rx.try_iter().last()
    }
}

/// A device that appeared or disappeared since the previous scan.
struct DevChange {
    key: String,
    added: bool,
    /// The device itself (removed ones are drawn as a crossed-out row).
    device: Device,
    /// When the change was first on screen: the flash starts then, so a change
    /// that happens while another page is open still flashes when you come back.
    seen: Option<Instant>,
}

struct SvcProps {
    name: String,
    details: Option<Details>,
    error: Option<String>,
    task: Task<Details>,
    tab: usize,
}

/// "WinPan - Computer Management", in the current language.
pub fn window_title() -> String {
    format!("WinPan - {}", tr!("Computer Management"))
}

pub struct WinPanApp {
    node: Node,
    back: Vec<Node>,
    forward: Vec<Node>,
    expanded: HashSet<Node>,
    show_tree: bool,
    show_actions: bool,
    show_about: bool,
    status: String,
    error_dialog: Option<(String, String)>,

    theme_choice: ThemeChoice,
    /// Language picked in View → Language; `None` follows the desktop.
    lang_choice: Option<Lang>,
    system_dark: Option<bool>,
    scheme: theme::SchemeWatch,
    /// Background device scans for automatic detection (see `DevWatch`).
    dev_watch: DevWatch,

    overview: Overview,
    errors_24h: Option<usize>,
    errors_task: Task<Vec<Event>>,

    devices: Vec<Device>,
    devices_task: Task<Vec<Device>>,
    devices_loaded: bool,
    dev_collapsed: HashSet<String>,
    dev_selected: Option<String>,
    dev_props: Option<(String, usize)>,
    dev_group: DevGroup,
    dev_highlight: bool,
    dev_autoscan: bool,
    dev_changes: Vec<DevChange>,
    dev_scroll_to: Option<String>,

    services: Vec<Service>,
    services_task: Task<Vec<Service>>,
    services_loaded: bool,
    services_error: Option<String>,
    svc_selected: Option<String>,
    svc_filter: String,
    svc_sort: (SvcSort, bool),
    svc_action: Task<String>,
    svc_props: Option<SvcProps>,
    svc_extended: bool,
    svc_widths: Option<[f32; 3]>,

    query: Query,
    events: Vec<Event>,
    events_task: Task<Vec<Event>>,
    events_for: Option<Log>,
    events_error: Option<String>,
    ev_selected: Option<usize>,
    ev_search: String,
    ev_preview: bool,
    ev_props: Option<Event>,
    ev_widths: Option<[f32; 4]>,
    journal_full_access: bool,

    disks: Vec<Disk>,
    disks_task: Task<Vec<Disk>>,
    disks_loaded: bool,
    disks_error: Option<String>,
    disk_selected: Option<String>,
    disk_show_map: bool,
    disk_show_list: bool,
    disk_widths: Option<[f32; 7]>,

    jobs: Vec<sched::Job>,
    jobs_task: Task<Vec<sched::Job>>,
    jobs_loaded: bool,
    jobs_error: Option<String>,
    job_selected: Option<usize>,
    job_widths: Option<[f32; 5]>,

    accounts: Option<Accounts>,
    accounts_error: Option<String>,
    user_selected: Option<String>,
    group_selected: Option<String>,
    user_props: Option<UserProps>,
    group_props: Option<GroupProps>,
    acct_dialog: Option<AcctDialog>,
    acct_task: Task<String>,
    /// The account change running is "let me see all events".
    journal_pending: bool,
    /// WinPan is in the applications menu already.
    installed: bool,
    /// Startup check of what is missing from the desktop: (menu entry, taskbar entry).
    offer_task: Task<(bool, bool)>,
    offer: Option<(bool, bool)>,
    offer_dismissed: bool,
    users_show_system: bool,

    shares: Option<Shares>,
    share_selected: Option<usize>,

    perf: Option<perf::Sampler>,
}

fn flag(v: bool) -> String {
    if v { "1" } else { "0" }.into()
}

impl WinPanApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup(&cc.egui_ctx);
        let get = |k: &str| cc.storage.and_then(|s| s.get_string(k));
        let on = |k: &str, default: bool| get(k).map_or(default, |v| v == "1");
        // WINPAN_THEME=light|dark forces a theme (handy for screenshots and testing).
        let theme_choice = ThemeChoice::from_key(
            &std::env::var("WINPAN_THEME")
                .ok()
                .or_else(|| get("theme"))
                .unwrap_or_default(),
        );

        // Language: WINPAN_LANG, then the saved choice, then the desktop's locale.
        let lang_choice = get("lang").and_then(|c| Lang::from_code(&c));
        let lang = match std::env::var("WINPAN_LANG") {
            Ok(v) if !v.is_empty() => i18n::detect(),
            _ => lang_choice.unwrap_or_else(i18n::detect),
        };
        i18n::set(lang);
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::Title(window_title()));

        let mut expanded = HashSet::new();
        expanded.extend([
            Node::Root,
            Node::SystemTools,
            Node::Storage,
            Node::ServicesApps,
        ]);
        let node = match std::env::var("WINPAN_START").unwrap_or_default().as_str() {
            "devices" => Node::Devices,
            "services" => Node::Services,
            "events" => Node::EventLog(Log::System),
            "disks" => Node::DiskMgmt,
            "sched" => Node::Scheduler,
            "users" => Node::Users,
            "groups" => Node::Groups,
            "shares" => Node::Shares,
            "perf" => Node::Perf,
            _ => Node::Root,
        };
        expanded.extend(ancestors(node));
        let ctx = &cc.egui_ctx;
        let mut app = Self {
            node,
            back: vec![],
            forward: vec![],
            expanded,
            show_tree: on("show_tree", true),
            show_actions: on("show_actions", true),
            show_about: false,
            status: tr!("Ready").into(),
            error_dialog: None,
            theme_choice,
            lang_choice,
            system_dark: None,
            scheme: theme::SchemeWatch::start(ctx.clone()),
            dev_watch: DevWatch::start(ctx.clone()),
            overview: Overview::load(),
            errors_24h: None,
            errors_task: Task::default(),
            devices: vec![],
            devices_task: Task::default(),
            devices_loaded: false,
            dev_collapsed: HashSet::new(),
            dev_selected: None,
            dev_props: None,
            dev_group: if get("dev_group").as_deref() == Some("bus") {
                DevGroup::ByConnection
            } else {
                DevGroup::ByType
            },
            dev_highlight: on("dev_highlight", true),
            dev_autoscan: on("dev_autoscan", true),
            dev_changes: vec![],
            dev_scroll_to: None,
            services: vec![],
            services_task: Task::default(),
            services_loaded: false,
            services_error: None,
            svc_selected: None,
            svc_filter: String::new(),
            svc_sort: (SvcSort::Name, true),
            svc_action: Task::default(),
            svc_props: None,
            svc_extended: on("svc_extended", true),
            svc_widths: None,
            query: Query::default(),
            events: vec![],
            events_task: Task::default(),
            events_for: None,
            events_error: None,
            ev_selected: None,
            ev_search: String::new(),
            ev_preview: on("ev_preview", true),
            ev_props: None,
            ev_widths: None,
            journal_full_access: true,
            disks: vec![],
            disks_task: Task::default(),
            disks_loaded: false,
            disks_error: None,
            disk_selected: None,
            disk_show_map: on("disk_map", true),
            disk_show_list: on("disk_list", true),
            disk_widths: None,
            jobs: vec![],
            jobs_task: Task::default(),
            jobs_loaded: false,
            jobs_error: None,
            job_selected: None,
            job_widths: None,
            accounts: None,
            accounts_error: None,
            user_selected: None,
            group_selected: None,
            user_props: None,
            group_props: None,
            acct_dialog: None,
            acct_task: Task::default(),
            journal_pending: false,
            installed: crate::install::installed() || crate::demo::enabled(),
            offer_task: Task::default(),
            offer: None,
            offer_dismissed: on("install_offer_dismissed", false) || crate::demo::enabled(),
            users_show_system: on("users_system", false),
            shares: None,
            share_selected: None,
            perf: None,
        };
        app.apply_theme(ctx);
        // Load what the home page summarizes right away; it's cheap.
        app.reload_devices(ctx);
        app.reload_services(ctx);
        app.reload_error_count(ctx);
        app.journal_full_access = events::has_full_access();
        if !app.offer_dismissed {
            app.offer_task = Task::spawn(ctx, || Ok(crate::install::missing()));
        }
        app
    }

    // ---------------------------------------------------------------- theme

    fn apply_theme(&self, ctx: &egui::Context) {
        let pref = match self.theme_choice {
            ThemeChoice::Light => egui::ThemePreference::Light,
            ThemeChoice::Dark => egui::ThemePreference::Dark,
            ThemeChoice::System => match self.system_dark {
                Some(true) => egui::ThemePreference::Dark,
                Some(false) => egui::ThemePreference::Light,
                None => egui::ThemePreference::System,
            },
        };
        ctx.set_theme(pref);
    }

    /// Follows the desktop color scheme, so switching the desktop to dark mode switches
    /// WinPan too, without restarting. The watcher thread wakes the window only on a change.
    fn follow_system_theme(&mut self, ctx: &egui::Context) {
        let dark = self.scheme.dark();
        if dark.is_some() && dark != self.system_dark {
            self.system_dark = dark;
            self.apply_theme(ctx);
        }
    }

    /// Switches language. Everything on screen that came from the system was translated
    /// when it was read, so all of it is read again.
    fn set_language(&mut self, ctx: &egui::Context, choice: Option<Lang>) {
        self.lang_choice = choice;
        i18n::set(choice.unwrap_or_else(i18n::detect));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(window_title()));
        self.status = tr!("Ready").into();
        self.overview = Overview::load();
        self.devices_loaded = false;
        self.dev_changes.clear();
        self.dev_props = None;
        self.reload_devices(ctx);
        self.reload_services(ctx);
        self.svc_props = None;
        self.svc_widths = None;
        self.reload_error_count(ctx);
        self.events_for = None;
        self.ev_props = None;
        self.ev_widths = None;
        self.disks_loaded = false;
        self.disk_widths = None;
        self.jobs_loaded = false;
        self.job_widths = None;
        self.accounts = None;
        self.user_props = None;
        self.group_props = None;
        self.shares = None;
    }

    fn set_theme_choice(&mut self, ctx: &egui::Context, c: ThemeChoice) {
        self.theme_choice = c;
        self.apply_theme(ctx);
    }

    // ---------------------------------------------------------------- loading

    fn navigate(&mut self, node: Node) {
        if node != self.node {
            self.back.push(self.node);
            self.forward.clear();
            self.node = node;
        }
    }

    fn poll_tasks(&mut self, ctx: &egui::Context) {
        // Automatic detection: the watcher only sends a scan that differs from the list
        // on screen, so nothing is redrawn while the hardware stays the same.
        self.dev_watch
            .set_active(self.node == Node::Devices && self.dev_autoscan && self.devices_loaded);
        if let Some(perf) = &self.perf {
            perf.visible.store(
                self.node == Node::Perf,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        let watched = self.dev_watch.poll();
        if let Some(r) = self.devices_task.poll().or(watched.map(Ok)) {
            let new = r.unwrap_or_default();
            self.dev_watch.shown(&new);
            if self.devices_loaded {
                self.diff_devices(&new);
            }
            self.devices = new;
            self.devices_loaded = true;
        }
        if let Some(r) = self.services_task.poll() {
            self.services_loaded = true;
            self.svc_widths = None;
            match r {
                Ok(s) => {
                    self.services = s;
                    self.services_error = None;
                }
                Err(e) => self.services_error = Some(e),
            }
        }
        if let Some(Ok(m)) = self.offer_task.poll() {
            self.offer = (m.0 || m.1).then_some(m);
        }
        if let Some(r) = self.acct_task.poll() {
            match r {
                Ok(msg) => self.status = format!("✔ {msg}"),
                Err(e) => {
                    self.status = tr!("Operation failed").into();
                    self.error_dialog = Some((tr!("Local Users and Groups").into(), e));
                }
            }
            self.reload_accounts();
            if std::mem::take(&mut self.journal_pending) {
                self.journal_full_access = events::has_full_access();
                if self.journal_full_access {
                    self.events_for = None;
                    self.reload_error_count(ctx);
                }
            }
            // Show what the system has now, not what was typed.
            if let Some(p) = &mut self.user_props {
                p.draft = None;
            }
            if let Some(p) = &mut self.group_props {
                p.draft = None;
            }
        }
        if let Some(r) = self.svc_action.poll() {
            match r {
                Ok(msg) => self.status = format!("✔ {msg}"),
                Err(e) => {
                    self.status = tr!("Operation failed").into();
                    self.error_dialog = Some((tr!("Operation").into(), e));
                }
            }
            self.reload_services(ctx);
            if self.jobs_loaded {
                self.reload_jobs(ctx);
            }
            if let Some(p) = &mut self.svc_props {
                let name = p.name.clone();
                p.task = Task::spawn(ctx, move || services::details(&name));
            }
        }
        if let Some(p) = &mut self.svc_props
            && let Some(r) = p.task.poll()
        {
            match r {
                Ok(d) => p.details = Some(d),
                Err(e) => p.error = Some(e),
            }
        }
        if let Some(r) = self.events_task.poll() {
            self.ev_widths = None;
            match r {
                Ok(e) => {
                    self.events = e;
                    self.events_error = None;
                }
                Err(e) => {
                    self.events.clear();
                    self.events_error = Some(e);
                }
            }
            self.ev_selected = None;
        }
        if let Some(r) = self.errors_task.poll() {
            self.errors_24h = r.ok().map(|v| v.len());
        }
        if let Some(r) = self.disks_task.poll() {
            self.disks_loaded = true;
            self.disk_widths = None;
            match r {
                Ok(d) => {
                    self.disks = d;
                    self.disks_error = None;
                }
                Err(e) => self.disks_error = Some(e),
            }
        }
        if let Some(r) = self.jobs_task.poll() {
            self.jobs_loaded = true;
            self.job_widths = None;
            let sel = self.selected_job().map(|j| (j.kind, j.name.clone()));
            match r {
                Ok(j) => {
                    self.jobs = j;
                    self.jobs_error = None;
                }
                Err(e) => self.jobs_error = Some(e),
            }
            // Keep the same job selected after a reload.
            self.job_selected =
                sel.and_then(|(k, n)| self.jobs.iter().position(|j| j.kind == k && j.name == n));
        }
    }

    /// Compares a new device scan with the previous one and records what changed.
    fn diff_devices(&mut self, new: &[Device]) {
        let old_keys: HashSet<String> = self.devices.iter().map(Device::key).collect();
        let new_keys: HashSet<String> = new.iter().map(Device::key).collect();
        let added: Vec<Device> = new
            .iter()
            .filter(|d| !old_keys.contains(&d.key()))
            .cloned()
            .collect();
        let removed: Vec<Device> = self
            .devices
            .iter()
            .filter(|d| !new_keys.contains(&d.key()))
            .cloned()
            .collect();
        if added.is_empty() && removed.is_empty() {
            return;
        }
        let mut first = None;
        for (d, is_added) in added
            .iter()
            .map(|d| (d, true))
            .chain(removed.iter().map(|d| (d, false)))
        {
            let key = d.key();
            self.dev_changes.retain(|c| c.key != key);
            // Make sure the change is visible: open its group in both views.
            self.dev_collapsed.remove(d.category.label());
            self.dev_collapsed.remove(&d.bus);
            first.get_or_insert(key.clone());
            self.dev_changes.push(DevChange {
                key,
                added: is_added,
                device: d.clone(),
                seen: None,
            });
        }
        if self.dev_highlight {
            self.dev_scroll_to = first;
        }
        self.status = match (added.as_slice(), removed.as_slice()) {
            ([d], []) => tr!("🔌 New device detected: {}", d.name),
            ([], [d]) => tr!(
                "⏏ Device removed: {} (it stays crossed out in the list for {} seconds)",
                d.name,
                DEV_MARK_FOR.as_secs()
            ),
            (a, r) => tr!("Hardware changes: {} added, {} removed", a.len(), r.len()),
        };
        if self
            .dev_selected
            .as_ref()
            .is_some_and(|k| !new_keys.contains(k))
        {
            self.dev_selected = None;
        }
    }

    fn ensure_loaded(&mut self, ctx: &egui::Context) {
        match self.node {
            Node::Devices if !self.devices_loaded && !self.devices_task.busy() => {
                self.reload_devices(ctx)
            }
            Node::Services if !self.services_loaded && !self.services_task.busy() => {
                self.reload_services(ctx)
            }
            Node::EventLog(log) if self.events_for != Some(log) && !self.events_task.busy() => {
                self.query.log = log;
                self.reload_events(ctx);
            }
            Node::DiskMgmt if !self.disks_loaded && !self.disks_task.busy() => {
                self.reload_disks(ctx)
            }
            Node::Scheduler if !self.jobs_loaded && !self.jobs_task.busy() => self.reload_jobs(ctx),
            Node::Users | Node::Groups | Node::LocalUsers if self.accounts.is_none() => {
                self.reload_accounts()
            }
            Node::Shares if self.shares.is_none() => self.shares = Some(shares::load()),
            Node::Perf if self.perf.is_none() => {
                self.perf = Some(perf::Sampler::start(ctx.clone()))
            }
            _ => {}
        }
    }

    fn reload_devices(&mut self, ctx: &egui::Context) {
        self.devices_task = Task::spawn(ctx, || Ok(devices::scan()));
    }
    fn reload_services(&mut self, ctx: &egui::Context) {
        self.services_task = Task::spawn(ctx, services::list);
    }
    fn reload_events(&mut self, ctx: &egui::Context) {
        let q = self.query.clone();
        self.events_for = Some(q.log);
        self.events_task = Task::spawn(ctx, move || events::fetch(&q));
    }
    fn reload_error_count(&mut self, ctx: &egui::Context) {
        let q = Query {
            levels: [true, true, false, false, false],
            since: Since::Day,
            limit: 999,
            ..Query::default()
        };
        self.errors_task = Task::spawn(ctx, move || events::fetch(&q));
    }
    fn reload_disks(&mut self, ctx: &egui::Context) {
        self.disks_task = Task::spawn(ctx, disks::scan);
    }
    fn reload_jobs(&mut self, ctx: &egui::Context) {
        self.jobs_task = Task::spawn(ctx, sched::list);
    }
    fn reload_accounts(&mut self) {
        match users::load() {
            Ok(a) => {
                self.accounts = Some(a);
                self.accounts_error = None;
            }
            Err(e) => {
                self.accounts = Some(Accounts {
                    users: vec![],
                    groups: vec![],
                });
                self.accounts_error = Some(e);
            }
        }
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        match self.node {
            Node::Root | Node::SystemTools | Node::Storage | Node::ServicesApps => {
                self.overview = Overview::load();
                self.reload_devices(ctx);
                self.reload_services(ctx);
                self.reload_error_count(ctx);
            }
            Node::Devices => self.reload_devices(ctx),
            Node::Services => self.reload_services(ctx),
            Node::EventLog(_) | Node::EventViewer => {
                self.reload_events(ctx);
                self.reload_error_count(ctx);
            }
            Node::DiskMgmt => self.reload_disks(ctx),
            Node::Scheduler => self.reload_jobs(ctx),
            Node::LocalUsers | Node::Users | Node::Groups => self.reload_accounts(),
            Node::Shares => self.shares = Some(shares::load()),
            Node::Perf => {}
        }
        self.status = tr!("Refreshed").into();
    }

    fn service_action(&mut self, ctx: &egui::Context, action: Action, unit: String) {
        self.status = format!("{} {}…", action.label(), unit);
        self.svc_action = Task::spawn(ctx, move || {
            services::perform(action, &unit)?;
            Ok(tr!("Service {} {}.", unit, action.done_msg()))
        });
    }

    /// Runs, enables or disables a scheduled task (systemd timer).
    fn job_action(&mut self, ctx: &egui::Context, action: Action, job: &sched::Job) {
        let user = job.kind == sched::Kind::UserTimer;
        // "Run now" starts the service the timer triggers; enable/disable act on the timer.
        let (unit, msg) = match action {
            Action::Start => (job.action.clone(), tr!("Task {} started.", job.name)),
            Action::Enable => (job.name.clone(), tr!("Task {} enabled.", job.name)),
            _ => (job.name.clone(), tr!("Task {} disabled.", job.name)),
        };
        self.status = format!("{} {}…", action.label(), job.name);
        self.svc_action = Task::spawn(ctx, move || {
            services::perform_as(action, &unit, user)?;
            if action != Action::Start {
                // Enabling a timer arms it only from the next boot: start/stop it now too.
                let follow = if action == Action::Enable {
                    Action::Start
                } else {
                    Action::Stop
                };
                services::perform_as(follow, &unit, user)?;
            }
            Ok(msg)
        });
    }

    fn open_service_props(&mut self, ctx: &egui::Context, name: String) {
        let n = name.clone();
        self.svc_props = Some(SvcProps {
            name,
            details: None,
            error: None,
            task: Task::spawn(ctx, move || services::details(&n)),
            tab: 0,
        });
    }

    fn show_events_filtered(&mut self, ctx: &egui::Context, unit: String, only_errors: bool) {
        self.query.unit = unit;
        self.query.log = Log::System;
        if only_errors {
            self.query.levels = [true, true, false, false, false];
            self.query.since = Since::Day;
        }
        self.expanded.insert(Node::EventViewer);
        self.expanded.insert(Node::SystemTools);
        self.navigate(Node::EventLog(Log::System));
        self.reload_events(ctx);
    }

    fn failed_services(&self) -> Vec<&Service> {
        self.services
            .iter()
            .filter(|s| s.active_state == "failed")
            .collect()
    }

    fn device_problems(&self) -> usize {
        self.devices.iter().filter(|d| d.problem.is_some()).count()
    }

    // ------------------------------------------------------------ selection

    fn selected_device(&self) -> Option<&Device> {
        let k = self.dev_selected.as_ref()?;
        self.devices.iter().find(|d| &d.key() == k)
    }

    fn selected_service(&self) -> Option<&Service> {
        let n = self.svc_selected.as_ref()?;
        self.services.iter().find(|s| &s.name == n)
    }

    fn selected_event(&self) -> Option<&Event> {
        self.filtered_events().get(self.ev_selected?).copied()
    }

    fn selected_volume(&self) -> Option<&Volume> {
        let p = self.disk_selected.as_ref()?;
        disks::flat_volumes(&self.disks)
            .into_iter()
            .find(|v| &v.path == p)
    }

    fn selected_job(&self) -> Option<&sched::Job> {
        self.jobs.get(self.job_selected?)
    }

    fn selected_share(&self) -> Option<&Share> {
        self.shares.as_ref()?.shares.get(self.share_selected?)
    }

    // ---------------------------------------------------------------- chrome

    fn menu_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let acts = self.acts();
        let mut run: Option<Cmd> = None;
        let item = |ui: &mut Ui, a: &Act, run: &mut Option<Cmd>| {
            let text = format!("{}  {}", a.glyph, a.label);
            let r = match a.checked {
                Some(c) => {
                    let mut v = c;
                    ui.add_enabled(a.enabled, egui::Checkbox::new(&mut v, &a.label))
                }
                None => {
                    ui.add_enabled(a.enabled, egui::Button::new(text).shortcut_text(a.shortcut))
                }
            };
            if r.clicked() {
                *run = Some(a.cmd);
                ui.close();
            }
        };
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(tr!("File"), |ui| {
                if !self.installed
                    && ui
                        .button(tr!("📥  Add to the applications menu"))
                        .on_hover_text(tr!(
                            "Copies WinPan to ~/.local/bin and adds \"Computer Management\" to the applications menu."
                        ))
                        .clicked()
                {
                    match crate::install::install(false) {
                        Ok(m) => {
                            self.installed = true;
                            self.status = format!("✔ {}", m.lines().next().unwrap_or(""));
                        }
                        Err(e) => self.error_dialog = Some((tr!("Install").into(), e)),
                    }
                    ui.close();
                }
                if ui.button(tr!("Exit")).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button(tr!("Action"), |ui| {
                let mut last = None;
                for a in acts.iter().filter(|a| a.scope != Scope::View) {
                    if last.is_some_and(|s| s != a.scope) {
                        ui.separator();
                    }
                    last = Some(a.scope);
                    item(ui, a, &mut run);
                }
            });
            ui.menu_button(tr!("View"), |ui| {
                let view: Vec<&Act> = acts.iter().filter(|a| a.scope == Scope::View).collect();
                for a in &view {
                    item(ui, a, &mut run);
                }
                if !view.is_empty() {
                    ui.separator();
                }
                ui.checkbox(&mut self.show_tree, tr!("Console tree"));
                ui.checkbox(&mut self.show_actions, tr!("Action pane"));
                ui.separator();
                ui.label(RichText::new(tr!("Theme")).weak());
                for c in [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark] {
                    if ui.radio(self.theme_choice == c, c.label()).clicked() {
                        self.set_theme_choice(&ctx, c);
                        ui.close();
                    }
                }
                ui.separator();
                ui.menu_button(tr!("🌐  Language"), |ui| {
                    if ui
                        .radio(
                            self.lang_choice.is_none(),
                            tr!("Automatic (as the desktop)"),
                        )
                        .clicked()
                    {
                        self.set_language(&ctx, None);
                        ui.close();
                    }
                    for l in Lang::ALL {
                        if ui
                            .radio(self.lang_choice == Some(l), l.native_name())
                            .clicked()
                        {
                            self.set_language(&ctx, Some(l));
                            ui.close();
                        }
                    }
                });
                ui.separator();
                ui.label(
                    RichText::new(tr!("Zoom: Ctrl + / Ctrl − / Ctrl 0"))
                        .weak()
                        .small(),
                );
            });
            ui.menu_button("?", |ui| {
                if ui.button(tr!("About WinPan")).clicked() {
                    self.show_about = true;
                    ui.close();
                }
                if ui.button(tr!("♥  Support WinPan on Ko-fi")).clicked() {
                    let _ = open_with_desktop(KOFI);
                    ui.close();
                }
            });
        });
        if let Some(c) = run {
            self.run(&ctx, c);
        }
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let acts = self.acts();
        let mut run: Option<Cmd> = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let tool = |ui: &mut Ui, enabled: bool, selected: bool, glyph: &str, tip: &str| {
                ui.add_enabled(
                    enabled,
                    egui::Button::new(RichText::new(glyph).size(16.0))
                        .frame_when_inactive(selected)
                        .selected(selected)
                        .min_size(vec2(30.0, 26.0)),
                )
                .on_hover_text(tip)
                .on_disabled_hover_text(tip)
                .clicked()
            };
            if tool(ui, !self.back.is_empty(), false, "⬅", tr!("Back (Alt+←)")) {
                self.go_back();
            }
            if tool(
                ui,
                !self.forward.is_empty(),
                false,
                "➡",
                tr!("Forward (Alt+→)"),
            ) {
                self.go_forward();
            }
            if tool(ui, self.node != Node::Root, false, "⬆", tr!("Up one level"))
                && let Some(parent) = parent_of(self.node)
            {
                self.navigate(parent);
            }
            ui.separator();
            if tool(ui, true, self.show_tree, "🗐", tr!("Show/hide console tree")) {
                self.show_tree = !self.show_tree;
            }
            if tool(ui, true, false, "⟳", tr!("Refresh (F5)")) {
                run = Some(Cmd::Refresh);
            }
            if tool(
                ui,
                true,
                self.show_actions,
                "☰",
                tr!("Show/hide Action pane"),
            ) {
                self.show_actions = !self.show_actions;
            }
            // The buttons of the current screen, like the MMC snap-in toolbar.
            let mut last = None;
            for a in acts.iter().filter(|a| a.toolbar) {
                if last != Some(a.scope) {
                    ui.separator();
                    last = Some(a.scope);
                }
                let mut tip = a.label.clone();
                if !a.shortcut.is_empty() {
                    tip.push_str(&format!(" ({})", a.shortcut));
                }
                if let Some(c) = a.checked {
                    tip.push_str(if c { tr!(" — on") } else { tr!(" — off") });
                }
                let glyph = RichText::new(a.glyph).size(16.0).color(if a.enabled {
                    a.color
                } else {
                    a.color.gamma_multiply(0.35)
                });
                let checked = a.checked.unwrap_or(false);
                let r = ui
                    .add_enabled(
                        a.enabled,
                        egui::Button::new(glyph)
                            .frame_when_inactive(checked)
                            .selected(checked)
                            .min_size(vec2(30.0, 26.0)),
                    )
                    .on_hover_text(&tip)
                    .on_disabled_hover_text(&tip);
                if r.clicked() {
                    run = Some(a.cmd);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dark = ui.visuals().dark_mode;
                let (glyph, tip) = if dark {
                    ("☀", tr!("Switch to the light theme"))
                } else {
                    ("🌙", tr!("Switch to the dark theme"))
                };
                if tool(ui, true, false, glyph, tip) {
                    let c = if dark {
                        ThemeChoice::Light
                    } else {
                        ThemeChoice::Dark
                    };
                    self.set_theme_choice(&ctx, c);
                }
                if self.theme_choice != ThemeChoice::System
                    && ui
                        .add(
                            egui::Button::new(RichText::new(tr!("Automatic")).small())
                                .frame_when_inactive(false),
                        )
                        .on_hover_text(tr!("Follow the system theme again"))
                        .clicked()
                {
                    self.set_theme_choice(&ctx, ThemeChoice::System);
                }
            });
        });
        if let Some(c) = run {
            self.run(&ctx, c);
        }
    }

    fn go_back(&mut self) {
        if let Some(n) = self.back.pop() {
            self.forward.push(self.node);
            self.node = n;
        }
    }

    fn go_forward(&mut self) {
        if let Some(n) = self.forward.pop() {
            self.back.push(self.node);
            self.node = n;
        }
    }

    fn open_selected_props(&mut self, ctx: &egui::Context) {
        match self.node {
            Node::Devices => {
                if let Some(k) = self.dev_selected.clone() {
                    self.dev_props = Some((k, 0));
                }
            }
            Node::Services => {
                if let Some(n) = self.svc_selected.clone() {
                    self.open_service_props(ctx, n);
                }
            }
            Node::EventLog(_) => self.ev_props = self.selected_event().cloned(),
            Node::Users => self.user_props = self.user_selected.clone().map(UserProps::new),
            Node::Groups => self.group_props = self.group_selected.clone().map(GroupProps::new),
            _ => {}
        }
    }

    fn tree(&mut self, ui: &mut Ui, node: Node, depth: usize) {
        let children = node.children();
        let open = self.expanded.contains(&node);
        let (glyph, color) = node.icon();
        let badge = match node {
            Node::Devices if self.device_problems() > 0 => Some(("⚠", pal(ui).warn)),
            Node::Services if !self.failed_services().is_empty() => Some(("✖", pal(ui).error)),
            _ => None,
        };
        let row = tree_row(
            ui,
            depth,
            (!children.is_empty()).then_some(open),
            glyph,
            color,
            &node.label(),
            self.node == node,
            badge,
            None,
        );
        if row.toggle || (row.resp.double_clicked() && !children.is_empty()) {
            if open {
                self.expanded.remove(&node);
            } else {
                self.expanded.insert(node);
            }
        }
        if row.resp.clicked() && !row.toggle {
            self.navigate(node);
        }
        if open {
            for c in children {
                self.tree(ui, c, depth + 1);
            }
        }
    }

    fn actions_pane(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        let acts = self.acts();
        let mut run: Option<Cmd> = None;
        let section = |ui: &mut Ui, title: &str| {
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(p.header_band)
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(title).strong()).truncate());
                });
        };
        let link = |ui: &mut Ui, a: &Act, run: &mut Option<Cmd>| {
            if !a.enabled && a.scope == Scope::Item {
                // Like Windows: actions that don't apply right now are simply not listed.
                return;
            }
            let glyph = match a.checked {
                Some(true) => RichText::new("☑").color(p.accent),
                Some(false) => RichText::new("☐").color(p.text_muted),
                None => RichText::new(a.glyph).color(a.color),
            };
            let r = ui.add_enabled(
                a.enabled,
                egui::Button::new((glyph, RichText::new(&a.label)))
                    .frame_when_inactive(false)
                    .min_size(vec2(ui.available_width(), 24.0)),
            );
            if r.clicked() {
                *run = Some(a.cmd);
            }
        };
        ui.add_space(6.0);
        ui.label(RichText::new(tr!("Actions")).size(15.0).strong());
        section(ui, &self.node.label());
        for a in acts.iter().filter(|a| a.scope == Scope::Page) {
            link(ui, a, &mut run);
        }
        let view: Vec<&Act> = acts.iter().filter(|a| a.scope == Scope::View).collect();
        if !view.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(tr!("View")).small().color(p.text_muted));
            for a in view {
                link(ui, a, &mut run);
            }
        }
        if self.node == Node::DiskMgmt {
            ui.add_space(6.0);
            ui.label(RichText::new(tr!("🔒 Read only")).color(p.accent));
            ui.label(
                RichText::new(tr!(
                    "Formatting, partitioning and mounting are not available."
                ))
                .small()
                .color(p.text_muted),
            );
        }
        if let Some(title) = self.selection_title() {
            section(ui, &title);
            for a in acts.iter().filter(|a| a.scope == Scope::Item) {
                link(ui, a, &mut run);
            }
        }
        if let Some(c) = run {
            self.run(&ctx, c);
        }
    }
}

impl eframe::App for WinPanApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("theme", self.theme_choice.key().into());
        storage.set_string("lang", self.lang_choice.map_or("", |l| l.code()).into());
        storage.set_string("show_tree", flag(self.show_tree));
        storage.set_string("show_actions", flag(self.show_actions));
        storage.set_string("dev_highlight", flag(self.dev_highlight));
        storage.set_string("dev_autoscan", flag(self.dev_autoscan));
        storage.set_string(
            "dev_group",
            match self.dev_group {
                DevGroup::ByType => "type",
                DevGroup::ByConnection => "bus",
            }
            .into(),
        );
        storage.set_string("svc_extended", flag(self.svc_extended));
        storage.set_string("ev_preview", flag(self.ev_preview));
        storage.set_string("disk_map", flag(self.disk_show_map));
        storage.set_string("disk_list", flag(self.disk_show_list));
        storage.set_string("users_system", flag(self.users_show_system));
        storage.set_string("install_offer_dismissed", flag(self.offer_dismissed));
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.follow_system_theme(&ctx);
        self.poll_tasks(&ctx);
        self.ensure_loaded(&ctx);

        let (f5, back, fwd, space) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::F5),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::Space),
            )
        });
        if space && self.node == Node::Perf && no_text_focus(ui) {
            self.run(&ctx, Cmd::PerfPause);
        }
        if f5 {
            self.refresh(&ctx);
        }
        if back {
            self.go_back();
        }
        if fwd {
            self.go_forward();
        }

        let p = pal(ui);
        egui::Panel::top("menu")
            .frame(
                egui::Frame::new()
                    .fill(p.window)
                    .inner_margin(egui::Margin::symmetric(6, 3)),
            )
            .show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(p.window)
                    .inner_margin(egui::Margin::symmetric(6, 3)),
            )
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(p.window)
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.status).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme = match self.theme_choice {
                            ThemeChoice::System => tr!("Theme: automatic"),
                            ThemeChoice::Light => tr!("Theme: light"),
                            ThemeChoice::Dark => tr!("Theme: dark"),
                        };
                        ui.label(RichText::new(theme).small().color(p.text_muted));
                        if crate::demo::enabled() {
                            ui.separator();
                            ui.label(
                                RichText::new(tr!("DEMO MODE: sample data"))
                                    .small()
                                    .color(p.warn),
                            );
                        }
                    });
                });
            });
        if self.show_tree {
            egui::Panel::left("tree")
                .resizable(true)
                .default_size(260.0)
                .min_size(170.0)
                .frame(
                    egui::Frame::new()
                        .fill(p.sidebar)
                        .inner_margin(egui::Margin::symmetric(6, 6)),
                )
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            self.tree(ui, Node::Root, 0);
                        });
                });
        }
        if self.show_actions {
            egui::Panel::right("actions")
                .resizable(true)
                .default_size(220.0)
                .min_size(160.0)
                .frame(
                    egui::Frame::new()
                        .fill(p.sidebar)
                        .inner_margin(egui::Margin::symmetric(8, 4)),
                )
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    self.actions_pane(ui);
                });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.window)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ui, |ui| match self.node {
                Node::Devices => self.page_devices(ui),
                Node::Services => self.page_services(ui),
                Node::EventLog(l) => self.page_events(ui, l),
                Node::DiskMgmt => self.page_disks(ui),
                Node::Scheduler => self.page_sched(ui),
                Node::Users => self.page_users(ui),
                Node::Groups => self.page_groups(ui),
                Node::Shares => self.page_shares(ui),
                Node::Perf => self.page_perf(ui),
                n => self.page_home(ui, n),
            });

        self.device_window(&ctx);
        self.service_window(&ctx);
        self.event_window(&ctx);
        self.user_window(&ctx);
        self.group_window(&ctx);
        self.account_dialog(&ctx);

        if self.show_about {
            egui::Window::new(tr!("About WinPan"))
                .open(&mut self.show_about)
                .collapsible(false)
                .resizable(false)
                .show(&ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("💻").size(34.0).color(IC_BLUE));
                        ui.vertical(|ui| {
                            ui.label(RichText::new("WinPan").size(20.0).strong());
                            ui.label(tr!("Version {}", env!("CARGO_PKG_VERSION")));
                        });
                    });
                    ui.add_space(6.0);
                    ui.label(tr!("Windows-style Computer Management for Linux."));
                    ui.horizontal(|ui| {
                        ui.hyperlink_to("GitHub", "https://github.com/Nuked88/winpan");
                        ui.label("·");
                        ui.hyperlink_to(tr!("♥ Support me on Ko-fi"), KOFI);
                    });
                    ui.label(
                        RichText::new(
                            tr!("Devices: sysfs · Services and tasks: systemd · Events: journald · Disks: lsblk (read only) · Performance: /proc"),
                        )
                        .small()
                        .color(pal(ui).text_muted),
                    );
                });
        }
        if let Some((title, msg)) = self.error_dialog.clone() {
            let mut open = true;
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .default_width(420.0)
                .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .open(&mut open)
                .show(&ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("✖").size(26.0).color(pal(ui).error));
                        ui.add(egui::Label::new(msg).wrap());
                    });
                    ui.add_space(8.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if ui.button("   OK   ").clicked() {
                            self.error_dialog = None;
                        }
                    });
                });
            if !open {
                self.error_dialog = None;
            }
        }
    }
}
