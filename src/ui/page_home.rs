//! Home / overview pages.

use super::*;

impl WinPanApp {
    pub(super) fn page_home(&mut self, ui: &mut Ui, node: Node) {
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
                        Node::Perf,
                        Node::Scheduler,
                        Node::Users,
                        Node::Shares,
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
}
