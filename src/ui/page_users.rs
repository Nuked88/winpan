//! "Local Users and Groups": accounts from /etc/passwd and /etc/group. Changes go
//! through `users::apply`, which asks for the administrator password once per change.

use super::*;
use crate::users::{Group, Op, User, valid_full_name, valid_name};

/// Open "Properties" window of a user, with the changes not yet applied.
pub(in crate::ui) struct UserProps {
    name: String,
    tab: usize,
    pub(in crate::ui) draft: Option<UserDraft>,
}

pub(in crate::ui) struct UserDraft {
    full_name: String,
    enabled: bool,
    groups: Vec<String>,
    pick: String,
}

impl UserProps {
    pub(in crate::ui) fn new(name: String) -> Self {
        Self {
            name,
            tab: 0,
            draft: None,
        }
    }
}

/// Open "Properties" window of a group.
pub(in crate::ui) struct GroupProps {
    name: String,
    pub(in crate::ui) draft: Option<Vec<String>>,
    pick: String,
}

impl GroupProps {
    pub(in crate::ui) fn new(name: String) -> Self {
        Self {
            name,
            draft: None,
            pick: String::new(),
        }
    }
}

/// The small dialogs of this snap-in.
pub(in crate::ui) enum AcctDialog {
    NewUser {
        name: String,
        full_name: String,
        pw: String,
        pw2: String,
        admin: bool,
    },
    Password {
        user: String,
        pw: String,
        pw2: String,
    },
    DeleteUser {
        user: String,
        home: String,
        remove_home: bool,
    },
    NewGroup {
        name: String,
    },
    DeleteGroup {
        name: String,
    },
}

/// What is wrong with a new password, if anything.
fn password_problem(pw: &str, pw2: &str) -> Option<&'static str> {
    if pw.is_empty() {
        Some(tr!("Type a password."))
    } else if pw.contains([':', '\n']) {
        Some(tr!("The password cannot contain ':' or line breaks."))
    } else if pw != pw2 {
        Some(tr!("The passwords do not match."))
    } else {
        None
    }
}

/// What is wrong with a new user or group name, if anything.
fn name_problem(name: &str, taken: bool) -> Option<&'static str> {
    if name.is_empty() {
        Some(tr!("Type a name."))
    } else if !valid_name(name) {
        Some(tr!(
            "Use lowercase letters, digits, '-' and '_' only, starting with a letter (max 32)."
        ))
    } else if taken {
        Some(tr!("That name is already in use."))
    } else {
        None
    }
}

fn problem_label(ui: &mut Ui, problem: Option<&str>) {
    if let Some(t) = problem {
        ui.label(RichText::new(format!("⚠ {t}")).color(pal(ui).warn));
    }
}

/// OK / Cancel row at the bottom right of a dialog. Returns (ok, cancel).
fn ok_cancel(ui: &mut Ui, ok_text: &str, ok_enabled: bool) -> (bool, bool) {
    let mut ok = false;
    let mut cancel = false;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
        if ui.button(tr!("Cancel")).clicked() {
            cancel = true;
        }
        if ui
            .add_enabled(ok_enabled, egui::Button::new(ok_text))
            .clicked()
        {
            ok = true;
        }
    });
    (ok, cancel)
}

/// Puts the cursor in the first box of a dialog when it opens.
fn focus_if_nothing_is(ui: &Ui, r: &egui::Response) {
    let key = egui::Id::unique("acct_dialog_focused");
    if !ui.ctx().data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
        r.request_focus();
        ui.ctx().data_mut(|d| d.insert_temp(key, true));
    }
}

fn password_fields(ui: &mut Ui, pw: &mut String, pw2: &mut String, focus: bool) {
    ui.label(tr!("Password:"));
    let r = ui.add(
        egui::TextEdit::singleline(pw)
            .password(true)
            .desired_width(240.0),
    );
    if focus {
        focus_if_nothing_is(ui, &r);
    }
    ui.end_row();
    ui.label(tr!("Confirm password:"));
    ui.add(
        egui::TextEdit::singleline(pw2)
            .password(true)
            .desired_width(240.0),
    );
    ui.end_row();
}

impl WinPanApp {
    fn admin_banner(&mut self, ui: &mut Ui) {
        if self.acct_task.busy() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr!(
                    "Applying the changes… (the system may ask for the administrator password)"
                ));
            });
        } else {
            info_banner(
                ui,
                "🔒",
                tr!(
                    "Changes need the administrator password: the system asks for it when you apply them."
                ),
            );
        }
        ui.add_space(6.0);
    }

    /// Runs account changes in the background; the result arrives in `poll_tasks`.
    pub(super) fn apply_accounts(&mut self, ctx: &egui::Context, ops: Vec<Op>, done: String) {
        if ops.is_empty() {
            return;
        }
        self.status = tr!("Applying the changes…").into();
        self.acct_task = Task::spawn(ctx, move || {
            users::apply(&ops)?;
            Ok(done)
        });
    }

    /// Event Viewer button: adds the current user to systemd-journal. `sg` makes it work
    /// right away, without signing out (see `events::has_full_access`).
    pub(super) fn grant_journal_access(&mut self, ctx: &egui::Context) {
        let Some(me) = users::current_user_name() else {
            self.error_dialog = Some((
                tr!("Event Viewer").into(),
                tr!("Cannot find the name of your account.").into(),
            ));
            return;
        };
        self.journal_pending = true;
        self.apply_accounts(
            ctx,
            vec![Op::AddToGroup {
                user: me,
                group: events::JOURNAL_GROUP.into(),
            }],
            tr!("You can now see all the events.").into(),
        );
    }

    pub(super) fn selected_user(&self) -> Option<&User> {
        let n = self.user_selected.as_ref()?;
        self.accounts.as_ref()?.users.iter().find(|u| &u.name == n)
    }

    pub(super) fn selected_group(&self) -> Option<&Group> {
        let n = self.group_selected.as_ref()?;
        self.accounts.as_ref()?.groups.iter().find(|g| &g.name == n)
    }

    pub(super) fn user_set_enabled(&mut self, ctx: &egui::Context, enabled: bool) {
        let Some(u) = self.selected_user() else {
            return;
        };
        let name = u.name.clone();
        let done = if enabled {
            tr!("Account {} enabled.", name)
        } else {
            tr!("Account {} disabled.", name)
        };
        self.apply_accounts(ctx, vec![Op::SetEnabled { name, enabled }], done);
    }

    pub(super) fn page_users(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let Some(acc) = &self.accounts else {
            ui.spinner();
            return;
        };
        let show_system = self.users_show_system;
        let users: Vec<User> = acc
            .users
            .iter()
            .filter(|u| show_system || !u.system)
            .cloned()
            .collect();
        let hidden = acc.users.len() - users.len();
        let mut sub = plural(users.len(), tr!("account"), tr!("accounts"));
        if hidden > 0 {
            sub.push_str(&tr!(
                " · {} hidden",
                plural(hidden, tr!("system account"), tr!("system accounts"))
            ));
        }
        page_header(ui, "👤", IC_BLUE, tr!("Users"), &sub);
        if let Some(e) = self.accounts_error.clone() {
            error_box(ui, tr!("Cannot read the accounts"), &e);
            return;
        }
        self.admin_banner(ui);

        let groups_text: Vec<String> = users.iter().map(|u| u.groups.join(", ")).collect();
        let widths = [
            col_width(
                ui,
                tr!("Name"),
                users.iter().map(|u| u.name.as_str()),
                22.0,
                240.0,
            ),
            col_width(
                ui,
                tr!("Full name"),
                users.iter().map(|u| u.full_name.as_str()),
                0.0,
                240.0,
            ),
            col_width(
                ui,
                tr!("Account type"),
                users.iter().map(User::account_type),
                0.0,
                260.0,
            ) + if users.iter().any(|u| u.disabled) {
                80.0
            } else {
                0.0
            },
        ];
        let sel = self.user_selected.clone();
        let mut clicked = None;
        let mut props = None;
        let mut run = None;
        content_frame(ui).show(ui, |ui| {
            let widths = fit_widths(ui, widths, 100.0);
            let [w_name, w_full, w_type] = widths;
            sized_table(ui, "users", &widths)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w_name).at_least(80.0).clip(true))
                .column(Column::initial(w_full).at_least(60.0).clip(true))
                .column(Column::initial(w_type).at_least(80.0).clip(true))
                .column(Column::remainder().at_least(100.0).clip(true))
                .header(ROW_H, |mut h| {
                    for t in [
                        tr!("Name"),
                        tr!("Full name"),
                        tr!("Account type"),
                        tr!("Member of"),
                    ] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_H, users.len(), |mut row| {
                        let i = row.index();
                        let u = &users[i];
                        row.set_selected(sel.as_deref() == Some(u.name.as_str()));
                        row.col(|ui| {
                            let color = if u.system || u.disabled {
                                IC_GRAY
                            } else if u.is_admin {
                                IC_ORANGE
                            } else {
                                IC_BLUE
                            };
                            let icon = if u.disabled { "🚫" } else { "👤" };
                            icon_label(
                                ui,
                                RichText::new(icon).color(color),
                                RichText::new(&u.name),
                            );
                        });
                        row.col(|ui| {
                            ui.label(&u.full_name);
                        });
                        row.col(|ui| {
                            let mut t = RichText::new(u.account_type());
                            if u.system {
                                t = t.color(p.text_muted);
                            }
                            ui.label(t);
                            if u.disabled {
                                ui.label(RichText::new(tr!("(disabled)")).color(p.warn));
                            }
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&groups_text[i]).color(p.text_muted))
                                .on_hover_text(&groups_text[i]);
                        });
                        let r = row.response();
                        if r.clicked() {
                            clicked = Some(u.name.clone());
                        }
                        if r.double_clicked() {
                            props = Some(u.name.clone());
                        }
                        r.context_menu(|ui| {
                            clicked = Some(u.name.clone());
                            let editable = !u.system;
                            if ui.button(tr!("🔑  Set password…")).clicked() {
                                run = Some(Cmd::UserPassword);
                                ui.close();
                            }
                            let (label, enable) = if u.disabled {
                                (tr!("✔  Enable account"), true)
                            } else {
                                (tr!("🚫  Disable account"), false)
                            };
                            if ui
                                .add_enabled(editable && !u.protected(), egui::Button::new(label))
                                .clicked()
                            {
                                run = Some(Cmd::UserEnable(enable));
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    editable && !u.protected(),
                                    egui::Button::new(tr!("✖  Delete…")),
                                )
                                .clicked()
                            {
                                run = Some(Cmd::UserDelete);
                                ui.close();
                            }
                            ui.separator();
                            if ui.button(tr!("📝  Properties")).clicked() {
                                props = Some(u.name.clone());
                                ui.close();
                            }
                        });
                    });
                });
        });
        if let Some(c) = clicked {
            self.user_selected = Some(c);
        }
        if let Some(n) = props {
            self.user_selected = Some(n.clone());
            self.user_props = Some(UserProps::new(n));
        }
        if let Some(c) = run {
            let ctx = ui.ctx().clone();
            self.run(&ctx, c);
        }
    }

    pub(super) fn page_groups(&mut self, ui: &mut Ui) {
        let Some(acc) = &self.accounts else {
            ui.spinner();
            return;
        };
        let show_system = self.users_show_system;
        // Without system accounts, show the groups that matter to people:
        // non-system groups and system groups with members (sudo, docker, …).
        let groups: Vec<Group> = acc
            .groups
            .iter()
            .filter(|g| show_system || !g.system || !g.members.is_empty())
            .cloned()
            .collect();
        let mut sub = plural(groups.len(), tr!("group"), tr!("groups"));
        let hidden = acc.groups.len() - groups.len();
        if hidden > 0 {
            sub.push_str(&tr!(
                " · {} hidden",
                plural(
                    hidden,
                    tr!("empty system group"),
                    tr!("empty system groups")
                )
            ));
        }
        page_header(ui, "👥", IC_TEAL, tr!("Groups"), &sub);
        if let Some(e) = self.accounts_error.clone() {
            error_box(ui, tr!("Cannot read the groups"), &e);
            return;
        }
        self.admin_banner(ui);

        let members: Vec<String> = groups.iter().map(|g| g.members.join(", ")).collect();
        let widths = [
            col_width(
                ui,
                tr!("Name"),
                groups.iter().map(|g| g.name.as_str()),
                22.0,
                240.0,
            ),
            col_width(
                ui,
                tr!("Members"),
                members.iter().map(String::as_str),
                0.0,
                300.0,
            ),
        ];
        let sel = self.group_selected.clone();
        let mut clicked = None;
        let mut props = None;
        let mut run = None;
        content_frame(ui).show(ui, |ui| {
            let widths = fit_widths(ui, widths, 140.0);
            let [w_name, w_members] = widths;
            sized_table(ui, "groups", &widths)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w_name).at_least(80.0).clip(true))
                .column(
                    Column::remainder()
                        .at_least(100.0)
                        .clip(true)
                        .resizable(false),
                )
                .column(Column::initial(w_members).at_least(60.0).clip(true))
                .header(ROW_H, |mut h| {
                    for t in [tr!("Name"), tr!("Description"), tr!("Members")] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_H, groups.len(), |mut row| {
                        let i = row.index();
                        let g = &groups[i];
                        row.set_selected(sel.as_deref() == Some(g.name.as_str()));
                        row.col(|ui| {
                            icon_label(
                                ui,
                                RichText::new("👥").color(if g.system { IC_GRAY } else { IC_TEAL }),
                                RichText::new(&g.name),
                            );
                        });
                        row.col(|ui| {
                            ui.label(g.description());
                        });
                        row.col(|ui| {
                            ui.label(&members[i]).on_hover_text(&members[i]);
                        });
                        let r = row.response();
                        if r.clicked() {
                            clicked = Some(g.name.clone());
                        }
                        if r.double_clicked() {
                            props = Some(g.name.clone());
                        }
                        r.context_menu(|ui| {
                            clicked = Some(g.name.clone());
                            if ui.button(tr!("➕  Add members…")).clicked() {
                                props = Some(g.name.clone());
                                ui.close();
                            }
                            if ui
                                .add_enabled(!g.system, egui::Button::new(tr!("✖  Delete…")))
                                .clicked()
                            {
                                run = Some(Cmd::GroupDelete);
                                ui.close();
                            }
                            ui.separator();
                            if ui.button(tr!("📝  Properties")).clicked() {
                                props = Some(g.name.clone());
                                ui.close();
                            }
                        });
                    });
                });
        });
        if let Some(c) = clicked {
            self.group_selected = Some(c);
        }
        if let Some(n) = props {
            self.group_selected = Some(n.clone());
            self.group_props = Some(GroupProps::new(n));
        }
        if let Some(c) = run {
            let ctx = ui.ctx().clone();
            self.run(&ctx, c);
        }
    }

    pub(super) fn user_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.user_props.take() else {
            return;
        };
        let Some(acc) = self.accounts.as_ref() else {
            return;
        };
        let Some(u) = acc.users.iter().find(|u| u.name == st.name).cloned() else {
            return;
        };
        let groups: Vec<Group> = acc.groups.clone();
        let admin_group = acc.admin_group().map(str::to_string);
        let is_admin_group = |g: &str| matches!(g, "sudo" | "wheel" | "admin");
        let draft = st.draft.get_or_insert_with(|| UserDraft {
            full_name: u.full_name.clone(),
            enabled: !u.disabled,
            groups: u.groups.clone(),
            pick: String::new(),
        });
        let busy = self.acct_task.busy();
        let editable = !u.system && !busy;
        let mut open = true;
        let mut close = false;
        let mut apply = false;
        let mut settings = false;
        let mut password = false;
        egui::Window::new(tr!("Properties - {}", u.name))
            .id(egui::Id::unique("user_props"))
            .default_pos([340.0, 110.0])
            .default_width(460.0)
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                let p = pal(ui);
                tabs(ui, &mut st.tab, &[tr!("General"), tr!("Member of")]);
                ui.add_space(6.0);
                let k = |t: &str| RichText::new(t).color(p.text_muted);
                if st.tab == 0 {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("👤").size(30.0).color(IC_BLUE));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&u.name).strong().size(15.0));
                            ui.label(RichText::new(u.account_type()).color(p.text_muted));
                        });
                    });
                    ui.add_space(8.0);
                    egui::Grid::new("user_gen")
                        .num_columns(2)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(k(tr!("Full name:")));
                            ui.add_enabled(
                                editable,
                                egui::TextEdit::singleline(&mut draft.full_name)
                                    .desired_width(260.0),
                            );
                            ui.end_row();
                            ui.label(k(tr!("Home folder:")));
                            ui.add(
                                egui::Label::new(RichText::new(&u.home).monospace())
                                    .selectable(true),
                            );
                            ui.end_row();
                            ui.label(k(tr!("Shell:")));
                            ui.label(RichText::new(&u.shell).monospace());
                            ui.end_row();
                            ui.label(k(tr!("User ID (UID):")));
                            ui.label(u.uid.to_string());
                            ui.end_row();
                            ui.label(k(tr!("Primary group:")));
                            ui.label(&u.primary_group);
                            ui.end_row();
                        });
                    ui.add_space(8.0);
                    // Administrator = member of sudo/wheel; root and yourself stay administrators.
                    let mut admin = u.uid == 0 || draft.groups.iter().any(|g| is_admin_group(g));
                    let can_demote = !(u.protected() && u.is_admin);
                    let r = ui
                        .add_enabled(
                            editable && admin_group.is_some() && u.uid != 0 && (can_demote || !admin),
                            egui::Checkbox::new(&mut admin, tr!("Administrator (can change the system)")),
                        )
                        .on_disabled_hover_text(tr!(
                            "root and the account you are using cannot lose administrator rights."
                        ));
                    if r.changed() {
                        if admin {
                            if let Some(g) = &admin_group {
                                draft.groups.push(g.clone());
                            }
                        } else {
                            draft.groups.retain(|g| !is_admin_group(g));
                        }
                    }
                    let mut disabled = !draft.enabled;
                    ui.add_enabled(
                        editable && !u.protected(),
                        egui::Checkbox::new(&mut disabled, tr!("Account is disabled (cannot sign in)")),
                    )
                    .on_disabled_hover_text(tr!(
                        "root and the account you are using cannot be disabled."
                    ));
                    draft.enabled = !disabled;
                    ui.add_space(4.0);
                    if ui
                        .add_enabled(!u.system && !busy, egui::Button::new(tr!("🔑  Set password…")))
                        .clicked()
                    {
                        password = true;
                    }
                    if u.system {
                        ui.add_space(6.0);
                        info_banner(
                            ui,
                            "ℹ",
                            tr!("System account: used by services, not by people. It should not be changed."),
                        );
                    }
                } else {
                    ui.label(tr!("Member of:"));
                    let mut remove = None;
                    egui::Frame::new()
                        .fill(p.content)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                for gname in &draft.groups {
                                    let desc = groups
                                        .iter()
                                        .find(|g| &g.name == gname)
                                        .map(Group::description)
                                        .unwrap_or("");
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("👥").color(IC_TEAL));
                                        ui.label(RichText::new(gname).strong());
                                        if !desc.is_empty() {
                                            ui.label(RichText::new(format!("— {desc}")).color(p.text_muted));
                                        }
                                        let primary = *gname == u.primary_group;
                                        let locked = u.protected() && is_admin_group(gname);
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let r = ui
                                                .add_enabled(
                                                    editable && !primary && !locked,
                                                    egui::Button::new("✖").small(),
                                                )
                                                .on_hover_text(tr!("Remove from this group"));
                                            let r = if primary {
                                                r.on_disabled_hover_text(tr!("Primary group: it cannot be removed."))
                                            } else {
                                                r
                                            };
                                            if r.clicked() {
                                                remove = Some(gname.clone());
                                            }
                                        });
                                    });
                                }
                            });
                        });
                    if let Some(g) = remove {
                        draft.groups.retain(|x| *x != g);
                    }
                    ui.add_space(4.0);
                    let candidates: Vec<&Group> = groups
                        .iter()
                        .filter(|g| !draft.groups.contains(&g.name))
                        .collect();
                    ui.add_enabled_ui(editable, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(tr!("Add to group:"));
                            egui::ComboBox::from_id_salt("user_add_group")
                                .width(170.0)
                                .selected_text(if draft.pick.is_empty() {
                                    tr!("(choose)")
                                } else {
                                    draft.pick.as_str()
                                })
                                .show_ui(ui, |ui| {
                                    for g in &candidates {
                                        let d = g.description();
                                        let r = ui.selectable_value(
                                            &mut draft.pick,
                                            g.name.clone(),
                                            &g.name,
                                        );
                                        if !d.is_empty() {
                                            r.on_hover_text(d);
                                        }
                                    }
                                });
                            if ui
                                .add_enabled(!draft.pick.is_empty(), egui::Button::new(tr!("➕  Add")))
                                .clicked()
                            {
                                draft.groups.push(std::mem::take(&mut draft.pick));
                            }
                        });
                    });
                    ui.label(
                        RichText::new(tr!("New groups take effect the next time the user signs in."))
                            .small()
                            .color(p.text_muted),
                    );
                }
                ui.add_space(8.0);
                let name_ok = valid_full_name(&draft.full_name);
                if !name_ok {
                    problem_label(ui, Some(tr!("The full name cannot contain ':', ',', '=' or line breaks.")));
                }
                ui.horizontal(|ui| {
                    if ui.button(tr!("⚙  Account settings…")).clicked() {
                        settings = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if ui
                            .add_enabled(editable && name_ok, egui::Button::new(tr!("Apply")))
                            .clicked()
                        {
                            apply = true;
                        }
                        if ui.button(tr!("Cancel")).clicked() {
                            close = true;
                        }
                        if ui
                            .add_enabled(!busy && name_ok, egui::Button::new("   OK   "))
                            .clicked()
                        {
                            apply = editable;
                            close = true;
                        }
                    });
                });
            });
        if apply {
            let d = st.draft.as_ref().expect("draft was just set");
            let mut ops = vec![];
            let name = u.name.clone();
            if d.full_name.trim() != u.full_name {
                ops.push(Op::SetFullName {
                    name: name.clone(),
                    full_name: d.full_name.trim().to_string(),
                });
            }
            if d.enabled == u.disabled {
                ops.push(Op::SetEnabled {
                    name: name.clone(),
                    enabled: d.enabled,
                });
            }
            for g in &d.groups {
                if !u.groups.contains(g) {
                    ops.push(Op::AddToGroup {
                        user: name.clone(),
                        group: g.clone(),
                    });
                }
            }
            for g in &u.groups {
                if !d.groups.contains(g) && *g != u.primary_group {
                    ops.push(Op::RemoveFromGroup {
                        user: name.clone(),
                        group: g.clone(),
                    });
                }
            }
            self.apply_accounts(ctx, ops, tr!("Account {} updated.", name));
        }
        if open && !close {
            self.user_props = Some(st);
        }
        if password {
            self.acct_dialog = Some(AcctDialog::Password {
                user: u.name.clone(),
                pw: String::new(),
                pw2: String::new(),
            });
        }
        if settings {
            self.run(ctx, Cmd::UserSettings);
        }
    }

    pub(super) fn group_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.group_props.take() else {
            return;
        };
        let Some(acc) = self.accounts.as_ref() else {
            return;
        };
        let Some(g) = acc.groups.iter().find(|g| g.name == st.name).cloned() else {
            return;
        };
        let primary_of: Vec<String> = acc
            .users
            .iter()
            .filter(|u| u.primary_group == g.name)
            .map(|u| u.name.clone())
            .collect();
        let me_admin_locked: Vec<String> = acc
            .users
            .iter()
            .filter(|u| u.protected() && matches!(g.name.as_str(), "sudo" | "wheel" | "admin"))
            .map(|u| u.name.clone())
            .collect();
        let candidates: Vec<String> = acc
            .users
            .iter()
            .filter(|u| !u.system || u.uid == 0)
            .map(|u| u.name.clone())
            .collect();
        let busy = self.acct_task.busy();
        let members = st.draft.get_or_insert_with(|| g.members.clone());
        let mut open = true;
        let mut close = false;
        let mut apply = false;
        egui::Window::new(tr!("Properties - {}", g.name))
            .id(egui::Id::unique("group_props"))
            .default_pos([340.0, 110.0])
            .default_width(420.0)
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                let p = pal(ui);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("👥").size(30.0).color(IC_TEAL));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&g.name).strong().size(15.0));
                        ui.label(RichText::new(format!("GID {}", g.gid)).color(p.text_muted));
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new(tr!("Description:")).color(p.text_muted));
                ui.label(if g.description().is_empty() {
                    "—"
                } else {
                    g.description()
                });
                ui.add_space(8.0);
                ui.label(tr!("Members:"));
                let mut remove = None;
                egui::Frame::new()
                    .fill(p.content)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                            if members.is_empty() {
                                ui.label(RichText::new(tr!("(none)")).color(p.text_muted));
                            }
                            for m in members.iter() {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("👤").color(IC_BLUE));
                                    ui.label(m);
                                    let primary = primary_of.contains(m);
                                    let locked = me_admin_locked.contains(m);
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let r = ui
                                            .add_enabled(
                                                !busy && !primary && !locked,
                                                egui::Button::new("✖").small(),
                                            )
                                            .on_hover_text(tr!("Remove from this group"));
                                        let r = if primary {
                                            r.on_disabled_hover_text(tr!(
                                                "This is the user's primary group: it cannot be removed."
                                            ))
                                        } else {
                                            r.on_disabled_hover_text(tr!(
                                                "root and the account you are using cannot lose administrator rights."
                                            ))
                                        };
                                        if r.clicked() {
                                            remove = Some(m.clone());
                                        }
                                    });
                                });
                            }
                        });
                    });
                if let Some(m) = remove {
                    members.retain(|x| *x != m);
                }
                ui.add_space(4.0);
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(tr!("Add user:"));
                        egui::ComboBox::from_id_salt("group_add_user")
                            .width(170.0)
                            .selected_text(if st.pick.is_empty() {
                                tr!("(choose)")
                            } else {
                                st.pick.as_str()
                            })
                            .show_ui(ui, |ui| {
                                for c in candidates.iter().filter(|c| !members.contains(c)) {
                                    ui.selectable_value(&mut st.pick, c.clone(), c);
                                }
                            });
                        if ui
                            .add_enabled(!st.pick.is_empty(), egui::Button::new(tr!("➕  Add")))
                            .clicked()
                        {
                            members.push(std::mem::take(&mut st.pick));
                        }
                    });
                });
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.add_enabled(!busy, egui::Button::new(tr!("Apply"))).clicked() {
                        apply = true;
                    }
                    if ui.button(tr!("Cancel")).clicked() {
                        close = true;
                    }
                    if ui.add_enabled(!busy, egui::Button::new("   OK   ")).clicked() {
                        apply = true;
                        close = true;
                    }
                });
            });
        if apply {
            let new = st.draft.as_ref().expect("draft was just set");
            let mut ops = vec![];
            for m in new {
                if !g.members.contains(m) {
                    ops.push(Op::AddToGroup {
                        user: m.clone(),
                        group: g.name.clone(),
                    });
                }
            }
            for m in &g.members {
                if !new.contains(m) && !primary_of.contains(m) {
                    ops.push(Op::RemoveFromGroup {
                        user: m.clone(),
                        group: g.name.clone(),
                    });
                }
            }
            self.apply_accounts(ctx, ops, tr!("Group {} updated.", g.name));
        }
        if open && !close {
            self.group_props = Some(st);
        }
    }

    /// New user, password, delete and new group dialogs.
    pub(super) fn account_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.acct_dialog.take() else {
            return;
        };
        let (user_names, group_names, admin_group): (Vec<String>, Vec<String>, Option<String>) =
            match &self.accounts {
                Some(a) => (
                    a.users.iter().map(|u| u.name.clone()).collect(),
                    a.groups.iter().map(|g| g.name.clone()).collect(),
                    a.admin_group().map(str::to_string),
                ),
                None => (vec![], vec![], None),
            };
        let title = match &dlg {
            AcctDialog::NewUser { .. } => tr!("New User").to_string(),
            AcctDialog::Password { user, .. } => tr!("Set Password for {}", user),
            AcctDialog::DeleteUser { .. } => tr!("Delete User").to_string(),
            AcctDialog::NewGroup { .. } => tr!("New Group").to_string(),
            AcctDialog::DeleteGroup { .. } => tr!("Delete Group").to_string(),
        };
        let mut open = true;
        let mut ok = false;
        let mut cancel = false;
        egui::Window::new(title)
            .id(egui::Id::unique("acct_dialog"))
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .open(&mut open)
            .show(ctx, |ui| {
                let p = pal(ui);
                match &mut dlg {
                    AcctDialog::NewUser {
                        name,
                        full_name,
                        pw,
                        pw2,
                        admin,
                    } => {
                        egui::Grid::new("new_user")
                            .num_columns(2)
                            .spacing([12.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(tr!("User name:"));
                                let r =
                                    ui.add(egui::TextEdit::singleline(name).desired_width(240.0));
                                focus_if_nothing_is(ui, &r);
                                ui.end_row();
                                ui.label(tr!("Full name:"));
                                ui.add(egui::TextEdit::singleline(full_name).desired_width(240.0));
                                ui.end_row();
                                password_fields(ui, pw, pw2, false);
                            });
                        ui.add_space(4.0);
                        ui.add_enabled(
                            admin_group.is_some(),
                            egui::Checkbox::new(admin, tr!("Administrator (can change the system)")),
                        );
                        ui.label(
                            RichText::new(tr!("A home folder is created for the new user."))
                                .small()
                                .color(p.text_muted),
                        );
                        let problem = name_problem(name, user_names.contains(name))
                            .or_else(|| {
                                (!valid_full_name(full_name)).then_some(tr!(
                                    "The full name cannot contain ':', ',', '=' or line breaks."
                                ))
                            })
                            .or_else(|| password_problem(pw, pw2));
                        ui.add_space(4.0);
                        problem_label(ui, problem.filter(|_| !name.is_empty() || !pw.is_empty()));
                        ui.add_space(4.0);
                        (ok, cancel) = ok_cancel(ui, tr!("Create"), problem.is_none());
                    }
                    AcctDialog::Password { pw, pw2, .. } => {
                        egui::Grid::new("set_pw")
                            .num_columns(2)
                            .spacing([12.0, 6.0])
                            .show(ui, |ui| password_fields(ui, pw, pw2, true));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(tr!("The user's saved passwords (keyring) may stop opening automatically: they still use the old password."))
                                .small()
                                .color(p.text_muted),
                        );
                        let problem = password_problem(pw, pw2);
                        ui.add_space(4.0);
                        problem_label(ui, problem.filter(|_| !pw.is_empty()));
                        ui.add_space(4.0);
                        (ok, cancel) = ok_cancel(ui, tr!("Set password"), problem.is_none());
                    }
                    AcctDialog::DeleteUser {
                        user,
                        home,
                        remove_home,
                    } => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("⚠").size(26.0).color(p.warn));
                            ui.add(
                                egui::Label::new(tr!(
                                    "Delete the user {}? They will no longer be able to sign in. This cannot be undone.",
                                    user
                                ))
                                .wrap(),
                            );
                        });
                        ui.add_space(6.0);
                        ui.checkbox(
                            remove_home,
                            tr!("Also delete the home folder {} and all the files in it", home),
                        );
                        if !*remove_home {
                            ui.label(
                                RichText::new(tr!("The files stay on disk, owned by nobody."))
                                    .small()
                                    .color(p.text_muted),
                            );
                        }
                        ui.add_space(6.0);
                        (ok, cancel) = ok_cancel(ui, tr!("Delete"), true);
                    }
                    AcctDialog::NewGroup { name } => {
                        ui.horizontal(|ui| {
                            ui.label(tr!("Group name:"));
                            let r =
                                ui.add(egui::TextEdit::singleline(name).desired_width(220.0));
                            focus_if_nothing_is(ui, &r);
                        });
                        let problem = name_problem(name, group_names.contains(name));
                        ui.add_space(4.0);
                        problem_label(ui, problem.filter(|_| !name.is_empty()));
                        ui.label(
                            RichText::new(tr!("Add members from the group's Properties afterwards."))
                                .small()
                                .color(p.text_muted),
                        );
                        ui.add_space(4.0);
                        (ok, cancel) = ok_cancel(ui, tr!("Create"), problem.is_none());
                    }
                    AcctDialog::DeleteGroup { name } => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("⚠").size(26.0).color(p.warn));
                            ui.add(
                                egui::Label::new(tr!(
                                    "Delete the group {}? Its members lose what the group allowed them to do.",
                                    name
                                ))
                                .wrap(),
                            );
                        });
                        ui.add_space(6.0);
                        (ok, cancel) = ok_cancel(ui, tr!("Delete"), true);
                    }
                }
            });
        if ok {
            let (ops, done) = match &dlg {
                AcctDialog::NewUser {
                    name,
                    full_name,
                    pw,
                    admin,
                    ..
                } => (
                    vec![
                        Op::CreateUser {
                            name: name.clone(),
                            full_name: full_name.trim().to_string(),
                            admin_group: admin_group.clone().filter(|_| *admin),
                        },
                        Op::SetPassword {
                            name: name.clone(),
                            password: pw.clone(),
                        },
                    ],
                    tr!("User {} created.", name),
                ),
                AcctDialog::Password { user, pw, .. } => (
                    vec![Op::SetPassword {
                        name: user.clone(),
                        password: pw.clone(),
                    }],
                    tr!("Password of {} changed.", user),
                ),
                AcctDialog::DeleteUser {
                    user, remove_home, ..
                } => {
                    if self.user_selected.as_ref() == Some(user) {
                        self.user_selected = None;
                    }
                    (
                        vec![Op::DeleteUser {
                            name: user.clone(),
                            remove_home: *remove_home,
                        }],
                        tr!("User {} deleted.", user),
                    )
                }
                AcctDialog::NewGroup { name } => (
                    vec![Op::CreateGroup { name: name.clone() }],
                    tr!("Group {} created.", name),
                ),
                AcctDialog::DeleteGroup { name } => {
                    if self.group_selected.as_ref() == Some(name) {
                        self.group_selected = None;
                    }
                    (
                        vec![Op::DeleteGroup { name: name.clone() }],
                        tr!("Group {} deleted.", name),
                    )
                }
            };
            self.apply_accounts(ctx, ops, done);
        } else if open && !cancel {
            self.acct_dialog = Some(dlg);
        }
        if self.acct_dialog.is_none() {
            ctx.data_mut(|d| d.remove::<bool>(egui::Id::unique("acct_dialog_focused")));
        }
    }
}
