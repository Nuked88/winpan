//! Event Viewer pages.

use super::*;

impl WinPanApp {
    pub(super) fn filtered_events(&self) -> Vec<&Event> {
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

    pub(super) fn page_events(&mut self, ui: &mut Ui, log: Log) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        let list_len = self.filtered_events().len();
        let mut sub = tr!("Number of events: {}", list_len);
        if self.events.len() >= self.query.limit {
            sub.push_str(&tr!(" (last {})", self.query.limit));
        }
        let (g, c) = Node::EventLog(log).icon();
        page_header(ui, g, c, log.label(), &sub);

        if !self.journal_full_access && log != Log::User {
            info_banner(
                ui,
                "ℹ",
                tr!(
                    "You are seeing only part of the events: your account is not allowed to read the system log. One click fixes it (it asks for the administrator password once)."
                ),
            );
            ui.horizontal(|ui| {
                let busy = self.acct_task.busy();
                if ui
                    .add_enabled(!busy, egui::Button::new(tr!("🔓  Let me see all events")))
                    .clicked()
                {
                    self.grant_journal_access(&ctx);
                }
                if busy {
                    ui.spinner();
                }
                ui.label(
                    RichText::new(tr!("Adds your account to the \"systemd-journal\" group."))
                        .small()
                        .color(p.text_muted),
                );
            });
            ui.add_space(4.0);
        }

        let mut apply = false;
        card_frame(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr!("Logged:")).color(p.text_muted));
                egui::ComboBox::from_id_salt("since")
                    .selected_text(self.query.since.label())
                    .show_ui(ui, |ui| {
                        for s in Since::ALL {
                            apply |= ui
                                .selectable_value(&mut self.query.since, s, s.label())
                                .changed();
                        }
                    });
                ui.add_space(8.0);
                ui.label(RichText::new(tr!("Level:")).color(p.text_muted));
                for l in Level::ALL {
                    let r = ui.checkbox(
                        &mut self.query.levels[l.index()],
                        (
                            RichText::new(l.icon()).color(level_color(l, p)),
                            RichText::new(l.label()),
                        ),
                    );
                    apply |= r.changed();
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr!("Service/unit:")).color(p.text_muted));
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.query.unit)
                        .hint_text(tr!("e.g. NetworkManager.service"))
                        .desired_width(210.0),
                );
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    apply = true;
                }
                search_box(ui, &mut self.ev_search, tr!("Search the text…"), 200.0);
                if ui.button(tr!("Apply filter")).clicked() {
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
        ui.add_space(6.0);

        if let Some(e) = &self.events_error {
            error_box(ui, tr!("Cannot read the log"), e);
            return;
        }

        // Columns sized to their longest value; the message takes the rest of the window.
        let widths = *self.ev_widths.get_or_insert_with(|| {
            let ev = &self.events;
            [
                col_width(
                    ui,
                    tr!("Level"),
                    Level::ALL.iter().map(|l| l.label()),
                    22.0,
                    160.0,
                ),
                col_width(
                    ui,
                    tr!("Date and time"),
                    ev.iter().map(|e| e.time.as_str()),
                    0.0,
                    220.0,
                ),
                col_width(
                    ui,
                    tr!("Source"),
                    ev.iter().map(|e| e.source.as_str()),
                    0.0,
                    220.0,
                ),
                col_width(
                    ui,
                    tr!("Unit"),
                    ev.iter().map(|e| e.unit.as_str()),
                    0.0,
                    240.0,
                ),
            ]
        });
        let list = self.filtered_events();
        let mut scroll_local: Option<usize> = None;

        // Level summary chips, like the Event Viewer overview.
        ui.horizontal(|ui| {
            for l in [
                Level::Critical,
                Level::Error,
                Level::Warning,
                Level::Information,
            ] {
                let n = list.iter().filter(|e| e.level == l).count();
                if n > 0 {
                    chip(
                        ui,
                        l.icon(),
                        level_color(l, p),
                        &format!("{n} {}", l.label()),
                    );
                }
            }
            if list.is_empty() && !self.events_task.busy() {
                ui.label(RichText::new(tr!("No events match these filters.")).color(p.text_muted));
            }
        });
        ui.add_space(4.0);

        // Keyboard navigation.
        let mut key_sel = None;
        if no_text_focus(ui) && !list.is_empty() {
            let (up, down) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                )
            });
            key_sel = match (self.ev_selected, up, down) {
                (None, _, true) | (None, true, _) => Some(0),
                (Some(c), true, _) => Some(c.saturating_sub(1)),
                (Some(c), _, true) => Some((c + 1).min(list.len() - 1)),
                _ => None,
            };
            scroll_local = key_sel;
        }
        let sel = key_sel.or(self.ev_selected);
        let selected = sel.and_then(|i| list.get(i).copied()).cloned();
        if self.ev_preview {
            egui::Panel::bottom("ev_detail")
                .resizable(true)
                .default_size(250.0)
                .min_size(90.0)
                .frame(egui::Frame::new().inner_margin(egui::Margin {
                    left: 0,
                    right: 0,
                    top: 8,
                    bottom: 0,
                }))
                .show(ui, |ui| match &selected {
                    None => {
                        card_frame(ui).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(tr!("Select an event to see its details."))
                                    .color(p.text_muted),
                            );
                        });
                    }
                    Some(ev) => event_details(ui, ev),
                });
        }

        let mut clicked = None;
        let mut open_props = None;
        let scroll_to = scroll_local;
        content_frame(ui).show(ui, |ui| {
            let widths = fit_widths(ui, widths, 160.0);
            let [w_level, w_time, w_source, w_unit] = widths;
            let mut tb = sized_table(ui, "ev", &widths)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(w_level).at_least(60.0).clip(true))
                .column(Column::initial(w_time).at_least(80.0).clip(true))
                .column(Column::initial(w_source).at_least(60.0).clip(true))
                .column(Column::initial(w_unit).at_least(50.0).clip(true))
                .column(Column::remainder().at_least(100.0).clip(true));
            if let Some(r) = scroll_to {
                tb = tb.scroll_to_row(r, None);
            }
            tb.header(ROW_H, |mut h| {
                for t in [
                    tr!("Level"),
                    tr!("Date and time"),
                    tr!("Source"),
                    tr!("Unit"),
                    tr!("Message"),
                ] {
                    h.col(|ui| {
                        ui.strong(t);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_H, list.len(), |mut row| {
                    let i = row.index();
                    let ev = list[i];
                    row.set_selected(sel == Some(i));
                    row.col(|ui| {
                        icon_label(
                            ui,
                            RichText::new(ev.level.icon()).color(level_color(ev.level, p)),
                            RichText::new(ev.level.label()),
                        );
                    });
                    row.col(|ui| {
                        ui.label(&ev.time);
                    });
                    row.col(|ui| {
                        ui.label(&ev.source);
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&ev.unit).color(p.text_muted));
                    });
                    row.col(|ui| {
                        ui.label(ev.message.lines().next().unwrap_or(""));
                    });
                    let r = row.response();
                    if r.clicked() {
                        clicked = Some(i);
                    }
                    if r.double_clicked() {
                        open_props = Some(ev.clone());
                    }
                });
            });
        });
        if open_props.is_some() {
            self.ev_props = open_props;
        }
        if let Some(i) = clicked.or(key_sel) {
            self.ev_selected = Some(i);
        }
    }

    /// "Event Properties", opened with a double click (handy with the preview pane hidden).
    pub(super) fn event_window(&mut self, ctx: &egui::Context) {
        let Some(ev) = self.ev_props.clone() else {
            return;
        };
        let mut open = true;
        let mut close = false;
        egui::Window::new(tr!("Event Properties - {}", ev.source))
            .id(egui::Id::unique("ev_props"))
            .default_pos([300.0, 120.0])
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                let w = ui.available_width().max(560.0);
                ui.allocate_ui(vec2(w, 360.0), |ui| event_details(ui, &ev));
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.button("   OK   ").clicked() {
                        close = true;
                    }
                    if ui.button(tr!("📋  Copy")).clicked() {
                        let text = ev
                            .fields
                            .iter()
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(text);
                    }
                });
            });
        if !open || close {
            self.ev_props = None;
        }
    }
}
