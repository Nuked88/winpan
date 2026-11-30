//! Per-screen commands. Each page lists what it can do once; the toolbar, the
//! "Action"/"View" menus and the "Actions" pane are all built from that list,
//! so the three always agree (as in the Windows MMC).

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Scope {
    /// Applies to the whole page ("Refresh", "Scan for hardware changes").
    Page,
    /// Applies to the selected item ("Start", "Properties").
    Item,
    /// A view option (checkbox or radio in "View").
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
    UserNew,
    UserPassword,
    UserEnable(bool),
    UserDelete,
    GroupNew,
    GroupDelete,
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
        let mut v = vec![act(Page, Cmd::Refresh, "⟳", IC_GREEN, tr!("Refresh")).key("F5")];
        let props = |enabled: bool| {
            act(Item, Cmd::Props, "📝", IC_GRAY, tr!("Properties"))
                .tb()
                .on(enabled)
                .key(tr!("Enter"))
        };
        match self.node {
            Node::Devices => {
                v.push(
                    act(
                        Page,
                        Cmd::DevScan,
                        "🔍",
                        IC_BLUE,
                        tr!("Scan for hardware changes"),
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
                        tr!("Highlight changes"),
                    )
                    .tb()
                    .check(self.dev_highlight),
                );
                v.push(
                    act(View, Cmd::DevAuto, "⏱", IC_TEAL, tr!("Automatic detection"))
                        .tb()
                        .check(self.dev_autoscan),
                );
                v.push(
                    act(
                        View,
                        Cmd::DevGroup(DevGroup::ByType),
                        "🗂",
                        IC_GRAY,
                        tr!("Devices by type"),
                    )
                    .check(self.dev_group == DevGroup::ByType),
                );
                v.push(
                    act(
                        View,
                        Cmd::DevGroup(DevGroup::ByConnection),
                        "🔌",
                        IC_GRAY,
                        tr!("Devices by connection"),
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
                    act(Item, Cmd::Svc(Action::Start), "▶", IC_GREEN, tr!("Start"))
                        .tb()
                        .on(has && !running),
                );
                v.push(
                    act(Item, Cmd::Svc(Action::Stop), "⏹", IC_RED, tr!("Stop"))
                        .tb()
                        .on(has && running),
                );
                v.push(
                    act(
                        Item,
                        Cmd::Svc(Action::Restart),
                        "🔄",
                        IC_BLUE,
                        tr!("Restart"),
                    )
                    .tb()
                    .on(has && running),
                );
                v.push(
                    act(
                        Item,
                        Cmd::Svc(Action::Enable),
                        "⏩",
                        IC_GREEN,
                        tr!("Start automatically"),
                    )
                    .on(has && !enabled),
                );
                v.push(
                    act(
                        Item,
                        Cmd::Svc(Action::Disable),
                        "🚫",
                        IC_GRAY,
                        tr!("Disable automatic start"),
                    )
                    .on(has && enabled),
                );
                v.push(
                    act(Item, Cmd::SvcEvents, "📋", IC_ORANGE, tr!("View events"))
                        .on(svc.is_some()),
                );
                v.push(
                    act(View, Cmd::SvcExtended, "🗔", IC_GRAY, tr!("Extended view"))
                        .check(self.svc_extended),
                );
            }
            Node::EventLog(_) => {
                let ev = self.selected_event();
                v.push(
                    act(
                        Page,
                        Cmd::EvOnlyErrors,
                        "❌",
                        IC_RED,
                        tr!("Show errors only"),
                    )
                    .tb(),
                );
                v.push(act(Page, Cmd::EvClearFilter, "✖", IC_GRAY, tr!("Clear filter")).tb());
                v.push(props(ev.is_some()));
                v.push(
                    act(Item, Cmd::EvCopy, "📋", IC_GRAY, tr!("Copy details"))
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
                        tr!("Only events of this unit"),
                    )
                    .on(ev.is_some_and(|e| !e.unit.is_empty())),
                );
                v.push(
                    act(View, Cmd::EvPreview, "🗖", IC_GRAY, tr!("Preview pane"))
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
                        tr!("Open in the file manager"),
                    )
                    .tb()
                    .on(mounted),
                );
                v.push(
                    act(View, Cmd::DiskList, "☰", IC_GRAY, tr!("Volume list"))
                        .tb()
                        .check(self.disk_show_list),
                );
                v.push(
                    act(View, Cmd::DiskMap, "▦", IC_PURPLE, tr!("Disk map"))
                        .tb()
                        .check(self.disk_show_map),
                );
            }
            Node::Scheduler => {
                let job = self.selected_job();
                let timer = job.is_some_and(|j| j.kind != sched::Kind::Cron);
                let busy = self.svc_action.busy();
                v.push(
                    act(Item, Cmd::JobRun, "▶", IC_GREEN, tr!("Run now"))
                        .tb()
                        .on(timer && !busy),
                );
                v.push(
                    act(Item, Cmd::JobEnable(true), "✔", IC_GREEN, tr!("Enable"))
                        .tb()
                        .on(timer && !busy && job.is_some_and(|j| !j.enabled)),
                );
                v.push(
                    act(Item, Cmd::JobEnable(false), "🚫", IC_GRAY, tr!("Disable"))
                        .tb()
                        .on(timer && !busy && job.is_some_and(|j| j.enabled)),
                );
                v.push(
                    act(
                        Item,
                        Cmd::JobEvents,
                        "📋",
                        IC_ORANGE,
                        tr!("View history (events)"),
                    )
                    .on(timer),
                );
            }
            Node::Users | Node::Groups | Node::LocalUsers => {
                let free = !self.acct_task.busy() && self.accounts.is_some();
                if self.node != Node::Groups {
                    v.push(
                        act(Page, Cmd::UserNew, "👤", IC_GREEN, tr!("New user…"))
                            .tb()
                            .on(free),
                    );
                }
                if self.node != Node::Users {
                    v.push(
                        act(Page, Cmd::GroupNew, "👥", IC_TEAL, tr!("New group…"))
                            .tb()
                            .on(free),
                    );
                }
                if self.node == Node::Users {
                    let u = self.selected_user();
                    let editable = u.is_some_and(|u| !u.system) && free;
                    let changeable = editable && u.is_some_and(|u| !u.protected());
                    v.push(props(u.is_some()));
                    v.push(
                        act(
                            Item,
                            Cmd::UserPassword,
                            "🔑",
                            IC_YELLOW,
                            tr!("Set password…"),
                        )
                        .tb()
                        .on(editable),
                    );
                    if u.is_some_and(|u| u.disabled) {
                        v.push(
                            act(
                                Item,
                                Cmd::UserEnable(true),
                                "✔",
                                IC_GREEN,
                                tr!("Enable account"),
                            )
                            .on(changeable),
                        );
                    } else {
                        v.push(
                            act(
                                Item,
                                Cmd::UserEnable(false),
                                "🚫",
                                IC_GRAY,
                                tr!("Disable account"),
                            )
                            .on(changeable),
                        );
                    }
                    v.push(
                        act(Item, Cmd::UserDelete, "✖", IC_RED, tr!("Delete…"))
                            .tb()
                            .on(changeable),
                    );
                }
                if self.node == Node::Groups {
                    let g = self.selected_group();
                    v.push(props(g.is_some()));
                    let deletable = free
                        && g.is_some_and(|g| {
                            !g.system
                                && !self
                                    .accounts
                                    .as_ref()
                                    .is_some_and(|a| a.is_primary_group(&g.name))
                        });
                    v.push(
                        act(Item, Cmd::GroupDelete, "✖", IC_RED, tr!("Delete…"))
                            .tb()
                            .on(deletable),
                    );
                }
                v.push(act(
                    Page,
                    Cmd::UserSettings,
                    "⚙",
                    IC_BLUE,
                    tr!("Open account settings"),
                ));
                if self.node != Node::LocalUsers {
                    v.push(
                        act(
                            View,
                            Cmd::UserShowSystem,
                            "🛠",
                            IC_GRAY,
                            tr!("Show system accounts"),
                        )
                        .tb()
                        .check(self.users_show_system),
                    );
                }
            }
            Node::Shares => {
                let share = self.selected_share();
                v.push(
                    act(Item, Cmd::ShareOpen, "📂", IC_YELLOW, tr!("Open folder"))
                        .tb()
                        .on(share.is_some()),
                );
                v.push(
                    act(
                        Item,
                        Cmd::ShareCopyPath,
                        "📋",
                        IC_GRAY,
                        tr!("Copy network path"),
                    )
                    .on(share.is_some_and(|s| s.kind == tr!("Windows network (SMB)"))),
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
                            tr!("Resume updating")
                        } else {
                            tr!("Pause updating")
                        },
                    )
                    .tb()
                    .key(tr!("Space")),
                );
            }
            _ => {}
        }
        v
    }

    /// Title of the "selected item" section in the Actions pane.
    pub(super) fn selection_title(&self) -> Option<String> {
        match self.node {
            Node::Devices => self.selected_device().map(|d| d.name.clone()),
            Node::Services => self.svc_selected.clone(),
            Node::EventLog(_) => self.selected_event().map(|e| tr!("Event {}", e.time)),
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
                self.status = tr!("Scanning for hardware changes…").into();
            }
            Cmd::DevHighlight => {
                self.dev_highlight = !self.dev_highlight;
                self.status = if self.dev_highlight {
                    tr!("Hardware changes will be highlighted").into()
                } else {
                    tr!("Change highlighting turned off").into()
                };
            }
            Cmd::DevAuto => {
                self.dev_autoscan = !self.dev_autoscan;
                self.status = if self.dev_autoscan {
                    tr!("Automatic detection on: hardware is checked every 2 seconds").into()
                } else {
                    tr!("Automatic detection off: press F5 to refresh").into()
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
                    self.status = tr!("Event details copied to the clipboard").into();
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
                    self.error_dialog = Some((tr!("Local Users and Groups").into(), e));
                }
            }
            Cmd::UserShowSystem => self.users_show_system = !self.users_show_system,
            Cmd::UserNew => {
                self.acct_dialog = Some(AcctDialog::NewUser {
                    name: String::new(),
                    full_name: String::new(),
                    pw: String::new(),
                    pw2: String::new(),
                    admin: false,
                })
            }
            Cmd::UserPassword => {
                if let Some(u) = self.selected_user().filter(|u| !u.system) {
                    self.acct_dialog = Some(AcctDialog::Password {
                        user: u.name.clone(),
                        pw: String::new(),
                        pw2: String::new(),
                    });
                }
            }
            Cmd::UserEnable(on) => self.user_set_enabled(ctx, on),
            Cmd::UserDelete => {
                if let Some(u) = self.selected_user().filter(|u| !u.system && !u.protected()) {
                    self.acct_dialog = Some(AcctDialog::DeleteUser {
                        user: u.name.clone(),
                        home: u.home.clone(),
                        remove_home: false,
                    });
                }
            }
            Cmd::GroupNew => {
                self.acct_dialog = Some(AcctDialog::NewGroup {
                    name: String::new(),
                })
            }
            Cmd::GroupDelete => {
                if let Some(g) = self.selected_group().filter(|g| !g.system) {
                    self.acct_dialog = Some(AcctDialog::DeleteGroup {
                        name: g.name.clone(),
                    });
                }
            }
            Cmd::ShareOpen => {
                if let Some(p) = self.selected_share().map(|s| s.path.clone()) {
                    self.open_path(&p);
                }
            }
            Cmd::ShareCopyPath => {
                if let Some(s) = self.selected_share() {
                    let host = self
                        .overview
                        .get(tr!("Computer name"))
                        .unwrap_or("localhost");
                    let path = format!("\\\\{host}\\{}", s.name);
                    self.status = tr!("Copied to the clipboard: {}", path);
                    ctx.copy_text(path);
                }
            }
            Cmd::PerfPause => {
                if let Some(s) = &self.perf {
                    let paused = s.toggle_pause();
                    self.status = if paused {
                        tr!("Updating paused").into()
                    } else {
                        tr!("Updating resumed").into()
                    };
                }
            }
        }
    }

    fn open_path(&mut self, path: &str) {
        match open_with_desktop(path) {
            Ok(()) => self.status = tr!("Opening {}…", path),
            Err(e) => self.error_dialog = Some((tr!("Open").into(), e)),
        }
    }
}
