//! Device Manager page and Properties window, with live change detection:
//! a device that appears or disappears is scrolled into view, flashes twice and
//! keeps a "New"/"Removed" mark for a while.

use super::*;

/// Icon for a "by connection" group (bus names are translated, so compare translated).
fn bus_icon(bus: &str) -> (&'static str, Color32) {
    let is = |en: &str| bus == crate::i18n::t(en);
    let starts = |en: &str| bus.starts_with(crate::i18n::t(en));
    if is("USB bus") {
        ("🔌", IC_GRAY)
    } else if starts("PCI bus") {
        ("🖧", IC_BLUE)
    } else if is("System (motherboard)") {
        ("💻", IC_BLUE)
    } else if starts("Internal") {
        ("⌨", IC_TEAL)
    } else if starts("Virtual") {
        ("⚙", IC_GRAY)
    } else if is("Processor (CPU)") {
        ("🔲", IC_GREEN)
    } else if is("Video outputs") {
        ("🖵", IC_BLUE)
    } else if is("Power supply") {
        ("🔋", IC_GREEN)
    } else if bus.contains("Bluetooth") {
        ("ᛒ", IC_BLUE)
    } else if bus.contains("SATA") {
        ("🖴", IC_PURPLE)
    } else {
        ("🔗", IC_GRAY)
    }
}

struct Group<'a> {
    key: String,
    glyph: &'static str,
    color: Color32,
    /// (device, change mark: Some(true) new, Some(false) removed)
    items: Vec<(&'a Device, Option<bool>)>,
}

/// Brightness of the change flash `t` seconds after it was first shown: two pulses.
fn flash_alpha(t: f32) -> f32 {
    const PULSE: f32 = 0.7;
    if t >= PULSE * 2.0 {
        0.0
    } else {
        (t / PULSE * std::f32::consts::PI).sin().abs()
    }
}

impl WinPanApp {
    fn device_groups(&self) -> Vec<Group<'_>> {
        let marks = self.dev_highlight;
        let mut items: Vec<(&Device, Option<bool>)> = self
            .devices
            .iter()
            .map(|d| {
                let k = d.key();
                let mark = marks
                    .then(|| self.dev_changes.iter().find(|c| c.key == k && c.added))
                    .flatten()
                    .map(|_| true);
                (d, mark)
            })
            .collect();
        if marks {
            items.extend(
                self.dev_changes
                    .iter()
                    .filter(|c| !c.added)
                    .map(|c| (&c.device, Some(false))),
            );
        }
        let mut groups: Vec<Group> = Vec::new();
        for (d, mark) in items {
            let (key, glyph, color) = match self.dev_group {
                DevGroup::ByType => (
                    d.category.label().to_string(),
                    d.category.icon(),
                    category_color(d.category),
                ),
                DevGroup::ByConnection => {
                    let (g, c) = bus_icon(&d.bus);
                    (d.bus.clone(), g, c)
                }
            };
            match groups.iter_mut().find(|g| g.key == key) {
                Some(g) => g.items.push((d, mark)),
                None => groups.push(Group {
                    key,
                    glyph,
                    color,
                    items: vec![(d, mark)],
                }),
            }
        }
        match self.dev_group {
            DevGroup::ByType => groups.sort_by_key(|g| {
                g.items
                    .first()
                    .map(|(d, _)| d.category)
                    .unwrap_or(Category::Other)
            }),
            DevGroup::ByConnection => groups.sort_by(|a, b| a.key.cmp(&b.key)),
        }
        for g in &mut groups {
            if self.dev_group == DevGroup::ByConnection {
                g.items.sort_by_key(|(d, _)| d.category);
            }
        }
        groups
    }

    pub(super) fn page_devices(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let problems = self.device_problems();
        let mut sub = if problems > 0 {
            tr!(
                "{} devices · {} with problems",
                self.devices.len(),
                problems
            )
        } else {
            tr!("{} devices · all working", self.devices.len())
        };
        if self.dev_autoscan {
            sub.push_str(tr!(" · automatic detection on"));
        }
        page_header(ui, "🖥", IC_TEAL, tr!("Device Manager"), &sub);
        if !self.devices_loaded {
            ui.spinner();
            return;
        }

        // Start the flash of changes that are on screen for the first time, drop old marks.
        let now = Instant::now();
        for c in &mut self.dev_changes {
            c.seen.get_or_insert(now);
        }
        self.dev_changes
            .retain(|c| c.seen.is_none_or(|s| s.elapsed() < DEV_MARK_FOR));
        let flashes: Vec<(String, f32)> = self
            .dev_changes
            .iter()
            .filter_map(|c| Some((c.key.clone(), c.seen?.elapsed().as_secs_f32())))
            .collect();
        if self.dev_highlight && flashes.iter().any(|(_, t)| flash_alpha(*t) > 0.0) {
            ui.ctx().request_repaint();
        }
        if !self.dev_changes.is_empty() {
            // Repaint once more when the marks expire.
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }

        let host = self
            .overview
            .get(tr!("Computer name"))
            .unwrap_or(tr!("Computer"))
            .to_string();
        let groups = self.device_groups();
        let mut open_props = None;
        let mut dismiss: Option<String> = None;
        let mut select = None;
        let mut toggle_group = None;
        let mut scrolled = false;
        content_frame(ui).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    tree_row(ui, 0, Some(true), "💻", IC_BLUE, &host, false, None, None);
                    for g in &groups {
                        let open = !self.dev_collapsed.contains(&g.key);
                        let has_problem = g.items.iter().any(|(d, _)| d.problem.is_some());
                        let count = g.items.iter().filter(|(_, m)| *m != Some(false)).count();
                        let row = tree_row(
                            ui,
                            1,
                            Some(open),
                            g.glyph,
                            g.color,
                            &g.key,
                            false,
                            has_problem.then_some(("⚠", p.warn)),
                            Some(count),
                        );
                        if row.toggle || row.resp.clicked() {
                            toggle_group = Some(g.key.clone());
                        }
                        if !open {
                            continue;
                        }
                        for (d, mark) in &g.items {
                            let key = d.key();
                            let removed = *mark == Some(false);
                            let row = tree_row_ex(
                                ui,
                                2,
                                None,
                                d.category.icon(),
                                category_color(d.category),
                                &d.name,
                                !removed && self.dev_selected.as_ref() == Some(&key),
                                d.problem.is_some().then_some(("⚠", p.warn)),
                                None,
                                removed,
                            );
                            let rect = row.resp.rect;
                            if let Some(m) = mark {
                                let t = flashes
                                    .iter()
                                    .find(|(k, _)| k == &key)
                                    .map_or(9.0, |(_, t)| *t);
                                let a = flash_alpha(t);
                                if a > 0.0 {
                                    let c = if *m { p.ok } else { p.warn };
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(4),
                                        c.gamma_multiply(0.28 * a),
                                    );
                                    ui.painter().rect_stroke(
                                        rect,
                                        CornerRadius::same(4),
                                        Stroke::new(1.5, c.gamma_multiply(a)),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                if *m {
                                    row_pill(ui, rect, tr!("New"), p.ok);
                                } else {
                                    // Say plainly that the row goes away by itself.
                                    let left = (DEV_MARK_FOR.as_secs_f32() - t).ceil().max(1.0);
                                    row_pill(
                                        ui,
                                        rect,
                                        &tr!("Removed · disappears in {} s", left as u32),
                                        p.text_muted,
                                    );
                                }
                            }
                            if self.dev_scroll_to.as_ref() == Some(&key) {
                                row.resp.scroll_to_me(Some(egui::Align::Center));
                                scrolled = true;
                            }
                            if removed {
                                let resp = row.resp.on_hover_text(tr!(
                                    "This device was unplugged or is no longer seen by the system.\nIt stays here for {} seconds so you can see what changed, then it disappears by itself.\nRight-click to remove it now.",
                                    DEV_MARK_FOR.as_secs()
                                ));
                                resp.context_menu(|ui| {
                                    if ui.button(tr!("✖  Remove from list now")).clicked() {
                                        dismiss = Some(key.clone());
                                        ui.close();
                                    }
                                });
                                continue;
                            }
                            if row.resp.clicked() {
                                select = Some(key.clone());
                            }
                            if row.resp.double_clicked() {
                                open_props = Some(key.clone());
                            }
                            row.resp.context_menu(|ui| {
                                if ui.button(tr!("📝  Properties")).clicked() {
                                    open_props = Some(key.clone());
                                    ui.close();
                                }
                            });
                        }
                    }
                });
        });
        drop(groups);
        if let Some(k) = dismiss {
            self.dev_changes.retain(|c| c.key != k);
        }
        if scrolled {
            self.dev_scroll_to = None;
        }
        if let Some(k) = toggle_group
            && !self.dev_collapsed.remove(&k)
        {
            self.dev_collapsed.insert(k);
        }
        if let Some(k) = select {
            self.dev_selected = Some(k);
        }
        if let Some(k) = open_props {
            self.dev_selected = Some(k.clone());
            self.dev_props = Some((k, 0));
        }
        // Keyboard: Enter opens Properties.
        if self.dev_selected.is_some()
            && no_text_focus(ui)
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
        {
            self.dev_props = self.dev_selected.clone().map(|k| (k, 0));
        }
    }

    pub(super) fn device_window(&mut self, ctx: &egui::Context) {
        let Some((key, mut tab)) = self.dev_props.clone() else {
            return;
        };
        let Some(d) = self
            .devices
            .iter()
            .find(|d| d.key() == key)
            .or_else(|| {
                self.dev_changes
                    .iter()
                    .find(|c| c.key == key)
                    .map(|c| &c.device)
            })
            .cloned()
        else {
            self.dev_props = None;
            return;
        };
        let mut open = true;
        let mut close = false;
        egui::Window::new(tr!("Properties - {}", d.name))
            .id(egui::Id::unique("dev_props"))
            .default_pos([340.0, 110.0])
            .open(&mut open)
            .default_width(470.0)
            .collapsible(false)
            .show(ctx, |ui| {
                let p = pal(ui);
                tabs(ui, &mut tab, &[tr!("General"), tr!("Driver"), tr!("Verbose")]);
                ui.add_space(6.0);
                match tab {
                    0 => {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(d.category.icon())
                                    .size(30.0)
                                    .color(category_color(d.category)),
                            );
                            ui.label(RichText::new(&d.name).strong().size(15.0));
                        });
                        ui.add_space(8.0);
                        egui::Grid::new("dev_gen")
                            .num_columns(2)
                            .spacing([16.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new(tr!("Device type:")).color(p.text_muted));
                                ui.label(d.category.label());
                                ui.end_row();
                                ui.label(RichText::new(tr!("Manufacturer:")).color(p.text_muted));
                                ui.label(if d.manufacturer.is_empty() {
                                    tr!("Unknown")
                                } else {
                                    &d.manufacturer
                                });
                                ui.end_row();
                                ui.label(RichText::new(tr!("Location:")).color(p.text_muted));
                                ui.label(if d.location.is_empty() { "—" } else { &d.location });
                                ui.end_row();
                                ui.label(RichText::new(tr!("Connection:")).color(p.text_muted));
                                ui.label(&d.bus);
                                ui.end_row();
                            });
                        ui.add_space(10.0);
                        ui.label(tr!("Device status"));
                        card_frame(ui).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match &d.problem {
                                Some(_) => {
                                    ui.label(
                                        RichText::new(format!("⚠  {}", d.status_text()))
                                            .color(p.warn),
                                    );
                                }
                                None => {
                                    ui.label(
                                        RichText::new(format!("✔  {}", d.status_text()))
                                            .color(p.ok),
                                    );
                                }
                            }
                        });
                    }
                    1 => {
                        egui::Grid::new("dev_drv")
                            .num_columns(2)
                            .spacing([16.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(tr!("Driver (kernel module):")).color(p.text_muted),
                                );
                                ui.label(d.driver.clone().unwrap_or_else(|| tr!("None").into()));
                                ui.end_row();
                                ui.label(RichText::new(tr!("Driver version:")).color(p.text_muted));
                                ui.label(
                                    d.driver_version()
                                        .unwrap_or_else(|| tr!("Built into the kernel").into()),
                                );
                                ui.end_row();
                                ui.label(RichText::new(tr!("Driver provider:")).color(p.text_muted));
                                ui.label(tr!("Linux kernel"));
                                ui.end_row();
                            });
                        ui.add_space(8.0);
                        info_banner(
                            ui,
                            "ℹ",
                            tr!("On Linux, drivers are part of the kernel and are updated together with the system: there is usually no need to install them by hand as on Windows."),
                        );
                    }
                    _ => {
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            egui::Grid::new("dev_det")
                                .num_columns(2)
                                .striped(true)
                                .spacing([16.0, 5.0])
                                .show(ui, |ui| {
                                    for (k, v) in &d.details {
                                        ui.label(RichText::new(k).color(p.text_muted));
                                        ui.add(egui::Label::new(v).selectable(true));
                                        ui.end_row();
                                    }
                                });
                        });
                    }
                }
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.button("   OK   ").clicked() {
                        close = true;
                    }
                });
            });
        self.dev_props = if open && !close {
            Some((key, tab))
        } else {
            None
        };
    }
}
