//! Disk Management (read only).

use super::*;

impl WinPanApp {
    pub(super) fn page_disks(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let total: u64 = self.disks.iter().map(|d| d.volume.size).sum();
        let sub = tr!(
            "{} disks · {} total · read only",
            self.disks.len(),
            human_size(total)
        );
        page_header(ui, "🖴", IC_PURPLE, tr!("Disk Management"), &sub);
        info_banner(
            ui,
            "🔒",
            tr!(
                "Read-only mode: WinPan shows disks and partitions but never formats, partitions or mounts anything."
            ),
        );
        ui.add_space(6.0);
        if let Some(e) = &self.disks_error {
            error_box(ui, tr!("Cannot read the disks"), e);
            return;
        }
        if !self.disks_loaded {
            ui.spinner();
            return;
        }
        let widths = *self.disk_widths.get_or_insert_with(|| {
            let vols = disks::flat_volumes(&self.disks);
            let layout = |v: &Volume| match v.kind.as_str() {
                "lvm" => "LVM",
                "crypt" => tr!("Encrypted"),
                _ => tr!("Simple"),
            };
            let fs: Vec<String> = vols.iter().map(|v| v.fs_display()).collect();
            let titles: Vec<String> = vols.iter().map(|v| v.title()).collect();
            let cap: Vec<String> = vols.iter().map(|v| human_size(v.size)).collect();
            let avail: Vec<String> = vols
                .iter()
                .map(|v| v.fsavail.map(human_size).unwrap_or_default())
                .collect();
            [
                col_width(
                    ui,
                    tr!("Volume"),
                    titles.iter().map(String::as_str),
                    22.0,
                    280.0,
                ),
                col_width(
                    ui,
                    tr!("Layout"),
                    vols.iter().map(|v| layout(v)),
                    0.0,
                    160.0,
                ),
                col_width(ui, tr!("Type"), [tr!("Basic")], 0.0, 100.0),
                col_width(
                    ui,
                    tr!("File system"),
                    fs.iter().map(String::as_str),
                    0.0,
                    180.0,
                ),
                col_width(
                    ui,
                    tr!("Capacity"),
                    cap.iter().map(String::as_str),
                    0.0,
                    140.0,
                ),
                col_width(
                    ui,
                    tr!("Free space"),
                    avail.iter().map(String::as_str),
                    0.0,
                    140.0,
                ),
                col_width(ui, tr!("% free"), ["100 %"], 52.0, 160.0),
            ]
        });
        let disks = std::mem::take(&mut self.disks);
        let mut clicked: Option<String> = None;
        let show_map = self.disk_show_map;
        let show_list = self.disk_show_list;
        let selected = self.disk_selected.clone();

        let map = |ui: &mut Ui, clicked: &mut Option<String>| {
            content_frame(ui).show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("disk_map_scroll")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        for d in &disks {
                            if let Some(c) = disk_row(ui, d, selected.as_deref()) {
                                *clicked = Some(c);
                            }
                            ui.add_space(8.0);
                        }
                        ui.horizontal(|ui| {
                            legend(ui, p.unallocated, tr!("Unallocated"));
                            legend(ui, p.part_primary, tr!("Primary partition"));
                            legend(ui, p.part_special, tr!("Encrypted / LVM"));
                        });
                    });
            });
        };

        if show_map && show_list {
            egui::Panel::bottom("disk_map")
                .resizable(true)
                .default_size(ui.available_height() * 0.55)
                .frame(egui::Frame::new().inner_margin(egui::Margin {
                    left: 0,
                    right: 0,
                    top: 8,
                    bottom: 0,
                }))
                .show(ui, |ui| map(ui, &mut clicked));
        } else if show_map {
            map(ui, &mut clicked);
        }

        if show_list {
            let vols = disks::flat_volumes(&disks);
            content_frame(ui).show(ui, |ui| {
                let w = widths;
                let widths = fit_widths_min(
                    ui,
                    w,
                    120.0,
                    [
                        140f32.min(w[0]),
                        56f32.min(w[1]),
                        44f32.min(w[2]),
                        60f32.min(w[3]),
                        w[4],
                        w[5],
                        w[6],
                    ],
                );
                let [w_vol, w_layout, w_type, w_fs, w_cap, w_avail, w_free] = widths;
                sized_table(ui, "disk", &widths)
                    .striped(true)
                    .resizable(true)
                    .sense(Sense::click())
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(Column::initial(w_vol).at_least(80.0).clip(true))
                    .column(Column::initial(w_layout).at_least(40.0).clip(true))
                    .column(Column::initial(w_type).at_least(40.0).clip(true))
                    .column(Column::initial(w_fs).at_least(50.0).clip(true))
                    .column(
                        Column::remainder()
                            .at_least(110.0)
                            .clip(true)
                            .resizable(false),
                    )
                    .column(Column::initial(w_cap).at_least(50.0).clip(true))
                    .column(Column::initial(w_avail).at_least(50.0).clip(true))
                    .column(Column::initial(w_free).at_least(60.0).clip(true))
                    .header(ROW_H, |mut h| {
                        for t in [
                            tr!("Volume"),
                            tr!("Layout"),
                            tr!("Type"),
                            tr!("File system"),
                            tr!("Status"),
                            tr!("Capacity"),
                            tr!("Free space"),
                            tr!("% free"),
                        ] {
                            h.col(|ui| {
                                ui.strong(t);
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(ROW_H, vols.len(), |mut row| {
                            let v = vols[row.index()];
                            row.set_selected(selected.as_deref() == Some(v.path.as_str()));
                            row.col(|ui| {
                                icon_label(
                                    ui,
                                    RichText::new("▰").color(segment_color(v, p)),
                                    RichText::new(v.title()),
                                )
                                .on_hover_text(format!("{}\nUUID: {}", v.path, v.uuid));
                            });
                            row.col(|ui| {
                                ui.label(match v.kind.as_str() {
                                    "lvm" => "LVM",
                                    "crypt" => tr!("Encrypted"),
                                    _ => tr!("Simple"),
                                });
                            });
                            row.col(|ui| {
                                ui.label(tr!("Basic"));
                            });
                            row.col(|ui| {
                                ui.label(v.fs_display());
                            });
                            row.col(|ui| {
                                let st = v.status();
                                ui.label(&st).on_hover_text(&st);
                            });
                            row.col(|ui| {
                                ui.label(human_size(v.size));
                            });
                            row.col(|ui| {
                                ui.label(v.fsavail.map(human_size).unwrap_or_default());
                            });
                            row.col(|ui| {
                                if let Some(free) = free_fraction(v) {
                                    usage_bar(ui, 1.0 - free, 46.0, p);
                                    ui.label(format!("{:.0} %", free * 100.0));
                                }
                            });
                            if row.response().clicked() {
                                clicked = Some(v.path.clone());
                            }
                        });
                    });
            });
        }
        self.disks = disks;
        if let Some(c) = clicked {
            self.disk_selected = Some(c);
        }
    }
}
