//! The main window: console tree on the left, details in the middle,
//! "Azioni" pane on the right — the classic Windows MMC layout.

use crate::devices::{self, Category, Device};
use crate::disks::{self, Disk, Segment, Volume};
use crate::events::{self, Event, Level, Log, Query, Since};
use crate::overview::Overview;
use crate::services::{self, Action, Details, Service};
use crate::util::{Task, human_size};
use egui::{Color32, RichText, Sense, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use std::collections::HashSet;

const WIN_BLUE: Color32 = Color32::from_rgb(0, 103, 192);
const SEL_BG: Color32 = Color32::from_rgb(204, 232, 255);
const WARN: Color32 = Color32::from_rgb(230, 160, 0);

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

    fn icon(self) -> &'static str {
        match self {
            Node::Root => "💻",
            Node::SystemTools | Node::ServicesApps => "🛠",
            Node::EventViewer => "📋",
            Node::EventLog(_) => "📄",
            Node::Devices => "🖥",
            Node::Storage => "🗄",
            Node::DiskMgmt => "💽",
            Node::Services => "⚙",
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
            Node::SystemTools => "Visualizzatore eventi e Gestione dispositivi",
            Node::EventViewer => {
                "Registri di sistema (journald), filtrabili per livello e servizio"
            }
            Node::Devices => "Hardware installato e driver in uso",
            Node::Storage => "Dischi e partizioni",
            Node::DiskMgmt => "Dischi, partizioni e spazio libero (sola lettura)",
            Node::ServicesApps => "Servizi di sistema",
            Node::Services => "Avvia, arresta e configura i servizi (systemd)",
            _ => "",
        }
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

    overview: Overview,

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

    disks: Vec<Disk>,
    disks_task: Task<Vec<Disk>>,
    disks_loaded: bool,
    disks_error: Option<String>,
    disk_selected: Option<String>,
}

fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Light);
    let mut v = egui::Visuals::light();
    v.selection.bg_fill = SEL_BG;
    v.selection.stroke = Stroke::new(1.0, Color32::BLACK);
    v.panel_fill = Color32::from_rgb(245, 246, 247);
    v.window_fill = Color32::WHITE;
    v.extreme_bg_color = Color32::WHITE;
    v.faint_bg_color = Color32::from_rgb(246, 248, 250);
    v.hyperlink_color = WIN_BLUE;
    ctx.set_visuals_of(egui::Theme::Light, v);
    // Plain labels must not swallow clicks meant for table rows.
    ctx.all_styles_mut(|s| s.interaction.selectable_labels = false);
}

impl WinPanApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_style(&cc.egui_ctx);
        let mut expanded = HashSet::new();
        expanded.extend([
            Node::Root,
            Node::SystemTools,
            Node::Storage,
            Node::ServicesApps,
        ]);
        let start = std::env::var("WINPAN_START").unwrap_or_default();
        let node = match start.as_str() {
            "devices" => Node::Devices,
            "services" => Node::Services,
            "events" => Node::EventLog(Log::System),
            "disks" => Node::DiskMgmt,
            _ => Node::Root,
        };
        if matches!(node, Node::EventLog(_)) {
            expanded.insert(Node::EventViewer);
        }
        Self {
            node,
            back: vec![],
            forward: vec![],
            expanded,
            show_tree: true,
            show_actions: true,
            show_about: false,
            status: if crate::demo::enabled() {
                "Modalità dimostrativa: servizi, eventi e dischi sono dati di esempio".into()
            } else {
                "Pronto".into()
            },
            error_dialog: None,
            overview: Overview::load(),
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
            disks: vec![],
            disks_task: Task::default(),
            disks_loaded: false,
            disks_error: None,
            disk_selected: None,
        }
    }

    fn navigate(&mut self, node: Node) {
        if node != self.node {
            self.back.push(self.node);
            self.forward.clear();
            self.node = node;
        }
    }

    // ---------------------------------------------------------------- loading

    fn poll_tasks(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.devices_task.poll() {
            self.devices = r.unwrap_or_default();
            self.devices_loaded = true;
            self.dev_selected = None;
            self.status = format!("{} dispositivi rilevati", self.devices.len());
        }
        if let Some(r) = self.services_task.poll() {
            self.services_loaded = true;
            match r {
                Ok(s) => {
                    self.services = s;
                    self.services_error = None;
                    self.status = format!("{} servizi", self.services.len());
                }
                Err(e) => self.services_error = Some(e),
            }
        }
        if let Some(r) = self.svc_action.poll() {
            match r {
                Ok(msg) => self.status = msg,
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
            self.status = format!("{} eventi", self.events.len());
        }
        if let Some(r) = self.disks_task.poll() {
            self.disks_loaded = true;
            match r {
                Ok(d) => {
                    self.disks = d;
                    self.disks_error = None;
                    self.status = format!("{} dischi", self.disks.len());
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
    fn reload_disks(&mut self, ctx: &egui::Context) {
        self.disks_task = Task::spawn(ctx, disks::scan);
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        match self.node {
            Node::Root => self.overview = Overview::load(),
            Node::Devices => self.reload_devices(ctx),
            Node::Services => self.reload_services(ctx),
            Node::EventLog(_) => self.reload_events(ctx),
            Node::DiskMgmt => self.reload_disks(ctx),
            _ => {}
        }
        self.status = "Aggiornamento in corso…".into();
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

    fn show_service_events(&mut self, ctx: &egui::Context, unit: String) {
        self.query.unit = unit;
        self.query.log = Log::System;
        self.expanded.insert(Node::EventViewer);
        self.navigate(Node::EventLog(Log::System));
        self.reload_events(ctx);
    }

    // ---------------------------------------------------------------- chrome

    fn menu_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Esci").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Azione", |ui| {
                if ui.button("Aggiorna\tF5").clicked() {
                    self.refresh(&ui.ctx().clone());
                }
            });
            ui.menu_button("Visualizza", |ui| {
                ui.checkbox(&mut self.show_tree, "Albero della console");
                ui.checkbox(&mut self.show_actions, "Riquadro azioni");
            });
            ui.menu_button("?", |ui| {
                if ui.button("Informazioni su WinPan").clicked() {
                    self.show_about = true;
                }
            });
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let can_back = !self.back.is_empty();
            let can_fwd = !self.forward.is_empty();
            if ui
                .add_enabled(can_back, egui::Button::new("⬅"))
                .on_hover_text("Indietro")
                .clicked()
                && let Some(n) = self.back.pop()
            {
                self.forward.push(self.node);
                self.node = n;
            }
            if ui
                .add_enabled(can_fwd, egui::Button::new("➡"))
                .on_hover_text("Avanti")
                .clicked()
                && let Some(n) = self.forward.pop()
            {
                self.back.push(self.node);
                self.node = n;
            }
            ui.separator();
            if ui
                .button("⟳ Aggiorna")
                .on_hover_text("Aggiorna (F5)")
                .clicked()
            {
                self.refresh(&ui.ctx().clone());
            }
            if ui
                .selectable_label(self.show_tree, "☰ Albero")
                .on_hover_text("Mostra/nascondi albero della console")
                .clicked()
            {
                self.show_tree = !self.show_tree;
            }
            if ui
                .selectable_label(self.show_actions, "☰ Azioni")
                .on_hover_text("Mostra/nascondi riquadro azioni")
                .clicked()
            {
                self.show_actions = !self.show_actions;
            }
        });
    }

    fn tree(&mut self, ui: &mut Ui, node: Node, depth: usize) {
        let children = node.children();
        let open = self.expanded.contains(&node);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(depth as f32 * 14.0);
            if children.is_empty() {
                ui.add_space(14.0);
            } else {
                let arrow = if open { "⏷" } else { "⏵" };
                if ui
                    .add(egui::Label::new(RichText::new(arrow).weak()).sense(Sense::click()))
                    .clicked()
                {
                    if open {
                        self.expanded.remove(&node);
                    } else {
                        self.expanded.insert(node);
                    }
                }
            }
            let r = ui.selectable_label(
                self.node == node,
                format!("{} {}", node.icon(), node.label()),
            );
            if r.clicked() {
                self.navigate(node);
            }
            if r.double_clicked() && !children.is_empty() {
                if open {
                    self.expanded.remove(&node);
                } else {
                    self.expanded.insert(node);
                }
            }
        });
        if open {
            for c in children {
                self.tree(ui, c, depth + 1);
            }
        }
    }

    fn actions_pane(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::Frame::new()
            .fill(Color32::from_rgb(222, 234, 246))
            .inner_margin(6.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong("Azioni");
            });
        ui.add_space(4.0);
        ui.strong(self.node.label());
        let link = |ui: &mut Ui, text: &str| ui.add(egui::Button::new(text).frame(false)).clicked();
        if link(ui, "⟳ Aggiorna") {
            self.refresh(&ctx);
        }
        match self.node {
            Node::Devices => {
                if link(ui, "🔍 Rileva modifiche hardware") {
                    self.refresh(&ctx);
                }
                if let Some(i) = self.dev_selected
                    && let Some(d) = self.devices.get(i)
                {
                    ui.separator();
                    ui.strong(&d.name);
                    if link(ui, "📝 Proprietà") {
                        self.dev_props = Some((i, 0));
                    }
                }
            }
            Node::Services => {
                if let Some(name) = self.svc_selected.clone() {
                    let svc = self.services.iter().find(|s| s.name == name).cloned();
                    ui.separator();
                    ui.strong(&name);
                    let busy = self.svc_action.busy();
                    let running = svc.as_ref().is_some_and(Service::is_running);
                    let enabled = svc.as_ref().is_some_and(|s| s.file_state == "enabled");
                    ui.add_enabled_ui(!busy, |ui| {
                        if !running && link(ui, "▶ Avvia") {
                            self.service_action(&ctx, Action::Start, name.clone());
                        }
                        if running && link(ui, "⏹ Arresta") {
                            self.service_action(&ctx, Action::Stop, name.clone());
                        }
                        if running && link(ui, "🔄 Riavvia") {
                            self.service_action(&ctx, Action::Restart, name.clone());
                        }
                        if !enabled && link(ui, "⏩ Imposta avvio automatico") {
                            self.service_action(&ctx, Action::Enable, name.clone());
                        }
                        if enabled && link(ui, "🚫 Disabilita avvio automatico") {
                            self.service_action(&ctx, Action::Disable, name.clone());
                        }
                    });
                    if link(ui, "📝 Proprietà") {
                        self.open_service_props(&ctx, name.clone());
                    }
                    if link(ui, "📋 Visualizza eventi") {
                        self.show_service_events(&ctx, name);
                    }
                }
            }
            Node::EventLog(_) => {
                if link(ui, "✖ Cancella filtro") {
                    let log = self.query.log;
                    self.query = Query {
                        log,
                        ..Query::default()
                    };
                    self.ev_search.clear();
                    self.reload_events(&ctx);
                }
                if let Some(ev) = self
                    .ev_selected
                    .and_then(|i| self.filtered_events().get(i).copied().cloned())
                {
                    ui.separator();
                    ui.strong(format!("Evento {}", ev.time));
                    if link(ui, "📋 Copia dettagli") {
                        let text = ev
                            .fields
                            .iter()
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        ctx.copy_text(text);
                        self.status = "Dettagli evento copiati negli appunti".into();
                    }
                    if !ev.unit.is_empty() && link(ui, "🔎 Solo eventi di questa unità") {
                        self.query.unit = ev.unit.clone();
                        self.reload_events(&ctx);
                    }
                }
            }
            Node::DiskMgmt => {
                ui.separator();
                ui.label(RichText::new("🔒 Sola lettura").color(WIN_BLUE));
                ui.label(
                    RichText::new(
                        "Formattazione, partizionamento e montaggio non sono disponibili.",
                    )
                    .small()
                    .weak(),
                );
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- pages

    fn page_overview(&mut self, ui: &mut Ui, node: Node) {
        ui.heading(node.label());
        ui.add_space(6.0);
        if node == Node::Root {
            egui::Grid::new("overview")
                .num_columns(2)
                .spacing([24.0, 6.0])
                .striped(true)
                .show(ui, |ui| {
                    for (k, v) in &self.overview.rows {
                        ui.label(RichText::new(k).strong());
                        ui.label(v);
                        ui.end_row();
                    }
                });
            ui.add_space(14.0);
        }
        ui.label(RichText::new("Nome").strong());
        ui.separator();
        let mut go = None;
        for c in node.children() {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(false, format!("{} {}", c.icon(), c.label()))
                    .double_clicked()
                {
                    go = Some(c);
                }
                ui.label(RichText::new(c.description()).weak());
            });
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new("Fai doppio clic su un elemento per aprirlo.")
                .small()
                .weak(),
        );
        if let Some(c) = go {
            self.expanded.insert(node);
            self.navigate(c);
        }
    }

    fn page_devices(&mut self, ui: &mut Ui) {
        if self.devices_task.busy() && !self.devices_loaded {
            ui.spinner();
            return;
        }
        let host = self
            .overview
            .rows
            .first()
            .map(|r| r.1.clone())
            .unwrap_or_else(|| "Computer".into());
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.label(format!("💻 {host}"));
            let mut cats: Vec<Category> = self.devices.iter().map(|d| d.category).collect();
            cats.dedup();
            for cat in cats {
                let open = !self.dev_collapsed.contains(&cat);
                let has_problem = self
                    .devices
                    .iter()
                    .any(|d| d.category == cat && d.problem.is_some());
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    let arrow = if open { "⏷" } else { "⏵" };
                    let r =
                        ui.add(egui::Label::new(RichText::new(arrow).weak()).sense(Sense::click()));
                    let l = ui.selectable_label(false, format!("{} {}", cat.icon(), cat.label()));
                    if r.clicked() || l.double_clicked() || l.clicked() {
                        if open {
                            self.dev_collapsed.remove(&cat);
                            self.dev_collapsed.insert(cat);
                        } else {
                            self.dev_collapsed.remove(&cat);
                        }
                    }
                    if has_problem && !open {
                        ui.label(RichText::new("⚠").color(WARN));
                    }
                });
                if !open {
                    continue;
                }
                for (i, d) in self
                    .devices
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| d.category == cat)
                {
                    ui.horizontal(|ui| {
                        ui.add_space(46.0);
                        if d.problem.is_some() {
                            ui.label(RichText::new("⚠").color(WARN));
                        }
                        let r = ui.selectable_label(
                            self.dev_selected == Some(i),
                            format!("{} {}", cat.icon(), d.name),
                        );
                        if r.clicked() {
                            self.dev_selected = Some(i);
                        }
                        if r.double_clicked() {
                            self.dev_props = Some((i, 0));
                        }
                        r.context_menu(|ui| {
                            if ui.button("Proprietà").clicked() {
                                self.dev_props = Some((i, 0));
                                ui.close();
                            }
                        });
                    });
                }
            }
        });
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
        egui::Window::new(format!("Proprietà - {}", d.name))
            .id(egui::Id::unique("dev_props"))
            .default_pos([320.0, 110.0])
            .open(&mut open)
            .default_width(460.0)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (n, t) in ["Generale", "Driver", "Dettagli"].iter().enumerate() {
                        ui.selectable_value(&mut tab, n, *t);
                    }
                });
                ui.separator();
                match tab {
                    0 => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(d.category.icon()).size(28.0));
                            ui.label(RichText::new(&d.name).strong());
                        });
                        ui.add_space(6.0);
                        egui::Grid::new("dev_gen").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                            ui.label("Tipo dispositivo:");
                            ui.label(d.category.label());
                            ui.end_row();
                            ui.label("Produttore:");
                            ui.label(if d.manufacturer.is_empty() { "Sconosciuto" } else { &d.manufacturer });
                            ui.end_row();
                            ui.label("Posizione:");
                            ui.label(&d.location);
                            ui.end_row();
                        });
                        ui.add_space(8.0);
                        ui.label("Stato dispositivo");
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if d.problem.is_some() {
                                ui.label(RichText::new(d.status_text()).color(WARN));
                            } else {
                                ui.label(d.status_text());
                            }
                        });
                    }
                    1 => {
                        egui::Grid::new("dev_drv").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                            ui.label("Driver (modulo kernel):");
                            ui.label(d.driver.clone().unwrap_or_else(|| "Nessuno".into()));
                            ui.end_row();
                            ui.label("Versione driver:");
                            ui.label(d.driver_version().unwrap_or_else(|| "Incluso nel kernel".into()));
                            ui.end_row();
                            ui.label("Fornitore driver:");
                            ui.label("Kernel Linux");
                            ui.end_row();
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Su Linux i driver fanno parte del kernel e si aggiornano con il sistema: \
                                 non serve installarli a mano come su Windows.",
                            )
                            .small()
                            .weak(),
                        );
                    }
                    _ => {
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            egui::Grid::new("dev_det").num_columns(2).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                                for (k, v) in &d.details {
                                    ui.label(k);
                                    ui.add(egui::Label::new(v).selectable(true));
                                    ui.end_row();
                                }
                            });
                        });
                    }
                }
            });
        self.dev_props = if open { Some((i, tab)) } else { None };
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
                SvcSort::Name => a.name.cmp(&b.name),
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
        if let Some(e) = &self.services_error {
            error_box(ui, "Impossibile leggere l'elenco dei servizi", e);
            return;
        }
        if !self.services_loaded {
            ui.spinner();
            return;
        }
        ui.horizontal(|ui| {
            ui.label("🔍");
            ui.add(
                egui::TextEdit::singleline(&mut self.svc_filter)
                    .hint_text("Cerca servizio…")
                    .desired_width(220.0),
            );
            if self.svc_action.busy() {
                ui.spinner();
                ui.label("Operazione in corso…");
            }
        });
        ui.add_space(4.0);

        // "Estesa" view: description of the selected service on the left, like Windows.
        let selected = self
            .svc_selected
            .as_ref()
            .and_then(|n| self.services.iter().find(|s| &s.name == n))
            .cloned();
        let mut action: Option<(Action, String)> = None;
        let mut props: Option<String> = None;
        let mut events: Option<String> = None;
        let show_extended = ui.available_width() > 640.0;
        if show_extended {
            egui::Panel::left("svc_extended")
                .resizable(false)
                .exact_size(190.0)
                .show(ui, |ui| match &selected {
                    None => {
                        ui.label(
                            RichText::new(
                                "Seleziona un elemento per visualizzarne la descrizione.",
                            )
                            .weak(),
                        );
                    }
                    Some(s) => {
                        ui.label(RichText::new(s.display_name()).strong().size(15.0));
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
                        ui.add_space(8.0);
                        ui.label(RichText::new("Descrizione:").strong());
                        ui.label(if s.description.is_empty() {
                            "(nessuna descrizione)"
                        } else {
                            &s.description
                        });
                        ui.add_space(6.0);
                        ui.label(format!("Unità: {}", s.name));
                        ui.label(format!("Stato: {}", s.status()));
                        ui.label(format!("Tipo di avvio: {}", s.startup()));
                    }
                });
        }

        let list = self.sorted_services();
        let mut clicked: Option<String> = None;
        let mut sort_click: Option<SvcSort> = None;
        let (cur_col, cur_asc) = self.svc_sort;
        let sel = self.svc_selected.clone();
        let busy = self.svc_action.busy();
        let w = ui.available_width();
        ui.scope(|ui| {
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w * 0.32).at_least(80.0).clip(true))
                .column(Column::initial(w * 0.36).at_least(80.0).clip(true))
                .column(Column::initial(w * 0.14).at_least(60.0).clip(true))
                .column(Column::remainder().at_least(80.0).clip(true))
                .header(22.0, |mut h| {
                    for (col, title) in [
                        (SvcSort::Name, "Nome"),
                        (SvcSort::Description, "Descrizione"),
                        (SvcSort::Status, "Stato"),
                        (SvcSort::Startup, "Tipo di avvio"),
                    ] {
                        h.col(|ui| {
                            let arrow = if col == cur_col {
                                if cur_asc { " ⏶" } else { " ⏷" }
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
                                .clicked()
                            {
                                sort_click = Some(col);
                            }
                        });
                    }
                })
                .body(|body| {
                    body.rows(20.0, list.len(), |mut row| {
                        let s = list[row.index()];
                        row.set_selected(sel.as_deref() == Some(s.name.as_str()));
                        row.col(|ui| {
                            ui.label(format!("⚙ {}", s.name));
                        });
                        row.col(|ui| {
                            ui.label(&s.description);
                        });
                        row.col(|ui| {
                            let color = match s.active_state.as_str() {
                                "failed" => Color32::from_rgb(200, 30, 30),
                                "active" => Color32::from_rgb(0, 120, 60),
                                _ => ui.visuals().weak_text_color(),
                            };
                            ui.label(RichText::new(s.status()).color(color));
                        });
                        row.col(|ui| {
                            ui.label(s.startup());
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
                                for a in [Action::Start, Action::Stop, Action::Restart] {
                                    let enabled = (a == Action::Start) != s.is_running();
                                    if ui
                                        .add_enabled(enabled, egui::Button::new(a.label()))
                                        .clicked()
                                    {
                                        action = Some((a, s.name.clone()));
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if ui.button(Action::Enable.label()).clicked() {
                                    action = Some((Action::Enable, s.name.clone()));
                                    ui.close();
                                }
                                if ui.button(Action::Disable.label()).clicked() {
                                    action = Some((Action::Disable, s.name.clone()));
                                    ui.close();
                                }
                            });
                            ui.separator();
                            if ui.button("Visualizza eventi").clicked() {
                                events = Some(s.name.clone());
                                ui.close();
                            }
                            if ui.button("Proprietà").clicked() {
                                props = Some(s.name.clone());
                                ui.close();
                            }
                        });
                    });
                });
        });

        if let Some(c) = clicked {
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
            self.show_service_events(&ctx, n);
        }
    }

    fn service_window(&mut self, ctx: &egui::Context) {
        let Some(p) = &mut self.svc_props else { return };
        let mut open = true;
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
            .default_pos([320.0, 90.0])
            .open(&mut open)
            .default_width(480.0)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut p.tab, 0, "Generale");
                    ui.selectable_value(&mut p.tab, 1, "Dipendenze");
                });
                ui.separator();
                if let Some(e) = &p.error {
                    ui.colored_label(Color32::RED, e);
                    return;
                }
                let Some(d) = &p.details else {
                    ui.spinner();
                    return;
                };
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
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Nome servizio:");
                            ui.add(egui::Label::new(d.get("Id")).selectable(true));
                            ui.end_row();
                            ui.label("Nome visualizzato:");
                            ui.label(d.get("Description"));
                            ui.end_row();
                            ui.label("Percorso eseguibile:");
                            ui.add(
                                egui::Label::new(if exec.is_empty() { "—" } else { &exec })
                                    .selectable(true)
                                    .wrap(),
                            );
                            ui.end_row();
                            ui.label("File di configurazione:");
                            ui.add(egui::Label::new(d.get("FragmentPath")).selectable(true));
                            ui.end_row();
                            ui.label("Tipo di avvio:");
                            ui.label(services::startup_label(d.get("UnitFileState")));
                            ui.end_row();
                        });
                    ui.add_space(4.0);
                    ui.add_enabled_ui(!busy, |ui| {
                        ui.horizontal(|ui| {
                            if d.get("UnitFileState") != "enabled"
                                && ui.button("Imposta Automatico").clicked()
                            {
                                action = Some(Action::Enable);
                            }
                            if d.get("UnitFileState") == "enabled"
                                && ui.button("Imposta Disabilitato").clicked()
                            {
                                action = Some(Action::Disable);
                            }
                        });
                    });
                    ui.separator();
                    egui::Grid::new("svc_state")
                        .num_columns(2)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Stato servizio:");
                            ui.strong(svc.status());
                            ui.end_row();
                            let pid = d.get("MainPID");
                            if !pid.is_empty() && pid != "0" {
                                ui.label("PID:");
                                ui.label(pid);
                                ui.end_row();
                            }
                            let since = d.get("ActiveEnterTimestamp");
                            if !since.is_empty() {
                                ui.label("Attivo dal:");
                                ui.label(since);
                                ui.end_row();
                            }
                            if let Ok(mem) = d.get("MemoryCurrent").parse::<u64>()
                                && mem < u64::MAX / 2
                            {
                                ui.label("Memoria:");
                                ui.label(human_size(mem));
                                ui.end_row();
                            }
                            let user = d.get("User");
                            ui.label("Account:");
                            ui.label(if user.is_empty() {
                                "root (Sistema locale)"
                            } else {
                                user
                            });
                            ui.end_row();
                        });
                    ui.add_space(6.0);
                    ui.add_enabled_ui(!busy, |ui| {
                        ui.horizontal(|ui| {
                            let running = svc.is_running();
                            if ui
                                .add_enabled(!running, egui::Button::new("Avvia"))
                                .clicked()
                            {
                                action = Some(Action::Start);
                            }
                            if ui
                                .add_enabled(running, egui::Button::new("Arresta"))
                                .clicked()
                            {
                                action = Some(Action::Stop);
                            }
                            if ui
                                .add_enabled(running, egui::Button::new("Riavvia"))
                                .clicked()
                            {
                                action = Some(Action::Restart);
                            }
                            if busy {
                                ui.spinner();
                            }
                        });
                    });
                    ui.label(
                        RichText::new(
                            "Le modifiche possono richiedere la password di amministratore.",
                        )
                        .small()
                        .weak(),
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
            });
        if let Some(a) = action {
            self.service_action(ctx, a, name);
        }
        if !open {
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
        let mut apply = false;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Registrato:");
                egui::ComboBox::from_id_salt("since")
                    .selected_text(self.query.since.label())
                    .show_ui(ui, |ui| {
                        for s in Since::ALL {
                            if ui
                                .selectable_value(&mut self.query.since, s, s.label())
                                .changed()
                            {
                                apply = true;
                            }
                        }
                    });
                ui.separator();
                ui.label("Livello evento:");
                for l in Level::ALL {
                    let r = ui.checkbox(
                        &mut self.query.levels[l.index()],
                        RichText::new(format!("{} {}", l.icon(), l.label())).color(l.color()),
                    );
                    apply |= r.changed();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Servizio/unità:");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.query.unit)
                        .hint_text("es. NetworkManager.service")
                        .desired_width(200.0),
                );
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    apply = true;
                }
                ui.label("Cerca nel testo:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.ev_search)
                        .hint_text("parole chiave…")
                        .desired_width(180.0),
                );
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

        if let Some(e) = &self.events_error {
            error_box(
                ui,
                "Impossibile leggere il registro",
                &format!(
                    "{e}\n\nSuggerimento: per leggere i registri di sistema l'utente deve far parte del gruppo \
                     'systemd-journal' o 'adm' (sudo usermod -aG systemd-journal $USER, poi riaccedi)."
                ),
            );
            return;
        }

        let list = self.filtered_events();
        ui.horizontal(|ui| {
            ui.strong(log.label());
            ui.label(format!("   Numero di eventi: {}", list.len()));
            if self.events.len() >= self.query.limit {
                ui.label(
                    RichText::new(format!("(mostrati gli ultimi {})", self.query.limit)).weak(),
                );
            }
        });

        let selected = self.ev_selected.and_then(|i| list.get(i).copied()).cloned();
        egui::Panel::bottom("ev_detail")
            .resizable(true)
            .default_size(220.0)
            .min_size(80.0)
            .show(ui, |ui| match &selected {
                None => {
                    ui.label(RichText::new("Seleziona un evento per vederne i dettagli.").weak());
                }
                Some(ev) => event_details(ui, ev),
            });

        let mut clicked = None;
        let sel = self.ev_selected;
        let w = ui.available_width();
        ui.scope(|ui| {
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w * 0.13).at_least(60.0).clip(true))
                .column(Column::initial(w * 0.17).at_least(80.0).clip(true))
                .column(Column::initial(w * 0.13).at_least(60.0).clip(true))
                .column(Column::initial(w * 0.17).at_least(60.0).clip(true))
                .column(Column::remainder().at_least(100.0).clip(true))
                .header(22.0, |mut h| {
                    for t in ["Livello", "Data e ora", "Origine", "Unità", "Messaggio"] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|body| {
                    body.rows(20.0, list.len(), |mut row| {
                        let i = row.index();
                        let ev = list[i];
                        row.set_selected(sel == Some(i));
                        row.col(|ui| {
                            ui.label(
                                RichText::new(format!("{} {}", ev.level.icon(), ev.level.label()))
                                    .color(ev.level.color()),
                            );
                        });
                        row.col(|ui| {
                            ui.label(&ev.time);
                        });
                        row.col(|ui| {
                            ui.label(&ev.source);
                        });
                        row.col(|ui| {
                            ui.label(&ev.unit);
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
        if let Some(i) = clicked {
            self.ev_selected = Some(i);
        }
    }

    fn page_disks(&mut self, ui: &mut Ui) {
        egui::Frame::new()
            .fill(Color32::from_rgb(255, 248, 220))
            .stroke(Stroke::new(1.0, Color32::from_rgb(230, 200, 120)))
            .inner_margin(6.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label("🔒 Modalità sola lettura: WinPan mostra dischi e partizioni ma non formatta, partiziona né monta nulla.");
            });
        ui.add_space(4.0);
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
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        for d in &disks {
                            if let Some(c) = disk_row(ui, d, self.disk_selected.as_deref()) {
                                clicked = Some(c);
                            }
                            ui.add_space(6.0);
                        }
                        ui.horizontal(|ui| {
                            legend(ui, Color32::BLACK, "Non allocato");
                            legend(ui, WIN_BLUE, "Partizione primaria");
                            legend(ui, Color32::from_rgb(120, 60, 160), "Crittografata / LVM");
                        });
                    });
            });

        let vols = disks::flat_volumes(&disks);
        let sel = self.disk_selected.clone();
        let w = ui.available_width();
        ui.scope(|ui| {
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w * 0.2).at_least(80.0).clip(true))
                .column(Column::initial(w * 0.08).clip(true))
                .column(Column::initial(w * 0.06).clip(true))
                .column(Column::initial(w * 0.08).clip(true))
                .column(Column::initial(w * 0.22).clip(true))
                .column(Column::initial(w * 0.1).clip(true))
                .column(Column::initial(w * 0.12).clip(true))
                .column(Column::remainder().at_least(50.0).clip(true))
                .header(22.0, |mut h| {
                    for t in [
                        "Volume",
                        "Layout",
                        "Tipo",
                        "File system",
                        "Stato",
                        "Capacità",
                        "Spazio disponibile",
                        "% libero",
                    ] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|body| {
                    body.rows(20.0, vols.len(), |mut row| {
                        let v = vols[row.index()];
                        row.set_selected(sel.as_deref() == Some(v.path.as_str()));
                        row.col(|ui| {
                            ui.label(v.title())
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
                            if let (Some(a), true) = (v.fsavail, v.size > 0) {
                                let total = v.fsused.map(|u| u + a).unwrap_or(v.size).max(1);
                                ui.label(format!("{} %", a * 100 / total));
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

fn legend(ui: &mut Ui, color: Color32, text: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, color);
    ui.label(text);
    ui.add_space(10.0);
}

fn segment_color(v: &Volume) -> Color32 {
    if v.fstype == "crypto_LUKS" || v.fstype == "LVM2_member" || !v.children.is_empty() {
        Color32::from_rgb(120, 60, 160)
    } else {
        WIN_BLUE
    }
}

/// One row of the graphical disk map: info box on the left, partitions on the right.
fn disk_row(ui: &mut Ui, d: &Disk, selected: Option<&str>) -> Option<String> {
    let height = 74.0;
    let width = ui.available_width().max(400.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let text_color = ui.visuals().text_color();
    let font = egui::FontId::proportional(12.0);
    let bold = egui::FontId::proportional(13.0);

    // Left info box.
    let info = egui::Rect::from_min_size(rect.min, egui::vec2(150.0, height));
    painter.rect_filled(info, 0.0, Color32::from_rgb(230, 232, 235));
    painter.rect_stroke(
        info,
        0.0,
        Stroke::new(1.0, Color32::GRAY),
        egui::StrokeKind::Inside,
    );
    let label = if d.volume.name.starts_with("sr") {
        format!("CD-ROM {}", d.index)
    } else {
        format!("Disco {}", d.index)
    };
    let lines = [
        (label, bold.clone()),
        (d.kind_label().to_string(), font.clone()),
        (human_size(d.volume.size), font.clone()),
        ("Online".to_string(), font.clone()),
    ];
    for (i, (t, f)) in lines.into_iter().enumerate() {
        painter.text(
            info.min + egui::vec2(6.0, 6.0 + i as f32 * 16.0),
            egui::Align2::LEFT_TOP,
            t,
            f,
            text_color,
        );
    }
    let resp = ui.interact(info, ui.scope_id().with(("disk", d.index)), Sense::hover());
    resp.on_hover_text(format!(
        "{}\nModello: {}\nSeriale: {}\nConnessione: {}\nTabella partizioni: {}\nProtetto da scrittura: {}",
        d.volume.path, d.model, d.serial, d.transport, d.table, if d.readonly { "Sì" } else { "No" }
    ));

    // Partitions.
    let segs = d.segments();
    let area = egui::Rect::from_min_max(egui::pos2(info.max.x + 2.0, rect.min.y), rect.max);
    let total: u64 = segs
        .iter()
        .map(|s| match s {
            Segment::Part(v) => v.size,
            Segment::Free(n) => *n,
        })
        .sum::<u64>()
        .max(1);
    let min_w = 90.0_f32.min(area.width() / segs.len().max(1) as f32);
    let flexible = area.width() - min_w * segs.len() as f32;
    let mut x = area.min.x;
    let mut clicked = None;
    for (i, s) in segs.iter().enumerate() {
        let size = match s {
            Segment::Part(v) => v.size,
            Segment::Free(n) => *n,
        };
        let w = min_w + flexible.max(0.0) * size as f32 / total as f32;
        let r = egui::Rect::from_min_size(egui::pos2(x, area.min.y), egui::vec2(w - 2.0, height));
        x += w;
        let (stripe, title, l2, l3, path) = match s {
            Segment::Part(v) => (
                segment_color(v),
                v.title(),
                format!("{} {}", human_size(v.size), v.fs_display()),
                v.status(),
                Some(v.path.clone()),
            ),
            Segment::Free(n) => (
                Color32::BLACK,
                String::new(),
                human_size(*n),
                "Non allocato".into(),
                None,
            ),
        };
        let is_sel = path.is_some() && path.as_deref() == selected;
        painter.rect_filled(r, 0.0, if is_sel { SEL_BG } else { Color32::WHITE });
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(1.0, Color32::GRAY),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(r.min, egui::vec2(r.width(), 8.0)),
            0.0,
            stripe,
        );
        if is_sel {
            painter.rect_stroke(
                r.shrink(2.0),
                0.0,
                Stroke::new(1.0, Color32::BLACK),
                egui::StrokeKind::Inside,
            );
        }
        let clip = painter.with_clip_rect(r.shrink(3.0));
        clip.text(
            r.min + egui::vec2(6.0, 14.0),
            egui::Align2::LEFT_TOP,
            title,
            bold.clone(),
            text_color,
        );
        clip.text(
            r.min + egui::vec2(6.0, 32.0),
            egui::Align2::LEFT_TOP,
            l2,
            font.clone(),
            text_color,
        );
        clip.text(
            r.min + egui::vec2(6.0, 48.0),
            egui::Align2::LEFT_TOP,
            l3,
            font.clone(),
            text_color,
        );
        if let Some(p) = path {
            let resp = ui.interact(r, ui.scope_id().with(("seg", d.index, i)), Sense::click());
            if resp.clicked() {
                clicked = Some(p);
            }
        }
    }
    clicked
}

fn event_details(ui: &mut Ui, ev: &Event) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Evento — {}", ev.source)).strong());
    });
    ui.separator();
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(Color32::WHITE)
                .stroke(Stroke::new(1.0, Color32::LIGHT_GRAY))
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(&ev.message).selectable(true).wrap());
                });
            ui.add_space(6.0);
            egui::Grid::new("ev_grid")
                .num_columns(4)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Nome registro:");
                    ui.label("journald");
                    ui.label("Origine:");
                    ui.label(&ev.source);
                    ui.end_row();
                    ui.label("Data e ora:");
                    ui.label(&ev.time);
                    ui.label("Unità:");
                    ui.label(&ev.unit);
                    ui.end_row();
                    ui.label("Livello:");
                    ui.label(RichText::new(ev.level.label()).color(ev.level.color()));
                    ui.label("PID:");
                    ui.label(&ev.pid);
                    ui.end_row();
                    ui.label("Computer:");
                    ui.label(&ev.host);
                    ui.end_row();
                });
            egui::CollapsingHeader::new("Tutti i campi (dettagli)").show(ui, |ui| {
                egui::Grid::new("ev_fields")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        for (k, v) in &ev.fields {
                            ui.label(RichText::new(k).monospace());
                            ui.add(egui::Label::new(v).selectable(true).wrap());
                            ui.end_row();
                        }
                    });
            });
        });
}

fn list_box(ui: &mut Ui, id: &str, items: &[String]) {
    egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, Color32::LIGHT_GRAY))
        .inner_margin(4.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt(id)
                .max_height(140.0)
                .show(ui, |ui| {
                    if items.is_empty() {
                        ui.label(RichText::new("(nessuno)").weak());
                    }
                    for i in items {
                        ui.label(format!("⚙ {i}"));
                    }
                });
        });
}

fn error_box(ui: &mut Ui, title: &str, msg: &str) {
    egui::Frame::new()
        .fill(Color32::from_rgb(253, 236, 234))
        .stroke(Stroke::new(1.0, Color32::from_rgb(220, 120, 110)))
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("❌ {title}")).strong());
            ui.add(egui::Label::new(msg).wrap());
        });
}

impl eframe::App for WinPanApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_tasks(&ctx);
        self.ensure_loaded(&ctx);

        if ui.input(|i| i.key_pressed(egui::Key::F5)) {
            self.refresh(&ctx);
        }

        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(2.0);
            self.toolbar(ui);
            ui.add_space(2.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
            });
        });
        if self.show_tree {
            egui::Panel::left("tree")
                .resizable(true)
                .default_size(250.0)
                .min_size(160.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            ui.add_space(4.0);
                            self.tree(ui, Node::Root, 0);
                        });
                });
        }
        if self.show_actions {
            egui::Panel::right("actions")
                .resizable(true)
                .default_size(210.0)
                .min_size(150.0)
                .show(ui, |ui| {
                    self.actions_pane(ui);
                });
        }
        egui::CentralPanel::default().show(ui, |ui| match self.node {
            Node::Devices => self.page_devices(ui),
            Node::Services => self.page_services(ui),
            Node::EventLog(l) => self.page_events(ui, l),
            Node::DiskMgmt => self.page_disks(ui),
            Node::EventViewer => self.page_overview(ui, Node::EventViewer),
            n => self.page_overview(ui, n),
        });

        self.device_window(&ctx);
        self.service_window(&ctx);

        if self.show_about {
            egui::Window::new("Informazioni su WinPan")
                .open(&mut self.show_about)
                .collapsible(false)
                .resizable(false)
                .show(&ctx, |ui| {
                    ui.heading("WinPan");
                    ui.label(format!("Versione {}", env!("CARGO_PKG_VERSION")));
                    ui.label("Gestione computer in stile Windows per Linux.");
                    ui.label("Dispositivi: sysfs · Servizi: systemd (D-Bus) · Eventi: journald · Dischi: lsblk (sola lettura)");
                });
        }
        if let Some((title, msg)) = self.error_dialog.clone() {
            let mut open = true;
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(&ctx, |ui| {
                    ui.label(RichText::new("❌ Operazione non riuscita").strong());
                    ui.add(egui::Label::new(msg).wrap());
                    if ui.button("OK").clicked() {
                        self.error_dialog = None;
                    }
                });
            if !open {
                self.error_dialog = None;
            }
        }
    }
}
