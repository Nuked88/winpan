//! "Utilità di pianificazione": systemd timers and cron jobs, as a task library
//! with a details pane underneath (like the Windows Task Scheduler).

use super::*;

impl WinPanApp {
    pub(super) fn page_sched(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let active = self.jobs.iter().filter(|j| j.enabled).count();
        let sub = format!(
            "{} attività · {active} attive · timer di systemd e cron",
            self.jobs.len()
        );
        page_header(ui, "🕓", IC_BLUE, "Utilità di pianificazione", &sub);
        if let Some(e) = &self.jobs_error {
            error_box(ui, "Impossibile leggere le attività pianificate", e);
            return;
        }
        if !self.jobs_loaded {
            ui.spinner();
            return;
        }
        if self.svc_action.busy() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new(
                        "Operazione in corso… (potrebbe comparire la richiesta della password)",
                    )
                    .color(p.text_muted),
                );
            });
        }

        let widths = *self.job_widths.get_or_insert_with(|| {
            let j = &self.jobs;
            [
                col_width(ui, "Nome", j.iter().map(|j| j.name.as_str()), 22.0, 300.0),
                col_width(ui, "Stato", j.iter().map(sched::Job::status), 0.0, 140.0),
                col_width(ui, "Prossima esecuzione", ["00/00/0000 00:00"], 0.0, 240.0),
                col_width(ui, "Ultima esecuzione", ["00/00/0000 00:00"], 0.0, 240.0),
                col_width(ui, "Tipo", j.iter().map(|j| j.kind.label()), 0.0, 160.0),
            ]
        });

        let selected = self.selected_job().cloned();
        egui::Panel::bottom("job_detail")
            .resizable(true)
            .default_size(210.0)
            .min_size(90.0)
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 0,
                right: 0,
                top: 8,
                bottom: 0,
            }))
            .show(ui, |ui| {
                card_frame(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(ui.available_height());
                    let Some(j) = &selected else {
                        ui.label(
                            RichText::new("Seleziona un'attività per vederne i dettagli.")
                                .color(p.text_muted),
                        );
                        return;
                    };
                    ui.label(RichText::new(&j.name).strong().size(14.5));
                    ui.add_space(4.0);
                    let k = |t: &str| RichText::new(t).color(p.text_muted);
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        egui::Grid::new("job_grid")
                            .num_columns(2)
                            .spacing([16.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(k("Descrizione:"));
                                ui.label(if j.description.is_empty() {
                                    "—"
                                } else {
                                    &j.description
                                });
                                ui.end_row();
                                ui.label(k("Attivazione:"));
                                ui.label(&j.trigger);
                                ui.end_row();
                                ui.label(k("Azione:"));
                                ui.add(
                                    egui::Label::new(RichText::new(&j.action).monospace())
                                        .selectable(true)
                                        .wrap(),
                                );
                                ui.end_row();
                                ui.label(k("Esegui come:"));
                                ui.label(&j.user);
                                ui.end_row();
                                ui.label(k("Tipo:"));
                                ui.label(j.kind.label());
                                ui.end_row();
                                ui.label(k("Definita in:"));
                                ui.add(
                                    egui::Label::new(RichText::new(&j.source).monospace())
                                        .selectable(true),
                                );
                                ui.end_row();
                            });
                        if j.kind == sched::Kind::Cron {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(
                                    "ℹ Le attività cron si modificano con \"crontab -e\" o nei file in /etc/cron.d.",
                                )
                                .small()
                                .color(p.text_muted),
                            );
                        }
                    });
                });
            });

        let mut clicked = None;
        let mut run: Option<Cmd> = None;
        let sel = self.job_selected;
        let jobs = &self.jobs;
        content_frame(ui).show(ui, |ui| {
            let widths = fit_widths(ui, widths, 120.0);
            let [w_name, w_status, w_next, w_last, w_kind] = widths;
            TableBuilder::new(ui)
                .id_salt(widths_salt("jobs", &widths))
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w_name).at_least(80.0).clip(true))
                .column(Column::initial(w_status).at_least(50.0).clip(true))
                .column(
                    Column::remainder()
                        .at_least(120.0)
                        .clip(true)
                        .resizable(false),
                )
                .column(Column::initial(w_next).at_least(60.0).clip(true))
                .column(Column::initial(w_last).at_least(60.0).clip(true))
                .column(Column::initial(w_kind).at_least(50.0).clip(true))
                .header(ROW_H, |mut h| {
                    for t in [
                        "Nome",
                        "Stato",
                        "Attivazione",
                        "Prossima esecuzione",
                        "Ultima esecuzione",
                        "Tipo",
                    ] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_H, jobs.len(), |mut row| {
                        let i = row.index();
                        let j = &jobs[i];
                        row.set_selected(sel == Some(i));
                        row.col(|ui| {
                            let (g, c) = match j.kind {
                                sched::Kind::Cron => ("📜", IC_ORANGE),
                                sched::Kind::UserTimer => ("👤", IC_BLUE),
                                sched::Kind::Timer => ("🕓", IC_BLUE),
                            };
                            icon_label(ui, RichText::new(g).color(c), RichText::new(&j.name));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(j.status()).color(if j.enabled {
                                ui.visuals().text_color()
                            } else {
                                p.text_muted
                            }));
                        });
                        row.col(|ui| {
                            ui.label(&j.trigger).on_hover_text(&j.trigger);
                        });
                        row.col(|ui| {
                            ui.label(short_date(&j.next)).on_hover_text(&j.next);
                        });
                        row.col(|ui| {
                            ui.label(short_date(&j.last)).on_hover_text(&j.last);
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(j.kind.label()).color(p.text_muted));
                        });
                        let r = row.response();
                        if r.clicked() {
                            clicked = Some(i);
                        }
                        r.context_menu(|ui| {
                            clicked = Some(i);
                            let timer = j.kind != sched::Kind::Cron;
                            for (cmd, label, on) in [
                                (Cmd::JobRun, "▶  Esegui ora", timer),
                                (Cmd::JobEnable(true), "✔  Abilita", timer && !j.enabled),
                                (Cmd::JobEnable(false), "🚫  Disabilita", timer && j.enabled),
                                (Cmd::JobEvents, "📋  Visualizza cronologia", timer),
                            ] {
                                if ui.add_enabled(on, egui::Button::new(label)).clicked() {
                                    run = Some(cmd);
                                    ui.close();
                                }
                            }
                        });
                    });
                });
        });
        if let Some(i) = clicked {
            self.job_selected = Some(i);
        }
        if let Some(c) = run {
            let ctx = ui.ctx().clone();
            self.run(&ctx, c);
        }
    }
}
