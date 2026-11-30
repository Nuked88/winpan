//! "Cartelle condivise": Samba (Windows network) and NFS shares of this computer.

use super::*;

impl WinPanApp {
    pub(super) fn page_shares(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let Some(sh) = &self.shares else {
            ui.spinner();
            return;
        };
        let shares: Vec<Share> = sh.shares.clone();
        let notes = sh.notes.clone();
        let samba = sh.samba_installed;
        let sub = if shares.is_empty() {
            "Nessuna cartella condivisa".to_string()
        } else {
            plural(shares.len(), "cartella condivisa", "cartelle condivise")
        };
        page_header(ui, "📂", IC_YELLOW, "Cartelle condivise", &sub);
        for n in &notes {
            info_banner(ui, "ℹ", n);
            ui.add_space(4.0);
        }
        if shares.is_empty() {
            card_frame(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Questo computer non condivide cartelle in rete.").strong());
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if samba {
                        "Per condividere una cartella con altri PC aprila nel file manager, fai clic destro \
                         e scegli \"Condivisione nella rete locale\"."
                    } else {
                        "Per condividere cartelle con altri PC serve Samba: installalo dal gestore \
                         del software, poi nel file manager fai clic destro su una cartella e scegli \
                         \"Condivisione nella rete locale\"."
                    })
                    .color(p.text_muted),
                );
            });
            return;
        }

        let widths = [
            col_width(
                ui,
                "Nome condivisione",
                shares.iter().map(|s| s.name.as_str()),
                22.0,
                240.0,
            ),
            col_width(ui, "Tipo", shares.iter().map(|s| s.kind), 0.0, 160.0),
            col_width(
                ui,
                "Accesso",
                shares.iter().map(|s| s.access.as_str()),
                0.0,
                240.0,
            ),
            col_width(
                ui,
                "Commento",
                shares.iter().map(|s| s.comment.as_str()),
                0.0,
                260.0,
            ),
        ];
        let sel = self.share_selected;
        let mut clicked = None;
        let mut run = None;
        content_frame(ui).show(ui, |ui| {
            let w = widths;
            let widths = fit_widths_min(
                ui,
                w,
                140.0,
                [w[0], w[1] * 0.8, w[2] * 0.8, 80f32.min(w[3])],
            );
            let [w_name, w_kind, w_access, w_comment] = widths;
            TableBuilder::new(ui)
                .id_salt(widths_salt("shares", &widths))
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w_name).at_least(80.0).clip(true))
                .column(
                    Column::remainder()
                        .at_least(120.0)
                        .clip(true)
                        .resizable(false),
                )
                .column(Column::initial(w_kind).at_least(50.0).clip(true))
                .column(Column::initial(w_access).at_least(60.0).clip(true))
                .column(Column::initial(w_comment).at_least(60.0).clip(true))
                .header(ROW_H, |mut h| {
                    for t in [
                        "Nome condivisione",
                        "Percorso cartella",
                        "Tipo",
                        "Accesso",
                        "Commento",
                    ] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_H, shares.len(), |mut row| {
                        let i = row.index();
                        let s = &shares[i];
                        row.set_selected(sel == Some(i));
                        row.col(|ui| {
                            icon_label(
                                ui,
                                RichText::new("📂").color(IC_YELLOW),
                                RichText::new(&s.name),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&s.path).monospace())
                                .on_hover_text(format!("{}\nDefinita in: {}", s.path, s.source));
                        });
                        row.col(|ui| {
                            ui.label(s.kind);
                        });
                        row.col(|ui| {
                            ui.label(&s.access);
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&s.comment).color(p.text_muted));
                        });
                        let r = row.response();
                        if r.clicked() {
                            clicked = Some(i);
                        }
                        if r.double_clicked() {
                            clicked = Some(i);
                            run = Some(Cmd::ShareOpen);
                        }
                        r.context_menu(|ui| {
                            clicked = Some(i);
                            if ui.button("📂  Apri cartella").clicked() {
                                run = Some(Cmd::ShareOpen);
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    s.kind == "Rete Windows (SMB)",
                                    egui::Button::new("📋  Copia percorso di rete"),
                                )
                                .clicked()
                            {
                                run = Some(Cmd::ShareCopyPath);
                                ui.close();
                            }
                        });
                    });
                });
        });
        if let Some(i) = clicked {
            self.share_selected = Some(i);
        }
        if let Some(c) = run {
            let ctx = ui.ctx().clone();
            self.run(&ctx, c);
        }
    }
}
