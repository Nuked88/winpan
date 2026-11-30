//! The main window: console tree on the left, details in the middle,
//! "Azioni" pane on the right — the classic Windows MMC layout.

use crate::devices::{self, Category, Device};
use crate::disks::{self, Disk, Segment, Volume};
use crate::events::{self, Event, Level, Log, Query, Since};
use crate::overview::Overview;
use crate::services::{self, Action, Details, Service};
use crate::theme::{self, Palette, ThemeChoice, pal};
use crate::util::{Task, human_size};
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

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Node {
    Root,
    SystemTools,
    EventViewer,
    EventLog(Log),
    Devices,
    Storage,
    DiskMgmt,
    ServicesApps,
    Services,
}

impl Node {
    fn label(self) -> String {
        match self {
            Node::Root => "Gestione computer (locale)".into(),
            Node::SystemTools => "Utilità di sistema".into(),
            Node::EventViewer => "Visualizzatore eventi".into(),
            Node::EventLog(l) => l.label().into(),
            Node::Devices => "Gestione dispositivi".into(),
            Node::Storage => "Archiviazione".into(),
            Node::DiskMgmt => "Gestione disco".into(),
            Node::ServicesApps => "Servizi e applicazioni".into(),
            Node::Services => "Servizi".into(),
        }
    }

    fn icon(self) -> (&'static str, Color32) {
        match self {
            Node::Root => ("💻", IC_BLUE),
            Node::SystemTools => ("🛠", IC_GRAY),
            Node::ServicesApps => ("🛠", IC_GRAY),
            Node::EventViewer => ("📋", IC_ORANGE),
            Node::EventLog(Log::Kernel) => ("🐧", IC_ORANGE),
            Node::EventLog(Log::User) => ("👤", IC_ORANGE),
            Node::EventLog(_) => ("📄", IC_ORANGE),
            Node::Devices => ("🖥", IC_TEAL),
            Node::Storage => ("🗄", IC_PURPLE),
            Node::DiskMgmt => ("🖴", IC_PURPLE),
            Node::Services => ("⚙", IC_GREEN),
        }
    }

    fn children(self) -> Vec<Node> {
        match self {
            Node::Root => vec![Node::SystemTools, Node::Storage, Node::ServicesApps],
            Node::SystemTools => vec![Node::EventViewer, Node::Devices],
            Node::EventViewer => vec![
                Node::EventLog(Log::System),
                Node::EventLog(Log::CurrentBoot),
                Node::EventLog(Log::Kernel),
                Node::EventLog(Log::User),
            ],
            Node::Storage => vec![Node::DiskMgmt],
            Node::ServicesApps => vec![Node::Services],
            _ => vec![],
        }
    }

    fn description(self) -> &'static str {
        match self {
            Node::Root => "Strumenti per gestire questo computer",
            Node::SystemTools => "Visualizzatore eventi e Gestione dispositivi",
            Node::EventViewer => "Registri di sistema: errori, avvisi e informazioni",
            Node::EventLog(Log::System) => "Tutti gli eventi registrati dal sistema",
            Node::EventLog(Log::CurrentBoot) => "Eventi dall'ultima accensione",
            Node::EventLog(Log::Kernel) => "Messaggi del kernel e dei driver",
            Node::EventLog(Log::User) => "Eventi delle tue applicazioni",
            Node::Devices => "Hardware installato e driver in uso",
            Node::Storage => "Dischi e partizioni",
            Node::DiskMgmt => "Dischi, partizioni e spazio libero (sola lettura)",
            Node::ServicesApps => "Servizi di sistema",
            Node::Services => "Avvia, arresta e configura i servizi",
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

struct SvcProps {
    name: String,
    details: Option<Details>,
    error: Option<String>,
    task: Task<Details>,
    tab: usize,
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
    system_dark: Option<bool>,
    theme_task: Task<Option<bool>>,
    theme_checked: Option<Instant>,

    overview: Overview,
    errors_24h: Option<usize>,
    errors_task: Task<Vec<Event>>,

    devices: Vec<Device>,
    devices_task: Task<Vec<Device>>,
    devices_loaded: bool,
    dev_collapsed: HashSet<Category>,
    dev_selected: Option<usize>,
    dev_props: Option<(usize, usize)>,

    services: Vec<Service>,
    services_task: Task<Vec<Service>>,
    services_loaded: bool,
    services_error: Option<String>,
    svc_selected: Option<String>,
    svc_filter: String,
    svc_sort: (SvcSort, bool),
    svc_action: Task<String>,
    svc_props: Option<SvcProps>,

    query: Query,
    events: Vec<Event>,
    events_task: Task<Vec<Event>>,
    events_for: Option<Log>,
    events_error: Option<String>,
    ev_selected: Option<usize>,
    ev_search: String,
    journal_full_access: bool,

    disks: Vec<Disk>,
    disks_task: Task<Vec<Disk>>,
    disks_loaded: bool,
    disks_error: Option<String>,
    disk_selected: Option<String>,
}

impl WinPanApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup(&cc.egui_ctx);
        let get = |k: &str| cc.storage.and_then(|s| s.get_string(k));
        // WINPAN_THEME=light|dark forces a theme (handy for screenshots and testing).
        let theme_choice = ThemeChoice::from_key(
            &std::env::var("WINPAN_THEME")
                .ok()
                .or_else(|| get("theme"))
                .unwrap_or_default(),
        );
        let show_tree = get("show_tree").is_none_or(|v| v != "0");
        let show_actions = get("show_actions").is_none_or(|v| v != "0");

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
            _ => Node::Root,
        };
        if matches!(node, Node::EventLog(_)) {
            expanded.insert(Node::EventViewer);
        }
        let ctx = &cc.egui_ctx;
        let mut app = Self {
            node,
            back: vec![],
            forward: vec![],
            expanded,
            show_tree,
            show_actions,
            show_about: false,
            status: "Pronto".into(),
            error_dialog: None,
            theme_choice,
            system_dark: None,
            theme_task: Task::default(),
            theme_checked: None,
            overview: Overview::load(),
            errors_24h: None,
            errors_task: Task::default(),
            devices: vec![],
            devices_task: Task::default(),
            devices_loaded: false,
            dev_collapsed: HashSet::new(),
            dev_selected: None,
            dev_props: None,
            services: vec![],
            services_task: Task::default(),
            services_loaded: false,
            services_error: None,
            svc_selected: None,
            svc_filter: String::new(),
            svc_sort: (SvcSort::Name, true),
            svc_action: Task::default(),
            svc_props: None,
            query: Query::default(),
            events: vec![],
            events_task: Task::default(),
            events_for: None,
            events_error: None,
            ev_selected: None,
            ev_search: String::new(),
            journal_full_access: true,
            disks: vec![],
            disks_task: Task::default(),
            disks_loaded: false,
            disks_error: None,
            disk_selected: None,
        };
        app.apply_theme(ctx);
        // Load what the home page summarizes right away; it's cheap.
        app.reload_devices(ctx);
        app.reload_services(ctx);
        app.reload_error_count(ctx);
        app.journal_full_access = events::has_full_access();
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

    /// Re-reads the desktop color scheme every few seconds, so switching the
    /// desktop to dark mode switches WinPan too, without restarting.
    fn follow_system_theme(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.theme_task.poll() {
            let dark = r.ok().flatten();
            if dark != self.system_dark {
                self.system_dark = dark;
                self.apply_theme(ctx);
            }
        }
        if self.theme_choice != ThemeChoice::System {
            return;
        }
        let due = self
            .theme_checked
            .is_none_or(|t| t.elapsed() > Duration::from_secs(3));
        if due && !self.theme_task.busy() {
            self.theme_checked = Some(Instant::now());
            self.theme_task = Task::spawn(ctx, || Ok(theme::detect_system_dark()));
        }
        ctx.request_repaint_after(Duration::from_secs(3));
    }

    fn set_theme_choice(&mut self, ctx: &egui::Context, c: ThemeChoice) {
        self.theme_choice = c;
        self.theme_checked = None;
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
        if let Some(r) = self.devices_task.poll() {
            self.devices = r.unwrap_or_default();
            self.devices_loaded = true;
            self.dev_selected = None;
            self.dev_props = None;
        }
        if let Some(r) = self.services_task.poll() {
            self.services_loaded = true;
            match r {
                Ok(s) => {
                    self.services = s;
                    self.services_error = None;
                }
                Err(e) => self.services_error = Some(e),
            }
        }
        if let Some(r) = self.svc_action.poll() {
            match r {
                Ok(msg) => self.status = format!("✔ {msg}"),
                Err(e) => {
                    self.status = "Operazione non riuscita".into();
                    self.error_dialog = Some(("Servizi".into(), e));
                }
            }
            self.reload_services(ctx);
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
            match r {
                Ok(d) => {
                    self.disks = d;
                    self.disks_error = None;
                }
                Err(e) => self.disks_error = Some(e),
            }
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
        }
        self.status = "Aggiornato".into();
    }

    fn service_action(&mut self, ctx: &egui::Context, action: Action, unit: String) {
        self.status = format!("{} {}…", action.label(), unit);
        self.svc_action = Task::spawn(ctx, move || {
            services::perform(action, &unit)?;
            Ok(format!("Servizio {unit} {}.", action.done_msg()))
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

    // ---------------------------------------------------------------- chrome

    fn menu_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Esci").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Azione", |ui| {
                if ui.button("⟳  Aggiorna            F5").clicked() {
                    self.refresh(&ctx);
                    ui.close();
                }
            });
            ui.menu_button("Visualizza", |ui| {
                ui.checkbox(&mut self.show_tree, "Albero della console");
                ui.checkbox(&mut self.show_actions, "Riquadro azioni");
                ui.separator();
                ui.label(RichText::new("Tema").weak());
                for c in [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark] {
                    if ui.radio(self.theme_choice == c, c.label()).clicked() {
                        self.set_theme_choice(&ctx, c);
                        ui.close();
                    }
                }
                ui.separator();
                ui.label(
                    RichText::new("Zoom: Ctrl + / Ctrl − / Ctrl 0")
                        .weak()
                        .small(),
                );
            });
            ui.menu_button("?", |ui| {
                if ui.button("Informazioni su WinPan").clicked() {
                    self.show_about = true;
                    ui.close();
                }
            });
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let tool = |ui: &mut Ui, enabled: bool, glyph: &str, tip: &str| {
                ui.add_enabled(
                    enabled,
                    egui::Button::new(RichText::new(glyph).size(16.0))
                        .frame_when_inactive(false)
                        .min_size(vec2(30.0, 26.0)),
                )
                .on_hover_text(tip)
                .clicked()
            };
            if tool(ui, !self.back.is_empty(), "⬅", "Indietro (Alt+←)") {
                self.go_back();
            }
            if tool(ui, !self.forward.is_empty(), "➡", "Avanti (Alt+→)") {
                self.go_forward();
            }
            if tool(ui, self.node != Node::Root, "⬆", "Livello superiore")
                && let Some(parent) = parent_of(self.node)
            {
                self.navigate(parent);
            }
            ui.separator();
            if tool(ui, true, "⟳", "Aggiorna (F5)") {
                self.refresh(&ctx);
            }
            if tool(ui, true, "🗐", "Mostra/nascondi albero della console") {
                self.show_tree = !self.show_tree;
            }
            if tool(ui, true, "☰", "Mostra/nascondi riquadro Azioni") {
                self.show_actions = !self.show_actions;
            }
            let has_props = match self.node {
                Node::Devices => self.dev_selected.is_some(),
                Node::Services => self.svc_selected.is_some(),
                _ => false,
            };
            if tool(ui, has_props, "📝", "Proprietà") {
                self.open_selected_props(&ctx);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dark = ui.visuals().dark_mode;
                let (glyph, tip) = if dark {
                    ("☀", "Passa al tema chiaro")
                } else {
                    ("🌙", "Passa al tema scuro")
                };
                if tool(ui, true, glyph, tip) {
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
                            egui::Button::new(RichText::new("Automatico").small())
                                .frame_when_inactive(false),
                        )
                        .on_hover_text("Segui di nuovo il tema del sistema")
                        .clicked()
                {
                    self.set_theme_choice(&ctx, ThemeChoice::System);
                }
            });
        });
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
                if let Some(i) = self.dev_selected {
                    self.dev_props = Some((i, 0));
                }
            }
            Node::Services => {
                if let Some(n) = self.svc_selected.clone() {
                    self.open_service_props(ctx, n);
                }
            }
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
        let section = |ui: &mut Ui, title: &str| {
            egui::Frame::new()
                .fill(p.header_band)
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(title).strong());
                });
        };
        let link = |ui: &mut Ui, glyph: &str, color: Color32, text: &str| {
            ui.add(
                egui::Button::new((RichText::new(glyph).color(color), RichText::new(text)))
                    .frame_when_inactive(false)
                    .min_size(vec2(ui.available_width(), 24.0)),
            )
            .clicked()
        };
        ui.add_space(6.0);
        ui.label(RichText::new("Azioni").size(15.0).strong());
        ui.add_space(4.0);
        section(ui, &self.node.label());
        if link(ui, "⟳", IC_GREEN, "Aggiorna") {
            self.refresh(&ctx);
        }
        match self.node {
            Node::Devices => {
                if link(ui, "🔍", IC_BLUE, "Rileva modifiche hardware") {
                    self.refresh(&ctx);
                }
                if let Some(i) = self.dev_selected
                    && let Some(d) = self.devices.get(i)
                {
                    let name = d.name.clone();
                    ui.add_space(6.0);
                    section(ui, &name);
                    if link(ui, "📝", IC_GRAY, "Proprietà") {
                        self.dev_props = Some((i, 0));
                    }
                }
            }
            Node::Services => {
                if let Some(name) = self.svc_selected.clone() {
                    let svc = self.services.iter().find(|s| s.name == name).cloned();
                    ui.add_space(6.0);
                    section(ui, &name);
                    let busy = self.svc_action.busy();
                    let running = svc.as_ref().is_some_and(Service::is_running);
                    let enabled = svc.as_ref().is_some_and(|s| s.file_state == "enabled");
                    ui.add_enabled_ui(!busy, |ui| {
                        if !running && link(ui, "▶", IC_GREEN, "Avvia") {
                            self.service_action(&ctx, Action::Start, name.clone());
                        }
                        if running && link(ui, "⏹", IC_RED, "Arresta") {
                            self.service_action(&ctx, Action::Stop, name.clone());
                        }
                        if running && link(ui, "🔄", IC_BLUE, "Riavvia") {
                            self.service_action(&ctx, Action::Restart, name.clone());
                        }
                        if !enabled && link(ui, "⏩", IC_GREEN, "Avvio automatico") {
                            self.service_action(&ctx, Action::Enable, name.clone());
                        }
                        if enabled && link(ui, "🚫", IC_GRAY, "Disabilita avvio automatico") {
                            self.service_action(&ctx, Action::Disable, name.clone());
                        }
                    });
                    if link(ui, "📝", IC_GRAY, "Proprietà") {
                        self.open_service_props(&ctx, name.clone());
                    }
                    if link(ui, "📋", IC_ORANGE, "Visualizza eventi") {
                        self.show_events_filtered(&ctx, name, false);
                    }
                }
            }
            Node::EventLog(_) => {
                if link(ui, "✖", IC_GRAY, "Cancella filtro") {
                    let log = self.query.log;
                    self.query = Query {
                        log,
                        ..Query::default()
                    };
                    self.ev_search.clear();
                    self.reload_events(&ctx);
                }
                if link(ui, "❌", IC_RED, "Mostra solo errori") {
                    self.query.levels = [true, true, false, false, false];
                    self.reload_events(&ctx);
                }
                if let Some(ev) = self
                    .ev_selected
                    .and_then(|i| self.filtered_events().get(i).copied().cloned())
                {
                    ui.add_space(6.0);
                    section(ui, &format!("Evento {}", ev.time));
                    if link(ui, "📋", IC_GRAY, "Copia dettagli") {
                        let text = ev
                            .fields
                            .iter()
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        ctx.copy_text(text);
                        self.status = "Dettagli evento copiati negli appunti".into();
                    }
                    if !ev.unit.is_empty() && link(ui, "🔎", IC_BLUE, "Solo eventi di questa unità")
                    {
                        self.query.unit = ev.unit.clone();
                        self.reload_events(&ctx);
                    }
                }
            }
            Node::DiskMgmt => {
                ui.add_space(6.0);
                ui.label(RichText::new("🔒 Sola lettura").color(p.accent));
                ui.label(
                    RichText::new(
                        "Formattazione, partizionamento e montaggio non sono disponibili.",
                    )
                    .small()
                    .color(p.text_muted),
                );
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- pages

    fn page_home(&mut self, ui: &mut Ui, node: Node) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        let subtitle = if node == Node::Root {
            let host = self
                .overview
                .get("Nome computer")
                .unwrap_or("questo computer");
            let os = self.overview.get("Sistema operativo").unwrap_or("Linux");
            format!("{host} · {os}")
        } else {
            node.description().to_string()
        };
        let (g, c) = node.icon();
        page_header(ui, g, c, &node.label(), &subtitle);

        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let mut go: Option<Node> = None;
                let mut go_events_errors = false;
                if node == Node::Root {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Stato del sistema").size(15.0).strong());
                    ui.add_space(4.0);
                    let problems = self.device_problems();
                    let failed = self.failed_services().len();
                    let cards = [
                        (
                            Node::Devices,
                            if !self.devices_loaded {
                                ("…", p.text_muted, "Analisi dell'hardware…".to_string())
                            } else if problems == 0 {
                                (
                                    "✔",
                                    p.ok,
                                    format!(
                                        "{} dispositivi, tutti funzionanti",
                                        self.devices.len()
                                    ),
                                )
                            } else {
                                (
                                    "⚠",
                                    p.warn,
                                    plural(
                                        problems,
                                        "dispositivo senza driver",
                                        "dispositivi senza driver",
                                    ),
                                )
                            },
                        ),
                        (
                            Node::Services,
                            if self.services_error.is_some() {
                                ("?", p.text_muted, "Servizi non disponibili".to_string())
                            } else if !self.services_loaded {
                                ("…", p.text_muted, "Lettura servizi…".to_string())
                            } else if failed == 0 {
                                let running =
                                    self.services.iter().filter(|s| s.is_running()).count();
                                (
                                    "✔",
                                    p.ok,
                                    format!("{running} servizi in esecuzione, nessun errore"),
                                )
                            } else {
                                (
                                    "✖",
                                    p.error,
                                    plural(failed, "servizio non riuscito", "servizi non riusciti"),
                                )
                            },
                        ),
                        (
                            Node::EventLog(Log::System),
                            match self.errors_24h {
                                None => ("…", p.text_muted, "Lettura registri…".to_string()),
                                Some(0) => {
                                    ("✔", p.ok, "Nessun errore nelle ultime 24 ore".to_string())
                                }
                                Some(n) if n >= 999 => (
                                    "✖",
                                    p.error,
                                    "Oltre 999 errori nelle ultime 24 ore".to_string(),
                                ),
                                Some(n) => {
                                    ("✖", p.error, format!("{n} errori nelle ultime 24 ore"))
                                }
                            },
                        ),
                    ];
                    let clicked = card_grid(ui, cards.len(), 230.0, |ui, i, w| {
                        let (target, (glyph, color, text)) = &cards[i];
                        let title = match target {
                            Node::EventLog(_) => "Eventi".to_string(),
                            t => t.label(),
                        };
                        status_card(ui, w, glyph, *color, &title, text).clicked()
                    });
                    if let Some(i) = clicked {
                        match cards[i].0 {
                            Node::EventLog(_) => go_events_errors = true,
                            t => go = Some(t),
                        }
                    }
                    ui.add_space(14.0);
                }

                ui.label(RichText::new("Strumenti").size(15.0).strong());
                ui.add_space(4.0);
                let tools: Vec<Node> = if node == Node::Root {
                    vec![
                        Node::Devices,
                        Node::Services,
                        Node::EventLog(Log::System),
                        Node::DiskMgmt,
                    ]
                } else {
                    node.children()
                };
                if let Some(i) = card_grid(ui, tools.len(), 300.0, |ui, i, w| {
                    let t = tools[i];
                    let (g, c) = match t {
                        Node::EventLog(Log::System) => Node::EventViewer.icon(),
                        t => t.icon(),
                    };
                    let title = match t {
                        Node::EventLog(Log::System) => "Visualizzatore eventi".to_string(),
                        t => t.label(),
                    };
                    tile(ui, w, g, c, &title, t.description()).clicked()
                }) {
                    go = Some(tools[i]);
                }

                if node == Node::Root {
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new("Informazioni sul sistema")
                            .size(15.0)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    card_frame(ui).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::Grid::new("overview")
                            .num_columns(2)
                            .spacing([28.0, 7.0])
                            .show(ui, |ui| {
                                for (k, v) in &self.overview.rows {
                                    ui.label(RichText::new(k).color(p.text_muted));
                                    ui.label(v);
                                    ui.end_row();
                                }
                            });
                    });
                }

                if go_events_errors {
                    self.show_events_filtered(&ctx, String::new(), true);
                }
                if let Some(t) = go {
                    for anc in ancestors(t) {
                        self.expanded.insert(anc);
                    }
                    self.navigate(t);
                }
            });
    }

    fn page_devices(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let problems = self.device_problems();
        let sub = if problems > 0 {
            format!(
                "{} dispositivi · {problems} con problemi",
                self.devices.len()
            )
        } else {
            format!("{} dispositivi · tutti funzionanti", self.devices.len())
        };
        page_header(ui, "🖥", IC_TEAL, "Gestione dispositivi", &sub);
        if !self.devices_loaded {
            ui.spinner();
            return;
        }
        let host = self
            .overview
            .get("Nome computer")
            .unwrap_or("Computer")
            .to_string();
        let mut open_props = None;
        content_frame(ui).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    tree_row(ui, 0, Some(true), "💻", IC_BLUE, &host, false, None, None);
                    let mut cats: Vec<Category> = self.devices.iter().map(|d| d.category).collect();
                    cats.dedup();
                    for cat in cats {
                        let open = !self.dev_collapsed.contains(&cat);
                        let count = self.devices.iter().filter(|d| d.category == cat).count();
                        let has_problem = self
                            .devices
                            .iter()
                            .any(|d| d.category == cat && d.problem.is_some());
                        let row = tree_row(
                            ui,
                            1,
                            Some(open),
                            cat.icon(),
                            category_color(cat),
                            cat.label(),
                            false,
                            has_problem.then_some(("⚠", p.warn)),
                            Some(count),
                        );
                        if row.toggle || row.resp.clicked() {
                            if open {
                                self.dev_collapsed.insert(cat);
                            } else {
                                self.dev_collapsed.remove(&cat);
                            }
                        }
                        if !open {
                            continue;
                        }
                        for (i, d) in self
                            .devices
                            .iter()
                            .enumerate()
                            .filter(|(_, d)| d.category == cat)
                        {
                            let row = tree_row(
                                ui,
                                2,
                                None,
                                cat.icon(),
                                category_color(cat),
                                &d.name,
                                self.dev_selected == Some(i),
                                d.problem.is_some().then_some(("⚠", p.warn)),
                                None,
                            );
                            if row.resp.clicked() {
                                self.dev_selected = Some(i);
                            }
                            if row.resp.double_clicked() {
                                open_props = Some(i);
                            }
                            row.resp.context_menu(|ui| {
                                if ui.button("📝  Proprietà").clicked() {
                                    open_props = Some(i);
                                    ui.close();
                                }
                            });
                        }
                    }
                });
        });
        if let Some(i) = open_props {
            self.dev_selected = Some(i);
            self.dev_props = Some((i, 0));
        }
        // Keyboard: Enter opens Properties.
        if self.dev_selected.is_some()
            && no_text_focus(ui)
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
        {
            self.dev_props = self.dev_selected.map(|i| (i, 0));
        }
    }

    fn device_window(&mut self, ctx: &egui::Context) {
        let Some((i, mut tab)) = self.dev_props else {
            return;
        };
        let Some(d) = self.devices.get(i).cloned() else {
            self.dev_props = None;
            return;
        };
        let mut open = true;
        let mut close = false;
        egui::Window::new(format!("Proprietà - {}", d.name))
            .id(egui::Id::unique("dev_props"))
            .default_pos([340.0, 110.0])
            .open(&mut open)
            .default_width(470.0)
            .collapsible(false)
            .show(ctx, |ui| {
                let p = pal(ui);
                tabs(ui, &mut tab, &["Generale", "Driver", "Dettagli"]);
                ui.add_space(6.0);
                match tab {
                    0 => {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(d.category.icon())
                                    .size(30.0)
                                    .color(category_color(d.category)),
                            );
                            ui.label(RichText::new(&d.name).strong().size(15.0));
                        });
                        ui.add_space(8.0);
                        egui::Grid::new("dev_gen")
                            .num_columns(2)
                            .spacing([16.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Tipo dispositivo:").color(p.text_muted));
                                ui.label(d.category.label());
                                ui.end_row();
                                ui.label(RichText::new("Produttore:").color(p.text_muted));
                                ui.label(if d.manufacturer.is_empty() {
                                    "Sconosciuto"
                                } else {
                                    &d.manufacturer
                                });
                                ui.end_row();
                                ui.label(RichText::new("Posizione:").color(p.text_muted));
                                ui.label(if d.location.is_empty() { "—" } else { &d.location });
                                ui.end_row();
                            });
                        ui.add_space(10.0);
                        ui.label("Stato dispositivo");
                        card_frame(ui).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match &d.problem {
                                Some(_) => {
                                    ui.label(RichText::new(format!("⚠  {}", d.status_text())).color(p.warn));
                                }
                                None => {
                                    ui.label(RichText::new(format!("✔  {}", d.status_text())).color(p.ok));
                                }
                            }
                        });
                    }
                    1 => {
                        egui::Grid::new("dev_drv")
                            .num_columns(2)
                            .spacing([16.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Driver (modulo kernel):").color(p.text_muted));
                                ui.label(d.driver.clone().unwrap_or_else(|| "Nessuno".into()));
                                ui.end_row();
                                ui.label(RichText::new("Versione driver:").color(p.text_muted));
                                ui.label(
                                    d.driver_version()
                                        .unwrap_or_else(|| "Incluso nel kernel".into()),
                                );
                                ui.end_row();
                                ui.label(RichText::new("Fornitore driver:").color(p.text_muted));
                                ui.label("Kernel Linux");
                                ui.end_row();
                            });
                        ui.add_space(8.0);
                        info_banner(
                            ui,
                            "ℹ",
                            "Su Linux i driver fanno parte del kernel e si aggiornano insieme al sistema: \
                             di solito non serve installarli a mano come su Windows.",
                        );
                    }
                    _ => {
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            egui::Grid::new("dev_det")
                                .num_columns(2)
                                .striped(true)
                                .spacing([16.0, 5.0])
                                .show(ui, |ui| {
                                    for (k, v) in &d.details {
                                        ui.label(RichText::new(k).color(p.text_muted));
                                        ui.add(egui::Label::new(v).selectable(true));
                                        ui.end_row();
                                    }
                                });
                        });
                    }
                }
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.button("   OK   ").clicked() {
                        close = true;
                    }
                });
            });
        self.dev_props = if open && !close { Some((i, tab)) } else { None };
    }

    fn sorted_services(&self) -> Vec<&Service> {
        let f = self.svc_filter.to_lowercase();
        let mut v: Vec<&Service> = self
            .services
            .iter()
            .filter(|s| {
                f.is_empty()
                    || s.name.to_lowercase().contains(&f)
                    || s.description.to_lowercase().contains(&f)
            })
            .collect();
        let (col, asc) = self.svc_sort;
        v.sort_by(|a, b| {
            let o = match col {
                SvcSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SvcSort::Description => a.description.cmp(&b.description),
                SvcSort::Status => a.status().cmp(b.status()).then(a.name.cmp(&b.name)),
                SvcSort::Startup => a.startup().cmp(b.startup()).then(a.name.cmp(&b.name)),
            };
            if asc { o } else { o.reverse() }
        });
        v
    }

    fn page_services(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        let running = self.services.iter().filter(|s| s.is_running()).count();
        let failed = self.failed_services().len();
        let mut sub = format!("{} servizi · {running} in esecuzione", self.services.len());
        if failed > 0 {
            sub.push_str(&format!(
                " · {}",
                plural(failed, "non riuscito", "non riusciti")
            ));
        }
        page_header(ui, "⚙", IC_GREEN, "Servizi (locali)", &sub);
        if let Some(e) = &self.services_error {
            error_box(ui, "Impossibile leggere l'elenco dei servizi", e);
            return;
        }
        if !self.services_loaded {
            ui.spinner();
            return;
        }
        ui.horizontal(|ui| {
            search_box(ui, &mut self.svc_filter, "Cerca servizio…", 240.0);
            if self.svc_action.busy() {
                ui.spinner();
                ui.label(
                    RichText::new(
                        "Operazione in corso… (potrebbe comparire la richiesta della password)",
                    )
                    .color(p.text_muted),
                );
            }
        });
        ui.add_space(6.0);

        let list = self.sorted_services();
        let mut scroll_local: Option<usize> = None;
        // Keyboard: ↑/↓ move, Enter opens Properties.
        let mut key_sel: Option<String> = None;
        if no_text_focus(ui) && !list.is_empty() {
            let cur = self
                .svc_selected
                .as_ref()
                .and_then(|n| list.iter().position(|s| &s.name == n));
            let (up, down, enter) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::Enter),
                )
            });
            let next = match (cur, up, down) {
                (None, _, true) | (None, true, _) => Some(0),
                (Some(c), true, _) => Some(c.saturating_sub(1)),
                (Some(c), _, true) => Some((c + 1).min(list.len() - 1)),
                _ => None,
            };
            if let Some(n) = next {
                key_sel = Some(list[n].name.clone());
                scroll_local = Some(n);
            }
            if enter && let Some(n) = &self.svc_selected {
                let n = n.clone();
                drop(list);
                self.open_service_props(&ctx, n);
                return;
            }
        }

        // "Estesa" view: description of the selected service on the left, like Windows.
        let selected = self
            .svc_selected
            .as_ref()
            .and_then(|n| self.services.iter().find(|s| &s.name == n))
            .cloned();
        let mut action: Option<(Action, String)> = None;
        let mut props: Option<String> = None;
        let mut events: Option<String> = None;
        if ui.available_width() > 640.0 {
            egui::Panel::left("svc_extended")
                .resizable(false)
                .exact_size(185.0)
                .frame(egui::Frame::new().inner_margin(egui::Margin {
                    left: 0,
                    right: 10,
                    top: 0,
                    bottom: 0,
                }))
                .show(ui, |ui| match &selected {
                    None => {
                        ui.label(
                            RichText::new(
                                "Seleziona un servizio per visualizzarne la descrizione.",
                            )
                            .color(p.text_muted),
                        );
                    }
                    Some(s) => {
                        ui.label(RichText::new(s.display_name()).strong().size(16.0));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            status_dot(ui, s, p);
                            ui.label(s.status());
                        });
                        ui.add_space(6.0);
                        if s.is_running() {
                            if ui.link("Arresta il servizio").clicked() {
                                action = Some((Action::Stop, s.name.clone()));
                            }
                            if ui.link("Riavvia il servizio").clicked() {
                                action = Some((Action::Restart, s.name.clone()));
                            }
                        } else if ui.link("Avvia il servizio").clicked() {
                            action = Some((Action::Start, s.name.clone()));
                        }
                        if s.active_state == "failed"
                            && ui.link("Perché non funziona? (eventi)").clicked()
                        {
                            events = Some(s.name.clone());
                        }
                        ui.add_space(10.0);
                        ui.label(RichText::new("Descrizione:").strong());
                        ui.label(if s.description.is_empty() {
                            "(nessuna descrizione)"
                        } else {
                            &s.description
                        });
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("Unità: {}", s.name)).color(p.text_muted));
                        ui.label(
                            RichText::new(format!("Tipo di avvio: {}", s.startup()))
                                .color(p.text_muted),
                        );
                    }
                });
        }

        let mut clicked: Option<String> = None;
        let mut sort_click: Option<SvcSort> = None;
        let (cur_col, cur_asc) = self.svc_sort;
        let sel = key_sel.clone().or_else(|| self.svc_selected.clone());
        let busy = self.svc_action.busy();
        let scroll_to = scroll_local;
        content_frame(ui).show(ui, |ui| {
            let w = ui.available_width() - 32.0;
            let mut tb = TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w * 0.29).at_least(80.0).clip(true))
                .column(Column::initial(w * 0.31).at_least(80.0).clip(true))
                .column(
                    Column::initial((w * 0.19).max(118.0))
                        .at_least(60.0)
                        .clip(true),
                )
                .column(Column::remainder().at_least(80.0).clip(true));
            if let Some(r) = scroll_to {
                tb = tb.scroll_to_row(r, None);
            }
            tb.header(ROW_H, |mut h| {
                for (col, title) in [
                    (SvcSort::Name, "Nome"),
                    (SvcSort::Description, "Descrizione"),
                    (SvcSort::Status, "Stato"),
                    (SvcSort::Startup, "Tipo di avvio"),
                ] {
                    h.col(|ui| {
                        let arrow = if col == cur_col {
                            if cur_asc { "  ⏶" } else { "  ⏷" }
                        } else {
                            ""
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("{title}{arrow}")).strong(),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Fai clic per ordinare")
                            .clicked()
                        {
                            sort_click = Some(col);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_H, list.len(), |mut row| {
                    let s = list[row.index()];
                    row.set_selected(sel.as_deref() == Some(s.name.as_str()));
                    row.col(|ui| {
                        icon_label(
                            ui,
                            RichText::new("⚙").color(IC_GRAY),
                            RichText::new(&s.name),
                        );
                    });
                    row.col(|ui| {
                        ui.label(&s.description);
                    });
                    row.col(|ui| {
                        status_dot(ui, s, p);
                        let color = match s.active_state.as_str() {
                            "failed" => p.error,
                            _ => ui.visuals().text_color(),
                        };
                        ui.label(RichText::new(s.status()).color(color));
                    });
                    row.col(|ui| {
                        ui.label(
                            RichText::new(s.startup()).color(if s.file_state == "enabled" {
                                ui.visuals().text_color()
                            } else {
                                p.text_muted
                            }),
                        );
                    });
                    let r = row.response();
                    if r.clicked() {
                        clicked = Some(s.name.clone());
                    }
                    if r.double_clicked() {
                        props = Some(s.name.clone());
                    }
                    r.context_menu(|ui| {
                        clicked = Some(s.name.clone());
                        ui.add_enabled_ui(!busy, |ui| {
                            for (a, g) in [
                                (Action::Start, "▶"),
                                (Action::Stop, "⏹"),
                                (Action::Restart, "🔄"),
                            ] {
                                let enabled = (a == Action::Start) != s.is_running();
                                if ui
                                    .add_enabled(
                                        enabled,
                                        egui::Button::new(format!("{g}  {}", a.label())),
                                    )
                                    .clicked()
                                {
                                    action = Some((a, s.name.clone()));
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui
                                .button(format!("⏩  {}", Action::Enable.label()))
                                .clicked()
                            {
                                action = Some((Action::Enable, s.name.clone()));
                                ui.close();
                            }
                            if ui
                                .button(format!("🚫  {}", Action::Disable.label()))
                                .clicked()
                            {
                                action = Some((Action::Disable, s.name.clone()));
                                ui.close();
                            }
                        });
                        ui.separator();
                        if ui.button("📋  Visualizza eventi").clicked() {
                            events = Some(s.name.clone());
                            ui.close();
                        }
                        if ui.button("📝  Proprietà").clicked() {
                            props = Some(s.name.clone());
                            ui.close();
                        }
                    });
                });
            });
        });

        if let Some(c) = clicked.or(key_sel) {
            self.svc_selected = Some(c);
        }
        if let Some(col) = sort_click {
            self.svc_sort = if col == cur_col {
                (col, !cur_asc)
            } else {
                (col, true)
            };
        }
        if let Some((a, n)) = action {
            self.service_action(&ctx, a, n);
        }
        if let Some(n) = props {
            self.open_service_props(&ctx, n);
        }
        if let Some(n) = events {
            self.show_events_filtered(&ctx, n, false);
        }
    }

    fn service_window(&mut self, ctx: &egui::Context) {
        let Some(p) = &mut self.svc_props else { return };
        let mut open = true;
        let mut close = false;
        let mut action: Option<Action> = None;
        let name = p.name.clone();
        let svc = self
            .services
            .iter()
            .find(|s| s.name == name)
            .cloned()
            .unwrap_or_default();
        let busy = self.svc_action.busy();
        egui::Window::new(format!("Proprietà - {name}"))
            .id(egui::Id::unique("svc_props"))
            .default_pos([340.0, 90.0])
            .open(&mut open)
            .default_width(500.0)
            .collapsible(false)
            .show(ctx, |ui| {
                let pl = pal(ui);
                tabs(ui, &mut p.tab, &["Generale", "Dipendenze"]);
                ui.add_space(6.0);
                if let Some(e) = &p.error {
                    error_box(ui, "Impossibile leggere le proprietà", e);
                    return;
                }
                let Some(d) = &p.details else {
                    ui.spinner();
                    return;
                };
                let k = |t: &str| RichText::new(t).color(pl.text_muted);
                if p.tab == 0 {
                    let exec = d
                        .get("ExecStart")
                        .split("argv[]=")
                        .nth(1)
                        .and_then(|s| s.split(" ;").next())
                        .unwrap_or("")
                        .to_string();
                    egui::Grid::new("svc_gen")
                        .num_columns(2)
                        .spacing([16.0, 7.0])
                        .show(ui, |ui| {
                            ui.label(k("Nome servizio:"));
                            ui.add(egui::Label::new(d.get("Id")).selectable(true));
                            ui.end_row();
                            ui.label(k("Nome visualizzato:"));
                            ui.label(d.get("Description"));
                            ui.end_row();
                            ui.label(k("Percorso eseguibile:"));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(if exec.is_empty() { "—" } else { &exec })
                                        .monospace(),
                                )
                                .selectable(true)
                                .wrap(),
                            );
                            ui.end_row();
                            ui.label(k("File di configurazione:"));
                            ui.add(
                                egui::Label::new(RichText::new(d.get("FragmentPath")).monospace())
                                    .selectable(true),
                            );
                            ui.end_row();
                            ui.label(k("Tipo di avvio:"));
                            ui.add_enabled_ui(!busy, |ui| {
                                let enabled = d.get("UnitFileState") == "enabled";
                                let mut choice = enabled;
                                egui::ComboBox::from_id_salt("startup")
                                    .selected_text(services::startup_label(d.get("UnitFileState")))
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut choice, true, "Automatico");
                                        ui.selectable_value(&mut choice, false, "Disabilitato");
                                    });
                                if choice != enabled {
                                    action = Some(if choice {
                                        Action::Enable
                                    } else {
                                        Action::Disable
                                    });
                                }
                            });
                            ui.end_row();
                        });
                    ui.add_space(4.0);
                    ui.separator();
                    egui::Grid::new("svc_state")
                        .num_columns(2)
                        .spacing([16.0, 7.0])
                        .show(ui, |ui| {
                            ui.label(k("Stato servizio:"));
                            ui.horizontal(|ui| {
                                status_dot(ui, &svc, pl);
                                ui.strong(svc.status());
                            });
                            ui.end_row();
                            let pid = d.get("MainPID");
                            if !pid.is_empty() && pid != "0" {
                                ui.label(k("PID:"));
                                ui.label(pid);
                                ui.end_row();
                            }
                            let since = d.get("ActiveEnterTimestamp");
                            if !since.is_empty() {
                                ui.label(k("Attivo dal:"));
                                ui.label(since);
                                ui.end_row();
                            }
                            if let Ok(mem) = d.get("MemoryCurrent").parse::<u64>()
                                && mem < u64::MAX / 2
                            {
                                ui.label(k("Memoria:"));
                                ui.label(human_size(mem));
                                ui.end_row();
                            }
                            let user = d.get("User");
                            ui.label(k("Account:"));
                            ui.label(if user.is_empty() {
                                "root (Sistema locale)"
                            } else {
                                user
                            });
                            ui.end_row();
                        });
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!busy, |ui| {
                        ui.horizontal(|ui| {
                            let running = svc.is_running();
                            if ui
                                .add_enabled(!running, egui::Button::new("▶  Avvia"))
                                .clicked()
                            {
                                action = Some(Action::Start);
                            }
                            if ui
                                .add_enabled(running, egui::Button::new("⏹  Arresta"))
                                .clicked()
                            {
                                action = Some(Action::Stop);
                            }
                            if ui
                                .add_enabled(running, egui::Button::new("🔄  Riavvia"))
                                .clicked()
                            {
                                action = Some(Action::Restart);
                            }
                            if busy {
                                ui.spinner();
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "🔒 Le modifiche possono richiedere la password di amministratore.",
                        )
                        .small()
                        .color(pl.text_muted),
                    );
                } else {
                    let mut deps = d.list("Requires");
                    deps.extend(d.list("Wants"));
                    let mut rdeps = d.list("WantedBy");
                    rdeps.extend(d.list("RequiredBy"));
                    ui.label("Questo servizio dipende dai seguenti componenti di sistema:");
                    list_box(ui, "deps", &deps);
                    ui.add_space(8.0);
                    ui.label("I seguenti componenti di sistema dipendono da questo servizio:");
                    list_box(ui, "rdeps", &rdeps);
                }
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.button("   OK   ").clicked() {
                        close = true;
                    }
                });
            });
        if let Some(a) = action {
            self.service_action(ctx, a, name);
        }
        if !open || close {
            self.svc_props = None;
        }
    }

    fn filtered_events(&self) -> Vec<&Event> {
        let q = self.ev_search.to_lowercase();
        self.events
            .iter()
            .filter(|e| {
                q.is_empty()
                    || e.message.to_lowercase().contains(&q)
                    || e.source.to_lowercase().contains(&q)
                    || e.unit.to_lowercase().contains(&q)
            })
            .collect()
    }

    fn page_events(&mut self, ui: &mut Ui, log: Log) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        let list_len = self.filtered_events().len();
        let mut sub = format!("Numero di eventi: {list_len}");
        if self.events.len() >= self.query.limit {
            sub.push_str(&format!(" (ultimi {})", self.query.limit));
        }
        let (g, c) = Node::EventLog(log).icon();
        page_header(ui, g, c, log.label(), &sub);

        if !self.journal_full_access && log != Log::User {
            info_banner(
                ui,
                "ℹ",
                "Stai vedendo solo una parte degli eventi. Per vederli tutti aggiungi il tuo utente al gruppo \
                 \"systemd-journal\" con il comando qui sotto, poi esci e rientra nella sessione.",
            );
            ui.horizontal(|ui| {
                let cmd = "sudo usermod -aG systemd-journal $USER";
                ui.label(RichText::new(cmd).monospace());
                if ui.small_button("📋 Copia comando").clicked() {
                    ctx.copy_text(cmd.into());
                    self.status = "Comando copiato negli appunti".into();
                }
            });
            ui.add_space(4.0);
        }

        let mut apply = false;
        card_frame(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Registrato:").color(p.text_muted));
                egui::ComboBox::from_id_salt("since")
                    .selected_text(self.query.since.label())
                    .show_ui(ui, |ui| {
                        for s in Since::ALL {
                            apply |= ui
                                .selectable_value(&mut self.query.since, s, s.label())
                                .changed();
                        }
                    });
                ui.add_space(8.0);
                ui.label(RichText::new("Livello:").color(p.text_muted));
                for l in Level::ALL {
                    let r = ui.checkbox(
                        &mut self.query.levels[l.index()],
                        (
                            RichText::new(l.icon()).color(level_color(l, p)),
                            RichText::new(l.label()),
                        ),
                    );
                    apply |= r.changed();
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Servizio/unità:").color(p.text_muted));
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.query.unit)
                        .hint_text("es. NetworkManager.service")
                        .desired_width(210.0),
                );
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    apply = true;
                }
                search_box(ui, &mut self.ev_search, "Cerca nel testo…", 200.0);
                if ui.button("Applica filtro").clicked() {
                    apply = true;
                }
                if self.events_task.busy() {
                    ui.spinner();
                }
            });
        });
        if apply {
            self.query.log = log;
            self.reload_events(&ctx);
        }
        ui.add_space(6.0);

        if let Some(e) = &self.events_error {
            error_box(ui, "Impossibile leggere il registro", e);
            return;
        }

        let list = self.filtered_events();
        let mut scroll_local: Option<usize> = None;

        // Level summary chips, like the Event Viewer overview.
        ui.horizontal(|ui| {
            for l in [
                Level::Critical,
                Level::Error,
                Level::Warning,
                Level::Information,
            ] {
                let n = list.iter().filter(|e| e.level == l).count();
                if n > 0 {
                    chip(
                        ui,
                        l.icon(),
                        level_color(l, p),
                        &format!("{n} {}", l.label()),
                    );
                }
            }
            if list.is_empty() && !self.events_task.busy() {
                ui.label(RichText::new("Nessun evento con questi filtri.").color(p.text_muted));
            }
        });
        ui.add_space(4.0);

        // Keyboard navigation.
        let mut key_sel = None;
        if no_text_focus(ui) && !list.is_empty() {
            let (up, down) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                )
            });
            key_sel = match (self.ev_selected, up, down) {
                (None, _, true) | (None, true, _) => Some(0),
                (Some(c), true, _) => Some(c.saturating_sub(1)),
                (Some(c), _, true) => Some((c + 1).min(list.len() - 1)),
                _ => None,
            };
            scroll_local = key_sel;
        }
        let sel = key_sel.or(self.ev_selected);
        let selected = sel.and_then(|i| list.get(i).copied()).cloned();
        egui::Panel::bottom("ev_detail")
            .resizable(true)
            .default_size(250.0)
            .min_size(90.0)
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 0,
                right: 0,
                top: 8,
                bottom: 0,
            }))
            .show(ui, |ui| match &selected {
                None => {
                    card_frame(ui).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Seleziona un evento per vederne i dettagli.")
                                .color(p.text_muted),
                        );
                    });
                }
                Some(ev) => event_details(ui, ev),
            });

        let mut clicked = None;
        let scroll_to = scroll_local;
        content_frame(ui).show(ui, |ui| {
            let w = ui.available_width() - 40.0;
            let mut tb = TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w * 0.14).at_least(60.0).clip(true))
                .column(
                    Column::initial((w * 0.17).max(150.0))
                        .at_least(80.0)
                        .clip(true),
                )
                .column(Column::initial(w * 0.13).at_least(60.0).clip(true))
                .column(Column::initial(w * 0.16).at_least(60.0).clip(true))
                .column(Column::remainder().at_least(100.0).clip(true));
            if let Some(r) = scroll_to {
                tb = tb.scroll_to_row(r, None);
            }
            tb.header(ROW_H, |mut h| {
                for t in ["Livello", "Data e ora", "Origine", "Unità", "Messaggio"] {
                    h.col(|ui| {
                        ui.strong(t);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_H, list.len(), |mut row| {
                    let i = row.index();
                    let ev = list[i];
                    row.set_selected(sel == Some(i));
                    row.col(|ui| {
                        icon_label(
                            ui,
                            RichText::new(ev.level.icon()).color(level_color(ev.level, p)),
                            RichText::new(ev.level.label()),
                        );
                    });
                    row.col(|ui| {
                        ui.label(&ev.time);
                    });
                    row.col(|ui| {
                        ui.label(&ev.source);
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&ev.unit).color(p.text_muted));
                    });
                    row.col(|ui| {
                        ui.label(ev.message.lines().next().unwrap_or(""));
                    });
                    if row.response().clicked() {
                        clicked = Some(i);
                    }
                });
            });
        });
        if let Some(i) = clicked.or(key_sel) {
            self.ev_selected = Some(i);
        }
    }

    fn page_disks(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let total: u64 = self.disks.iter().map(|d| d.volume.size).sum();
        let sub = format!(
            "{} dischi · {} in totale · sola lettura",
            self.disks.len(),
            human_size(total)
        );
        page_header(ui, "🖴", IC_PURPLE, "Gestione disco", &sub);
        info_banner(
            ui,
            "🔒",
            "Modalità sola lettura: WinPan mostra dischi e partizioni ma non formatta, partiziona né monta nulla.",
        );
        ui.add_space(6.0);
        if let Some(e) = &self.disks_error {
            error_box(ui, "Impossibile leggere i dischi", e);
            return;
        }
        if !self.disks_loaded {
            ui.spinner();
            return;
        }
        let disks = std::mem::take(&mut self.disks);
        let mut clicked: Option<String> = None;

        egui::Panel::bottom("disk_map")
            .resizable(true)
            .default_size(ui.available_height() * 0.55)
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 0,
                right: 0,
                top: 8,
                bottom: 0,
            }))
            .show(ui, |ui| {
                content_frame(ui).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            for d in &disks {
                                if let Some(c) = disk_row(ui, d, self.disk_selected.as_deref()) {
                                    clicked = Some(c);
                                }
                                ui.add_space(8.0);
                            }
                            ui.horizontal(|ui| {
                                legend(ui, p.unallocated, "Non allocato");
                                legend(ui, p.part_primary, "Partizione primaria");
                                legend(ui, p.part_special, "Crittografata / LVM");
                            });
                        });
                });
            });

        let vols = disks::flat_volumes(&disks);
        let sel = self.disk_selected.clone();
        content_frame(ui).show(ui, |ui| {
            let w = ui.available_width() - 64.0;
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w * 0.2).at_least(80.0).clip(true))
                .column(Column::initial(w * 0.08).clip(true))
                .column(Column::initial(w * 0.06).clip(true))
                .column(Column::initial(w * 0.08).clip(true))
                .column(Column::initial(w * 0.21).clip(true))
                .column(Column::initial(w * 0.1).clip(true))
                .column(Column::initial(w * 0.11).clip(true))
                .column(Column::remainder().at_least(70.0).clip(true))
                .header(ROW_H, |mut h| {
                    for t in [
                        "Volume",
                        "Layout",
                        "Tipo",
                        "File system",
                        "Stato",
                        "Capacità",
                        "Disponibile",
                        "% libero",
                    ] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_H, vols.len(), |mut row| {
                        let v = vols[row.index()];
                        row.set_selected(sel.as_deref() == Some(v.path.as_str()));
                        row.col(|ui| {
                            icon_label(
                                ui,
                                RichText::new("▰").color(segment_color(v, p)),
                                RichText::new(v.title()),
                            )
                            .on_hover_text(format!("{}\nUUID: {}", v.path, v.uuid));
                        });
                        row.col(|ui| {
                            ui.label(match v.kind.as_str() {
                                "lvm" => "LVM",
                                "crypt" => "Crittografato",
                                _ => "Semplice",
                            });
                        });
                        row.col(|ui| {
                            ui.label("Base");
                        });
                        row.col(|ui| {
                            ui.label(v.fs_display());
                        });
                        row.col(|ui| {
                            ui.label(v.status());
                        });
                        row.col(|ui| {
                            ui.label(human_size(v.size));
                        });
                        row.col(|ui| {
                            ui.label(v.fsavail.map(human_size).unwrap_or_default());
                        });
                        row.col(|ui| {
                            if let Some(free) = free_fraction(v) {
                                usage_bar(ui, 1.0 - free, 46.0, p);
                                ui.label(format!("{:.0} %", free * 100.0));
                            }
                        });
                        if row.response().clicked() {
                            clicked = Some(v.path.clone());
                        }
                    });
                });
        });
        self.disks = disks;
        if let Some(c) = clicked {
            self.disk_selected = Some(c);
        }
    }
}

// ---------------------------------------------------------------- widgets

fn parent_of(n: Node) -> Option<Node> {
    match n {
        Node::Root => None,
        Node::SystemTools | Node::Storage | Node::ServicesApps => Some(Node::Root),
        Node::EventViewer | Node::Devices => Some(Node::SystemTools),
        Node::EventLog(_) => Some(Node::EventViewer),
        Node::DiskMgmt => Some(Node::Storage),
        Node::Services => Some(Node::ServicesApps),
    }
}

fn ancestors(n: Node) -> Vec<Node> {
    let mut v = vec![];
    let mut cur = parent_of(n);
    while let Some(p) = cur {
        v.push(p);
        cur = parent_of(p);
    }
    v
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn icon_label(ui: &mut Ui, icon: RichText, text: RichText) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(icon);
        ui.label(text)
    })
    .inner
}

fn no_text_focus(ui: &Ui) -> bool {
    ui.ctx().memory(|m| m.focused().is_none())
}

struct TreeRow {
    resp: egui::Response,
    toggle: bool,
}

/// A full-width tree row with expander arrow, colored icon, label and optional badge/count,
/// highlighted on hover and selection like the Windows tree view.
#[allow(clippy::too_many_arguments)]
fn tree_row(
    ui: &mut Ui,
    depth: usize,
    expander: Option<bool>,
    glyph: &str,
    color: Color32,
    label: &str,
    selected: bool,
    badge: Option<(&str, Color32)>,
    count: Option<usize>,
) -> TreeRow {
    let p = pal(ui);
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW_H), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(4), p.sel_bg);
        painter.rect_filled(
            Rect::from_min_size(rect.min + vec2(0.0, 5.0), vec2(3.0, ROW_H - 10.0)),
            CornerRadius::same(2),
            p.accent,
        );
    } else if resp.hovered() {
        painter.rect_filled(
            rect,
            CornerRadius::same(4),
            ui.visuals().widgets.hovered.weak_bg_fill,
        );
    }
    let text_color = ui.visuals().text_color();
    let mut x = rect.min.x + 6.0 + depth as f32 * 16.0;
    let cy = rect.center().y;
    let mut toggle = false;
    if let Some(open) = expander {
        let arrow_rect = Rect::from_center_size(egui::pos2(x + 6.0, cy), vec2(16.0, ROW_H));
        let ar = ui.interact(arrow_rect, resp.id.with("arrow"), Sense::click());
        toggle = ar.clicked();
        let arrow_color = if ar.hovered() {
            text_color
        } else {
            p.text_muted
        };
        ui.painter().text(
            egui::pos2(x + 6.0, cy),
            Align2::CENTER_CENTER,
            if open { "⏷" } else { "⏵" },
            FontId::proportional(11.0),
            arrow_color,
        );
    }
    x += 16.0;
    let painter = ui.painter();
    painter.text(
        egui::pos2(x + 8.0, cy),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(14.0),
        color,
    );
    x += 22.0;
    let galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(13.5), text_color);
    let text_w = galley.size().x;
    let clip = painter.with_clip_rect(rect.intersect(ui.clip_rect()));
    clip.galley(
        egui::pos2(x, cy - galley.size().y / 2.0),
        galley,
        text_color,
    );
    x += text_w + 6.0;
    if let Some(n) = count {
        clip.text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            format!("({n})"),
            FontId::proportional(12.0),
            p.text_muted,
        );
        x += 30.0;
    }
    if let Some((g, c)) = badge {
        clip.text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            g,
            FontId::proportional(13.0),
            c,
        );
    }
    TreeRow { resp, toggle }
}

fn page_header(ui: &mut Ui, glyph: &str, color: Color32, title: &str, subtitle: &str) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        ui.label(RichText::new(glyph).size(30.0).color(color));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(title).size(20.0).strong());
            ui.label(RichText::new(subtitle).color(p.text_muted));
        });
    });
    ui.add_space(8.0);
}

fn card_frame(ui: &Ui) -> egui::Frame {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(10))
}

/// White (or dark) area holding tables and trees, like the content pane of an MMC snap-in.
fn content_frame(ui: &Ui) -> egui::Frame {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.content)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(4))
}

fn clickable_card(
    ui: &mut Ui,
    width: f32,
    height: f32,
    add: impl FnOnce(&mut Ui),
) -> egui::Response {
    let p = pal(ui);
    let resp = card_frame(ui)
        .show(ui, |ui| {
            ui.set_width(width - 22.0);
            ui.set_min_height(height);
            add(ui);
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::same(6),
            Stroke::new(1.5, p.accent),
            egui::StrokeKind::Inside,
        );
    }
    resp
}

/// Lays out `count` cards in as many columns as fit (each at least `min_w` wide).
/// Returns the index of the clicked card.
fn card_grid(
    ui: &mut Ui,
    count: usize,
    min_w: f32,
    mut card: impl FnMut(&mut Ui, usize, f32) -> bool,
) -> Option<usize> {
    let gap = 12.0;
    let avail = ui.available_width();
    let cols = (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, count.max(1));
    let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let mut clicked = None;
    for start in (0..count).step_by(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in start..(start + cols).min(count) {
                if card(ui, i, w) {
                    clicked = Some(i);
                }
            }
        });
        ui.add_space(gap - 4.0);
    }
    clicked
}

fn status_card(
    ui: &mut Ui,
    width: f32,
    glyph: &str,
    color: Color32,
    title: &str,
    text: &str,
) -> egui::Response {
    clickable_card(ui, width, 52.0, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(glyph).size(26.0).color(color));
            ui.vertical(|ui| {
                ui.label(RichText::new(title).strong());
                ui.label(text);
            });
        });
    })
}

fn tile(
    ui: &mut Ui,
    width: f32,
    glyph: &str,
    color: Color32,
    title: &str,
    desc: &str,
) -> egui::Response {
    let muted = pal(ui).text_muted;
    clickable_card(ui, width, 44.0, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(glyph).size(28.0).color(color));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).strong().size(14.5));
                ui.label(RichText::new(desc).color(muted));
            });
        });
    })
}

fn tabs(ui: &mut Ui, current: &mut usize, names: &[&str]) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        for (i, n) in names.iter().enumerate() {
            let sel = *current == i;
            let r = ui.add(
                egui::Button::new(if sel {
                    RichText::new(*n).strong()
                } else {
                    RichText::new(*n)
                })
                .frame_when_inactive(false)
                .min_size(vec2(70.0, 26.0)),
            );
            if sel {
                let y = r.rect.bottom() + 1.0;
                ui.painter().line_segment(
                    [
                        egui::pos2(r.rect.left() + 8.0, y),
                        egui::pos2(r.rect.right() - 8.0, y),
                    ],
                    Stroke::new(2.5, p.accent),
                );
            }
            if r.clicked() {
                *current = i;
            }
        }
    });
    ui.separator();
}

fn search_box(ui: &mut Ui, text: &mut String, hint: &str, width: f32) {
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(format!("🔍  {hint}"))
            .desired_width(width),
    );
    if !text.is_empty() && ui.small_button("✖").on_hover_text("Cancella").clicked() {
        text.clear();
    }
}

fn chip(ui: &mut Ui, glyph: &str, color: Color32, text: &str) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            icon_label(ui, RichText::new(glyph).color(color), RichText::new(text));
        });
}

fn status_dot(ui: &mut Ui, s: &Service, p: &Palette) {
    let color = match s.active_state.as_str() {
        "failed" => p.error,
        "activating" | "deactivating" | "reloading" => p.warn,
        _ if s.sub_state == "exited" => p.info,
        "active" => p.ok,
        _ => p.text_muted.gamma_multiply(0.6),
    };
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
}

fn usage_bar(ui: &mut Ui, used: f32, width: f32, p: &Palette) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
    ui.painter()
        .rect_filled(r, CornerRadius::same(3), p.usage_bg);
    let color = if used > 0.9 {
        p.error
    } else if used > 0.75 {
        p.warn
    } else {
        p.part_primary
    };
    let fill = Rect::from_min_size(r.min, vec2(r.width() * used.clamp(0.0, 1.0), r.height()));
    ui.painter().rect_filled(fill, CornerRadius::same(3), color);
}

fn free_fraction(v: &Volume) -> Option<f32> {
    let avail = v.fsavail?;
    let total = v.fsused.map(|u| u + avail).unwrap_or(v.size).max(1);
    Some(avail as f32 / total as f32)
}

fn legend(ui: &mut Ui, color: Color32, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(2), color);
    ui.label(text);
    ui.add_space(10.0);
}

fn segment_color(v: &Volume, p: &Palette) -> Color32 {
    if v.fstype == "crypto_LUKS" || v.fstype == "LVM2_member" || !v.children.is_empty() {
        p.part_special
    } else {
        p.part_primary
    }
}

/// One row of the graphical disk map: info box on the left, partitions on the right.
fn disk_row(ui: &mut Ui, d: &Disk, selected: Option<&str>) -> Option<String> {
    let p = pal(ui);
    let height = 82.0;
    let width = ui.available_width().max(400.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let text_color = ui.visuals().text_color();
    let font = FontId::proportional(12.0);
    let bold = FontId::proportional(13.5);
    let radius = CornerRadius::same(4);

    // Left info box.
    let info = Rect::from_min_size(rect.min, vec2(160.0, height));
    painter.rect_filled(info, radius, p.header_band);
    painter.rect_stroke(
        info,
        radius,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let (glyph, label) = if d.volume.name.starts_with("sr") {
        ("💿", format!("CD-ROM {}", d.index))
    } else if d.removable {
        ("🔌", format!("Disco {}", d.index))
    } else {
        ("🖴", format!("Disco {}", d.index))
    };
    painter.text(
        info.min + vec2(8.0, 8.0),
        Align2::LEFT_TOP,
        glyph,
        FontId::proportional(15.0),
        IC_PURPLE,
    );
    painter.text(
        info.min + vec2(30.0, 8.0),
        Align2::LEFT_TOP,
        label,
        bold.clone(),
        text_color,
    );
    let lines = [
        d.kind_label().to_string(),
        human_size(d.volume.size),
        if d.model.is_empty() {
            "Online".to_string()
        } else {
            d.model.clone()
        },
    ];
    let info_clip = painter.with_clip_rect(info.shrink(2.0));
    for (i, t) in lines.into_iter().enumerate() {
        info_clip.text(
            info.min + vec2(8.0, 28.0 + i as f32 * 16.0),
            Align2::LEFT_TOP,
            t,
            font.clone(),
            if i == 2 { p.text_muted } else { text_color },
        );
    }
    let resp = ui.interact(info, ui.scope_id().with(("disk", d.index)), Sense::hover());
    resp.on_hover_text(format!(
        "{}\nModello: {}\nSeriale: {}\nConnessione: {}\nTabella partizioni: {}\nProtetto da scrittura: {}",
        d.volume.path,
        d.model,
        d.serial,
        d.transport,
        d.table,
        if d.readonly { "Sì" } else { "No" }
    ));

    // Partitions.
    let segs = d.segments();
    let area = Rect::from_min_max(egui::pos2(info.max.x + 4.0, rect.min.y), rect.max);
    let total: u64 = segs
        .iter()
        .map(|s| match s {
            Segment::Part(v) => v.size,
            Segment::Free(n) => *n,
        })
        .sum::<u64>()
        .max(1);
    let min_w = 96.0_f32.min(area.width() / segs.len().max(1) as f32);
    let flexible = area.width() - min_w * segs.len() as f32;
    let mut x = area.min.x;
    let mut clicked = None;
    for (i, s) in segs.iter().enumerate() {
        let size = match s {
            Segment::Part(v) => v.size,
            Segment::Free(n) => *n,
        };
        let w = min_w + flexible.max(0.0) * size as f32 / total as f32;
        let r = Rect::from_min_size(egui::pos2(x, area.min.y), vec2(w - 4.0, height));
        x += w;
        let (stripe, title, l2, l3, path, free) = match s {
            Segment::Part(v) => (
                segment_color(v, p),
                v.title(),
                format!("{} {}", human_size(v.size), v.fs_display()),
                v.status(),
                Some(v.path.clone()),
                free_fraction(v),
            ),
            Segment::Free(n) => (
                p.unallocated,
                "Non allocato".to_string(),
                human_size(*n),
                String::new(),
                None,
                None,
            ),
        };
        let seg_resp = path
            .as_ref()
            .map(|_| ui.interact(r, ui.scope_id().with(("seg", d.index, i)), Sense::click()));
        let hovered = seg_resp.as_ref().is_some_and(|r| r.hovered());
        let is_sel = path.is_some() && path.as_deref() == selected;
        let bg = if is_sel {
            p.sel_bg
        } else if hovered {
            ui.visuals().widgets.hovered.weak_bg_fill
        } else {
            p.content
        };
        let painter = ui.painter_at(rect);
        painter.rect_filled(r, radius, bg);
        painter.rect_stroke(
            r,
            radius,
            Stroke::new(
                if is_sel { 1.5 } else { 1.0 },
                if is_sel { p.accent } else { p.border },
            ),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(
            Rect::from_min_size(r.min, vec2(r.width(), 7.0)),
            CornerRadius {
                nw: 4,
                ne: 4,
                sw: 0,
                se: 0,
            },
            stripe,
        );
        let clip = painter.with_clip_rect(r.shrink(3.0));
        clip.text(
            r.min + vec2(8.0, 14.0),
            Align2::LEFT_TOP,
            title,
            bold.clone(),
            text_color,
        );
        clip.text(
            r.min + vec2(8.0, 33.0),
            Align2::LEFT_TOP,
            l2,
            font.clone(),
            text_color,
        );
        clip.text(
            r.min + vec2(8.0, 49.0),
            Align2::LEFT_TOP,
            l3,
            font.clone(),
            p.text_muted,
        );
        if let Some(free) = free {
            let bar = Rect::from_min_size(
                r.min + vec2(8.0, 68.0),
                vec2((r.width() - 16.0).max(0.0), 5.0),
            );
            clip.rect_filled(bar, CornerRadius::same(2), p.usage_bg);
            let used = Rect::from_min_size(bar.min, vec2(bar.width() * (1.0 - free), bar.height()));
            clip.rect_filled(used, CornerRadius::same(2), stripe);
        }
        if let Some(resp) = seg_resp {
            let resp = resp.on_hover_text("Fai clic per selezionare");
            if resp.clicked() {
                clicked = path;
            }
        }
    }
    clicked
}

fn event_details(ui: &mut Ui, ev: &Event) {
    let p = pal(ui);
    card_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(ui.available_height());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(ev.level.icon())
                    .size(18.0)
                    .color(level_color(ev.level, p)),
            );
            ui.label(
                RichText::new(format!("Evento — {}", ev.source))
                    .strong()
                    .size(14.5),
            );
        });
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(p.content)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(&ev.message).selectable(true).wrap());
                    });
                ui.add_space(8.0);
                let k = |t: &str| RichText::new(t).color(p.text_muted);
                egui::Grid::new("ev_grid")
                    .num_columns(4)
                    .spacing([16.0, 5.0])
                    .show(ui, |ui| {
                        ui.label(k("Registro:"));
                        ui.label("journald");
                        ui.label(k("Origine:"));
                        ui.label(&ev.source);
                        ui.end_row();
                        ui.label(k("Data e ora:"));
                        ui.label(&ev.time);
                        ui.label(k("Unità:"));
                        ui.label(&ev.unit);
                        ui.end_row();
                        ui.label(k("Livello:"));
                        ui.label(RichText::new(ev.level.label()).color(level_color(ev.level, p)));
                        ui.label(k("PID:"));
                        ui.label(&ev.pid);
                        ui.end_row();
                        ui.label(k("Computer:"));
                        ui.label(&ev.host);
                        ui.end_row();
                    });
                ui.add_space(4.0);
                egui::CollapsingHeader::new("Tutti i campi (dettagli tecnici)").show(ui, |ui| {
                    egui::Grid::new("ev_fields")
                        .num_columns(2)
                        .striped(true)
                        .show(ui, |ui| {
                            for (k, v) in &ev.fields {
                                ui.label(RichText::new(k).monospace().color(p.text_muted));
                                ui.add(egui::Label::new(v).selectable(true).wrap());
                                ui.end_row();
                            }
                        });
                });
            });
    });
}

fn list_box(ui: &mut Ui, id: &str, items: &[String]) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.content)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(6.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt(id)
                .max_height(140.0)
                .show(ui, |ui| {
                    if items.is_empty() {
                        ui.label(RichText::new("(nessuno)").color(p.text_muted));
                    }
                    for i in items {
                        icon_label(ui, RichText::new("⚙").color(IC_GRAY), RichText::new(i));
                    }
                });
        });
}

fn info_banner(ui: &mut Ui, glyph: &str, text: &str) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.banner_bg)
        .stroke(Stroke::new(1.0, p.banner_border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(glyph).size(15.0));
                ui.add(egui::Label::new(text).wrap());
            });
        });
}

fn error_box(ui: &mut Ui, title: &str, msg: &str) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.error_bg)
        .stroke(Stroke::new(1.0, p.error_border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("✖  {title}")).strong().color(p.error));
            ui.add_space(4.0);
            ui.add(egui::Label::new(msg).wrap());
        });
}

impl eframe::App for WinPanApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("theme", self.theme_choice.key().into());
        storage.set_string("show_tree", if self.show_tree { "1" } else { "0" }.into());
        storage.set_string(
            "show_actions",
            if self.show_actions { "1" } else { "0" }.into(),
        );
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.follow_system_theme(&ctx);
        self.poll_tasks(&ctx);
        self.ensure_loaded(&ctx);

        let (f5, back, fwd) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::F5),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight),
            )
        });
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
                            ThemeChoice::System => "Tema: automatico",
                            ThemeChoice::Light => "Tema: chiaro",
                            ThemeChoice::Dark => "Tema: scuro",
                        };
                        ui.label(RichText::new(theme).small().color(p.text_muted));
                        if crate::demo::enabled() {
                            ui.separator();
                            ui.label(
                                RichText::new("MODALITÀ DIMOSTRATIVA: dati di esempio")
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
                n => self.page_home(ui, n),
            });

        self.device_window(&ctx);
        self.service_window(&ctx);

        if self.show_about {
            egui::Window::new("Informazioni su WinPan")
                .open(&mut self.show_about)
                .collapsible(false)
                .resizable(false)
                .show(&ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("💻").size(34.0).color(IC_BLUE));
                        ui.vertical(|ui| {
                            ui.label(RichText::new("WinPan").size(20.0).strong());
                            ui.label(format!("Versione {}", env!("CARGO_PKG_VERSION")));
                        });
                    });
                    ui.add_space(6.0);
                    ui.label("Gestione computer in stile Windows per Linux.");
                    ui.label(
                        RichText::new(
                            "Dispositivi: sysfs · Servizi: systemd (D-Bus) · Eventi: journald · Dischi: lsblk (sola lettura)",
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
