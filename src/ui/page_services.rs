//! Services page and Properties window.

use super::*;

impl WinPanApp {
    pub(super) fn sorted_services(&self) -> Vec<&Service> {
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

    pub(super) fn page_services(&mut self, ui: &mut Ui) {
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

        // Column widths from the content: the name is shown in full (up to a sane limit),
        // state and startup type take exactly what their longest value needs, and the
        // description gets whatever is left and follows the window.
        let widths = *self.svc_widths.get_or_insert_with(|| {
            [
                col_width(
                    ui,
                    "Nome",
                    self.services.iter().map(|s| s.name.as_str()),
                    24.0,
                    320.0,
                ),
                col_width(
                    ui,
                    "Stato",
                    self.services.iter().map(Service::status),
                    16.0,
                    200.0,
                ),
                col_width(
                    ui,
                    "Tipo di avvio",
                    self.services.iter().map(Service::startup),
                    0.0,
                    220.0,
                ),
            ]
        });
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
        // The extended pane only shows when the table still fits next to it.
        if self.svc_extended && ui.available_width() - 195.0 >= widths.iter().sum::<f32>() + 220.0 {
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
        let cur = self.svc_sort;
        let sel = key_sel.clone().or_else(|| self.svc_selected.clone());
        let busy = self.svc_action.busy();
        let scroll_to = scroll_local;
        content_frame(ui).show(ui, |ui| {
            let widths = fit_widths(ui, widths, 120.0);
            let [w_name, w_status, w_startup] = widths;
            let mut tb = TableBuilder::new(ui)
                .id_salt(widths_salt("svc", &widths))
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w_name).at_least(80.0).clip(true))
                .column(
                    Column::remainder()
                        .at_least(80.0)
                        .clip(true)
                        .resizable(false),
                )
                .column(Column::initial(w_status).at_least(60.0).clip(true))
                .column(Column::initial(w_startup).at_least(60.0).clip(true));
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
                    h.col(|ui| sort_header(ui, title, col, cur, &mut sort_click));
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
            self.svc_sort = if col == cur.0 {
                (col, !cur.1)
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

    pub(super) fn service_window(&mut self, ctx: &egui::Context) {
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
}
