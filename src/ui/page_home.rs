//! Home / overview pages.

use super::*;

impl WinPanApp {
    /// First start from a download (AppImage, single file) or from a package: offer to put
    /// WinPan in the applications menu and in the taskbar's right-click menu.
    fn install_offer(&mut self, ui: &mut Ui) {
        let Some((menu, taskbar)) = self.offer.filter(|_| !self.offer_dismissed) else {
            return;
        };
        let p = pal(ui);
        let mut add = false;
        let mut later = false;
        let mut never = false;
        card_frame(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("📥").size(24.0).color(IC_BLUE));
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(if menu {
                            tr!("Add WinPan to the applications menu?")
                        } else {
                            tr!("Add \"Computer Management\" to the taskbar menu?")
                        })
                        .strong(),
                    );
                    ui.label(
                        RichText::new(match (menu, taskbar) {
                            (true, true) => tr!("So you can open it like any other app, and with a right-click on the applications button of the taskbar, as with Win+X on Windows."),
                            (true, false) => tr!("So you can open it like any other app, without looking for the file you downloaded."),
                            _ => tr!("It appears with a right-click on the applications button of the taskbar, as with Win+X on Windows."),
                        })
                        .color(p.text_muted),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        add = ui.button(tr!("📥  Add")).clicked();
                        later = ui.button(tr!("Not now")).clicked();
                        never = ui.button(tr!("Don't ask again")).clicked();
                    });
                });
            });
        });
        ui.add_space(8.0);
        if add {
            let r = if menu {
                crate::install::install(false)
            } else if crate::install::add_taskbar_shortcut() {
                Ok(tr!("Added to the right-click menu of the applications button.").into())
            } else {
                Err(tr!("The taskbar menu could not be changed.").into())
            };
            match r {
                Ok(m) => {
                    self.installed = true;
                    self.status = format!("✔ {}", m.lines().next().unwrap_or(""));
                    self.offer = None;
                }
                Err(e) => self.error_dialog = Some((tr!("Install").into(), e)),
            }
        }
        if later {
            self.offer = None;
        }
        if never {
            self.offer_dismissed = true;
        }
    }

    pub(super) fn page_home(&mut self, ui: &mut Ui, node: Node) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        let subtitle = if node == Node::Root {
            let host = self
                .overview
                .get(tr!("Computer name"))
                .unwrap_or(tr!("this computer"));
            let os = self
                .overview
                .get(tr!("Operating system"))
                .unwrap_or("Linux");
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
                    self.install_offer(ui);
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr!("System status")).size(15.0).strong());
                    ui.add_space(4.0);
                    let problems = self.device_problems();
                    let failed = self.failed_services().len();
                    let cards = [
                        (
                            Node::Devices,
                            if !self.devices_loaded {
                                ("…", p.text_muted, tr!("Scanning hardware…").to_string())
                            } else if problems == 0 {
                                (
                                    "✔",
                                    p.ok,
                                    tr!("{} devices, all working", self.devices.len()),
                                )
                            } else {
                                (
                                    "⚠",
                                    p.warn,
                                    plural(
                                        problems,
                                        tr!("device without a driver"),
                                        tr!("devices without a driver"),
                                    ),
                                )
                            },
                        ),
                        (
                            Node::Services,
                            if self.services_error.is_some() {
                                ("?", p.text_muted, tr!("Services not available").to_string())
                            } else if !self.services_loaded {
                                ("…", p.text_muted, tr!("Reading services…").to_string())
                            } else if failed == 0 {
                                let running =
                                    self.services.iter().filter(|s| s.is_running()).count();
                                ("✔", p.ok, tr!("{} services running, no errors", running))
                            } else {
                                (
                                    "✖",
                                    p.error,
                                    plural(failed, tr!("service failed"), tr!("services failed")),
                                )
                            },
                        ),
                        (
                            Node::EventLog(Log::System),
                            match self.errors_24h {
                                None => ("…", p.text_muted, tr!("Reading logs…").to_string()),
                                Some(0) => {
                                    ("✔", p.ok, tr!("No errors in the last 24 hours").to_string())
                                }
                                Some(n) if n >= 999 => (
                                    "✖",
                                    p.error,
                                    tr!("More than 999 errors in the last 24 hours").to_string(),
                                ),
                                Some(n) => ("✖", p.error, tr!("{} errors in the last 24 hours", n)),
                            },
                        ),
                    ];
                    let clicked = card_grid(ui, cards.len(), 230.0, |ui, i, w| {
                        let (target, (glyph, color, text)) = &cards[i];
                        let title = match target {
                            Node::EventLog(_) => tr!("Events").to_string(),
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

                ui.label(RichText::new(tr!("Tools")).size(15.0).strong());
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
                        Node::EventLog(Log::System) => tr!("Event Viewer").to_string(),
                        t => t.label(),
                    };
                    tile(ui, w, g, c, &title, t.description()).clicked()
                }) {
                    go = Some(tools[i]);
                }

                if node == Node::Root {
                    ui.add_space(14.0);
                    ui.label(RichText::new(tr!("System information")).size(15.0).strong());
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
