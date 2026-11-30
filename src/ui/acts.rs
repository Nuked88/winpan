//! Per-screen commands. Each page lists what it can do once; the toolbar, the
//! "Azione"/"Visualizza" menus and the "Azioni" pane are all built from that list,
//! so the three always agree (as in the Windows MMC).

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Scope {
    /// Applies to the whole page ("Aggiorna", "Rileva modifiche hardware").
    Page,
    /// Applies to the selected item ("Avvia", "Proprietà").
    Item,
    /// A view option (checkbox or radio in "Visualizza").
    View,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Cmd {
    Refresh,
    Props,
    DevScan,
    DevHighlight,
    DevAuto,
    DevGroup(DevGroup),
    Svc(Action),
    SvcEvents,
    SvcExtended,
    EvOnlyErrors,
    EvClearFilter,
    EvCopy,
    EvSameUnit,
    EvPreview,
    DiskOpen,
    DiskMap,
    DiskList,
    JobRun,
    JobEnable(bool),
    JobEvents,
    UserSettings,
    UserShowSystem,
    ShareOpen,
    ShareCopyPath,
    PerfPause,
}

pub(super) struct Act {
    pub cmd: Cmd,
    pub glyph: &'static str,
    pub color: Color32,
    pub label: String,
    pub enabled: bool,
    /// Some(..) for on/off view options.
    pub checked: Option<bool>,
    pub scope: Scope,
    /// Also shown as a toolbar button.
    pub toolbar: bool,
    pub shortcut: &'static str,
}

fn act(scope: Scope, cmd: Cmd, glyph: &'static str, color: Color32, label: &str) -> Act {
    Act {
        cmd,
        glyph,
        color,
        label: label.to_string(),
        enabled: true,
        checked: None,
        scope,
        toolbar: false,
        shortcut: "",
    }
}

impl Act {
    fn tb(mut self) -> Self {
        self.toolbar = true;
        self
    }
    fn on(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    fn check(mut self, v: bool) -> Self {
        self.checked = Some(v);
        self
    }
    fn key(mut self, k: &'static str) -> Self {
        self.shortcut = k;
        self
    }
}

impl WinPanApp {
    /// Everything the current page can do, in display order.
    pub(super) fn acts(&self) -> Vec<Act> {
        use Scope::*;
        let mut v = vec![act(Page, Cmd::Refresh, "⟳", IC_GREEN, "Aggiorna").key("F5")];
        let props = |enabled: bool| {
            act(Item, Cmd::Props, "📝", IC_GRAY, "Proprietà")
                .tb()
                .on(enabled)
                .key("Invio")
        };
        match self.node {
            Node::Devices => {
                v.push(
                    act(
                        Page,
                        Cmd::DevScan,
                        "🔍",
                        IC_BLUE,
                        "Rileva modifiche hardware",
                    )
                    .tb()
                    .on(!self.devices_task.busy()),
                );
                v.push(props(self.dev_selected.is_some()));
                v.push(
                    act(
                        View,
                        Cmd::DevHighlight,
                        "✨",
                        IC_YELLOW,
                        "Evidenzia le modifiche",
                    )
                    .tb()
                    .check(self.dev_highlight),
                );
                v.push(
                    act(View, Cmd::DevAuto, "⏱", IC_TEAL, "Rilevamento automatico")
                        .tb()
                        .check(self.dev_autoscan),
                );
                v.push(
                    act(
                        View,
                        Cmd::DevGroup(DevGroup::ByType),
                        "🗂",
                        IC_GRAY,
                        "Dispositivi per tipo",
                    )
                    .check(self.dev_group == DevGroup::ByType),
                );
                v.push(
                    act(
                        View,
                        Cmd::DevGroup(DevGroup::ByConnection),
                        "🔌",
                        IC_GRAY,
                        "Dispositivi per connessione",
                    )
                    .check(self.dev_group == DevGroup::ByConnection),
                );
            }
            Node::Services => {
                let svc = self.selected_service();
                let busy = self.svc_action.busy();
                let running = svc.is_some_and(Service::is_running);
                let enabled = svc.is_some_and(|s| s.file_state == "enabled");
                let has = svc.is_some() && !busy;
                v.push(props(svc.is_some()));
                v.push(
                    act(Item, Cmd::Svc(Action::Start), "▶", IC_GREEN, "Avvia")
                        .tb()
                        .on(has && !running),
                );
                v.push(
                    act(Item, Cmd::Svc(Action::Stop), "⏹", IC_RED, "Arresta")
                        .tb()
                        .on(has && running),
                );
                v.push(
                    act(Item, Cmd::Svc(Action::Restart), "🔄", IC_BLUE, "Riavvia")
                        .tb()
                        .on(has && running),
                );
                v.push(
                    act(
                        Item,
                        Cmd::Svc(Action::Enable),
                        "⏩",
                        IC_GREEN,
                        "Avvio automatico",
                    )
                    .on(has && !enabled),
                );
                v.push(
                    act(
                        Item,
                        Cmd::Svc(Action::Disable),
                        "🚫",
                        IC_GRAY,
                        "Disabilita avvio automatico",
                    )
                    .on(has && enabled),
                );
                v.push(
                    act(Item, Cmd::SvcEvents, "📋", IC_ORANGE, "Visualizza eventi")
                        .on(svc.is_some()),
                );
                v.push(
                    act(
                        View,
                        Cmd::SvcExtended,
                        "🗔",
                        IC_GRAY,
                        "Visualizzazione estesa",
                    )
                    .check(self.svc_extended),
                );
            }
            Node::EventLog(_) => {
                let ev = self.selected_event();
                v.push(act(Page, Cmd::EvOnlyErrors, "❌", IC_RED, "Mostra solo errori").tb());
                v.push(act(Page, Cmd::EvClearFilter, "✖", IC_GRAY, "Cancella filtro").tb());
                v.push(props(ev.is_some()));
                v.push(
                    act(Item, Cmd::EvCopy, "📋", IC_GRAY, "Copia dettagli")
                        .tb()
                        .on(ev.is_some())
                        .key("Ctrl+C"),
                );
                v.push(
                    act(
                        Item,
                        Cmd::EvSameUnit,
                        "🔎",
                        IC_BLUE,
                        "Solo eventi di questa unità",
                    )
                    .on(ev.is_some_and(|e| !e.unit.is_empty())),
                );
                v.push(
                    act(View, Cmd::EvPreview, "🗖", IC_GRAY, "Riquadro di anteprima")
                        .tb()
                        .check(self.ev_preview),
                );
            }
            Node::DiskMgmt => {
                let mounted = self
                    .selected_volume()
                    .is_some_and(|v| v.mountpoints.iter().any(|m| m.starts_with('/')));
                v.push(
                    act(
                        Item,
                        Cmd::DiskOpen,
                        "📂",
                        IC_YELLOW,
                        "Apri nel file manager",
                    )
                    .tb()
                    .on(mounted),
                );
                v.push(
                    act(View, Cmd::DiskList, "☰", IC_GRAY, "Elenco volumi")
                        .tb()
                        .check(self.disk_show_list),
                );
                v.push(
                    act(View, Cmd::DiskMap, "▦", IC_PURPLE, "Mappa dei dischi")
                        .tb()
                        .check(self.disk_show_map),
                );
            }
            Node::Scheduler => {
                let job = self.selected_job();
                let timer = job.is_some_and(|j| j.kind != sched::Kind::Cron);
                let busy = self.svc_action.busy();
                v.push(
                    act(Item, Cmd::JobRun, "▶", IC_GREEN, "Esegui ora")
                        .tb()
                        .on(timer && !busy),
                );
                v.push(
                    act(Item, Cmd::JobEnable(true), "✔", IC_GREEN, "Abilita")
                        .tb()
                        .on(timer && !busy && job.is_some_and(|j| !j.enabled)),
                );
                v.push(
                    act(Item, Cmd::JobEnable(false), "🚫", IC_GRAY, "Disabilita")
                        .tb()
                        .on(timer && !busy && job.is_some_and(|j| j.enabled)),
                );
                v.push(
                    act(
                        Item,
                        Cmd::JobEvents,
                        "📋",
                        IC_ORANGE,
                        "Visualizza cronologia (eventi)",
                    )
                    .on(timer),
                );
            }
            Node::Users | Node::Groups | Node::LocalUsers => {
                if self.node != Node::LocalUsers {
                    let has = match self.node {
                        Node::Users => self.user_selected.is_some(),
                        _ => self.group_selected.is_some(),
                    };
                    v.push(props(has));
                }
                v.push(
                    act(
                        Page,
                        Cmd::UserSettings,
                        "⚙",
                        IC_BLUE,
                        "Apri impostazioni account",
                    )
                    .tb(),
                );
                if self.node != Node::LocalUsers {
                    v.push(
                        act(
                            View,
                            Cmd::UserShowSystem,
                            "🛠",
                            IC_GRAY,
                            "Mostra account di sistema",
                        )
                        .tb()
                        .check(self.users_show_system),
                    );
                }
            }
            Node::Shares => {
                let share = self.selected_share();
                v.push(
                    act(Item, Cmd::ShareOpen, "📂", IC_YELLOW, "Apri cartella")
                        .tb()
                        .on(share.is_some()),
                );
                v.push(
                    act(
                        Item,
                        Cmd::ShareCopyPath,
                        "📋",
                        IC_GRAY,
                        "Copia percorso di rete",
                    )
                    .on(share.is_some_and(|s| s.kind == "Rete Windows (SMB)")),
                );
            }
            Node::Perf => {
                let paused = self.perf.as_ref().is_some_and(perf::Sampler::is_paused);
                v.push(
                    act(
                        Page,
                        Cmd::PerfPause,
                        if paused { "▶" } else { "⏸" },
                        IC_BLUE,
                        if paused {
                            "Riprendi aggiornamento"
                        } else {
                            "Sospendi aggiornamento"
                        },
                    )
                    .tb()
                    .key("Spazio"),
                );
            }
            _ => {}
        }
        v
    }

    /// Title of the "selected item" section in the Azioni pane.
    pub(super) fn selection_title(&self) -> Option<String> {
        match self.node {
            Node::Devices => self.selected_device().map(|d| d.name.clone()),
            Node::Services => self.svc_selected.clone(),
            Node::EventLog(_) => self.selected_event().map(|e| format!("Evento {}", e.time)),
            Node::DiskMgmt => self.selected_volume().map(|v| v.title()),
            Node::Scheduler => self.selected_job().map(|j| j.name.clone()),
            Node::Users => self.user_selected.clone(),
            Node::Groups => self.group_selected.clone(),
            Node::Shares => self.selected_share().map(|s| s.name.clone()),
            _ => None,
        }
    }

    pub(super) fn run(&mut self, ctx: &egui::Context, cmd: Cmd) {
        match cmd {
            Cmd::Refresh => self.refresh(ctx),
            Cmd::Props => self.open_selected_props(ctx),
            Cmd::DevScan => {
                self.reload_devices(ctx);
                self.status = "Ricerca di modifiche hardware…".into();
            }
            Cmd::DevHighlight => {
                self.dev_highlight = !self.dev_highlight;
                self.status = if self.dev_highlight {
                    "Le modifiche hardware verranno evidenziate".into()
                } else {
                    "Evidenziazione delle modifiche disattivata".into()
                };
            }
            Cmd::DevAuto => {
                self.dev_autoscan = !self.dev_autoscan;
                self.status = if self.dev_autoscan {
                    "Rilevamento automatico attivo: l'hardware viene controllato ogni 2 secondi"
                        .into()
                } else {
                    "Rilevamento automatico disattivato: usa F5 per aggiornare".into()
                };
            }
            Cmd::DevGroup(g) => self.dev_group = g,
            Cmd::Svc(a) => {
                if let Some(n) = self.svc_selected.clone() {
                    self.service_action(ctx, a, n);
                }
            }
            Cmd::SvcEvents => {
                if let Some(n) = self.svc_selected.clone() {
                    self.show_events_filtered(ctx, n, false);
                }
            }
            Cmd::SvcExtended => self.svc_extended = !self.svc_extended,
            Cmd::EvOnlyErrors => {
                self.query.levels = [true, true, false, false, false];
                self.reload_events(ctx);
            }
            Cmd::EvClearFilter => {
                let log = self.query.log;
                self.query = Query {
                    log,
                    ..Query::default()
                };
                self.ev_search.clear();
                self.reload_events(ctx);
            }
            Cmd::EvCopy => {
                if let Some(ev) = self.selected_event() {
                    let text = ev
                        .fields
                        .iter()
                        .map(|(k, v)| format!("{k}={v}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    ctx.copy_text(text);
                    self.status = "Dettagli evento copiati negli appunti".into();
                }
            }
            Cmd::EvSameUnit => {
                if let Some(u) = self.selected_event().map(|e| e.unit.clone()) {
                    self.query.unit = u;
                    self.reload_events(ctx);
                }
            }
            Cmd::EvPreview => self.ev_preview = !self.ev_preview,
            Cmd::DiskOpen => {
                if let Some(m) = self
                    .selected_volume()
                    .and_then(|v| v.mountpoints.iter().find(|m| m.starts_with('/')).cloned())
                {
                    self.open_path(&m);
                }
            }
            Cmd::DiskMap => {
                self.disk_show_map = !self.disk_show_map;
                if !self.disk_show_map {
                    self.disk_show_list = true;
                }
            }
            Cmd::DiskList => {
                self.disk_show_list = !self.disk_show_list;
                if !self.disk_show_list {
                    self.disk_show_map = true;
                }
            }
            Cmd::JobRun => {
                if let Some(j) = self.selected_job().cloned() {
                    self.job_action(ctx, Action::Start, &j);
                }
            }
            Cmd::JobEnable(on) => {
                if let Some(j) = self.selected_job().cloned() {
                    self.job_action(ctx, if on { Action::Enable } else { Action::Disable }, &j);
                }
            }
            Cmd::JobEvents => {
                if let Some(j) = self.selected_job() {
                    let unit = j.action.clone();
                    self.show_events_filtered(ctx, unit, false);
                }
            }
            Cmd::UserSettings => {
                if let Err(e) = users::open_settings() {
                    self.error_dialog = Some(("Utenti e gruppi locali".into(), e));
                }
            }
            Cmd::UserShowSystem => self.users_show_system = !self.users_show_system,
            Cmd::ShareOpen => {
                if let Some(p) = self.selected_share().map(|s| s.path.clone()) {
                    self.open_path(&p);
                }
            }
            Cmd::ShareCopyPath => {
                if let Some(s) = self.selected_share() {
                    let host = self.overview.get("Nome computer").unwrap_or("localhost");
                    let path = format!("\\\\{host}\\{}", s.name);
                    self.status = format!("Copiato negli appunti: {path}");
                    ctx.copy_text(path);
                }
            }
            Cmd::PerfPause => {
                if let Some(s) = &self.perf {
                    let paused = s.toggle_pause();
                    self.status = if paused {
                        "Aggiornamento sospeso".into()
                    } else {
                        "Aggiornamento ripreso".into()
                    };
                }
            }
        }
    }

    fn open_path(&mut self, path: &str) {
        match open_with_desktop(path) {
            Ok(()) => self.status = format!("Apertura di {path}…"),
            Err(e) => self.error_dialog = Some(("Apri".into(), e)),
        }
    }
}
