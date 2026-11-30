//! "Utenti e gruppi locali" (read only): accounts from /etc/passwd and /etc/group.

use super::*;
use crate::users::{Group, User};

impl WinPanApp {
    fn read_only_banner(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let mut open = false;
        egui::Frame::new()
            .fill(p.banner_bg)
            .stroke(Stroke::new(1.0, p.banner_border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("🔒").size(15.0));
                    ui.label("Sola lettura. Per aggiungere utenti o cambiare password usa");
                    open = ui.link("le impostazioni degli account").clicked();
                    ui.label("del sistema.");
                });
            });
        if open {
            let ctx = ui.ctx().clone();
            self.run(&ctx, Cmd::UserSettings);
        }
        ui.add_space(6.0);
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
        let mut sub = plural(users.len(), "account", "account");
        if hidden > 0 {
            sub.push_str(&format!(
                " · {} nascosti",
                plural(hidden, "account di sistema", "account di sistema")
            ));
        }
        page_header(ui, "👤", IC_BLUE, "Utenti", &sub);
        if let Some(e) = self.accounts_error.clone() {
            error_box(ui, "Impossibile leggere gli account", &e);
            return;
        }
        self.read_only_banner(ui);

        let groups_text: Vec<String> = users.iter().map(|u| u.groups.join(", ")).collect();
        let widths = [
            col_width(
                ui,
                "Nome",
                users.iter().map(|u| u.name.as_str()),
                22.0,
                240.0,
            ),
            col_width(
                ui,
                "Nome completo",
                users.iter().map(|u| u.full_name.as_str()),
                0.0,
                240.0,
            ),
            col_width(
                ui,
                "Tipo di account",
                users.iter().map(User::account_type),
                0.0,
                260.0,
            ),
        ];
        let sel = self.user_selected.clone();
        let mut clicked = None;
        let mut props = None;
        content_frame(ui).show(ui, |ui| {
            let widths = fit_widths(ui, widths, 100.0);
            let [w_name, w_full, w_type] = widths;
            TableBuilder::new(ui)
                .id_salt(widths_salt("users", &widths))
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w_name).at_least(80.0).clip(true))
                .column(Column::initial(w_full).at_least(60.0).clip(true))
                .column(Column::initial(w_type).at_least(80.0).clip(true))
                .column(Column::remainder().at_least(100.0).clip(true))
                .header(ROW_H, |mut h| {
                    for t in ["Nome", "Nome completo", "Tipo di account", "Membro di"] {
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
                            let color = if u.system {
                                IC_GRAY
                            } else if u.is_admin {
                                IC_ORANGE
                            } else {
                                IC_BLUE
                            };
                            icon_label(
                                ui,
                                RichText::new("👤").color(color),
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
                            if !u.can_login && !u.system {
                                ui.label(RichText::new("(disattivato)").color(p.text_muted));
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
                            if ui.button("📝  Proprietà").clicked() {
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
            self.user_props = Some((n, 0));
        }
    }

    pub(super) fn page_groups(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let Some(acc) = &self.accounts else {
            ui.spinner();
            return;
        };
        let show_system = self.users_show_system;
        // Without "account di sistema", show the groups that matter to people:
        // non-system groups and system groups with members (sudo, docker, …).
        let groups: Vec<Group> = acc
            .groups
            .iter()
            .filter(|g| show_system || !g.system || !g.members.is_empty())
            .cloned()
            .collect();
        let mut sub = plural(groups.len(), "gruppo", "gruppi");
        let hidden = acc.groups.len() - groups.len();
        if hidden > 0 {
            sub.push_str(&format!(
                " · {} nascosti",
                plural(hidden, "gruppo di sistema vuoto", "gruppi di sistema vuoti")
            ));
        }
        page_header(ui, "👥", IC_TEAL, "Gruppi", &sub);
        if let Some(e) = self.accounts_error.clone() {
            error_box(ui, "Impossibile leggere i gruppi", &e);
            return;
        }
        self.read_only_banner(ui);

        let members: Vec<String> = groups.iter().map(|g| g.members.join(", ")).collect();
        let widths = [
            col_width(
                ui,
                "Nome",
                groups.iter().map(|g| g.name.as_str()),
                22.0,
                240.0,
            ),
            col_width(ui, "Membri", members.iter().map(String::as_str), 0.0, 300.0),
        ];
        let sel = self.group_selected.clone();
        let mut clicked = None;
        let mut props = None;
        content_frame(ui).show(ui, |ui| {
            let widths = fit_widths(ui, widths, 140.0);
            let [w_name, w_members] = widths;
            TableBuilder::new(ui)
                .id_salt(widths_salt("groups", &widths))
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
                    for t in ["Nome", "Descrizione", "Membri"] {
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
                    });
                });
        });
        let _ = p;
        if let Some(c) = clicked {
            self.group_selected = Some(c);
        }
        if let Some(n) = props {
            self.group_selected = Some(n.clone());
            self.group_props = Some(n);
        }
    }

    pub(super) fn user_window(&mut self, ctx: &egui::Context) {
        let Some((name, mut tab)) = self.user_props.clone() else {
            return;
        };
        let Some(u) = self
            .accounts
            .as_ref()
            .and_then(|a| a.users.iter().find(|u| u.name == name))
            .cloned()
        else {
            self.user_props = None;
            return;
        };
        let groups: Vec<Group> = self
            .accounts
            .as_ref()
            .map(|a| a.groups.clone())
            .unwrap_or_default();
        let mut open = true;
        let mut close = false;
        let mut settings = false;
        egui::Window::new(format!("Proprietà - {}", u.name))
            .id(egui::Id::unique("user_props"))
            .default_pos([340.0, 110.0])
            .default_width(440.0)
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                let p = pal(ui);
                tabs(ui, &mut tab, &["Generale", "Membro di"]);
                ui.add_space(6.0);
                let k = |t: &str| RichText::new(t).color(p.text_muted);
                if tab == 0 {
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
                            ui.label(k("Nome completo:"));
                            ui.label(if u.full_name.is_empty() { "—" } else { &u.full_name });
                            ui.end_row();
                            ui.label(k("Cartella personale:"));
                            ui.add(egui::Label::new(RichText::new(&u.home).monospace()).selectable(true));
                            ui.end_row();
                            ui.label(k("Shell:"));
                            ui.label(RichText::new(&u.shell).monospace());
                            ui.end_row();
                            ui.label(k("ID utente (UID):"));
                            ui.label(u.uid.to_string());
                            ui.end_row();
                            ui.label(k("Gruppo principale:"));
                            ui.label(&u.primary_group);
                            ui.end_row();
                            ui.label(k("Accesso:"));
                            if u.can_login {
                                ui.label(RichText::new("✔ Può accedere al computer").color(p.ok));
                            } else {
                                ui.label(
                                    RichText::new("🚫 Account disattivato (non può accedere)")
                                        .color(p.text_muted),
                                );
                            }
                            ui.end_row();
                        });
                    if u.system {
                        ui.add_space(6.0);
                        info_banner(
                            ui,
                            "ℹ",
                            "Account di sistema: lo usano i servizi, non le persone. Non va modificato.",
                        );
                    }
                } else {
                    ui.label("Membro di:");
                    egui::Frame::new()
                        .fill(p.content)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                for gname in &u.groups {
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
                                    });
                                }
                            });
                        });
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("⚙  Impostazioni account…").clicked() {
                        settings = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if ui.button("   OK   ").clicked() {
                            close = true;
                        }
                    });
                });
            });
        self.user_props = if open && !close {
            Some((name, tab))
        } else {
            None
        };
        if settings {
            self.run(ctx, Cmd::UserSettings);
        }
    }

    pub(super) fn group_window(&mut self, ctx: &egui::Context) {
        let Some(name) = self.group_props.clone() else {
            return;
        };
        let Some(g) = self
            .accounts
            .as_ref()
            .and_then(|a| a.groups.iter().find(|g| g.name == name))
            .cloned()
        else {
            self.group_props = None;
            return;
        };
        let mut open = true;
        let mut close = false;
        egui::Window::new(format!("Proprietà - {}", g.name))
            .id(egui::Id::unique("group_props"))
            .default_pos([340.0, 110.0])
            .default_width(400.0)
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
                ui.label(RichText::new("Descrizione:").color(p.text_muted));
                ui.label(if g.description().is_empty() {
                    "—"
                } else {
                    g.description()
                });
                ui.add_space(8.0);
                ui.label("Membri:");
                list_box(ui, "group_members", &g.members);
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.button("   OK   ").clicked() {
                        close = true;
                    }
                });
            });
        if !open || close {
            self.group_props = None;
        }
    }
}
