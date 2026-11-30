//! "Prestazioni": live graphs of CPU, memory, disk and network (last 60 seconds),
//! per-core usage and the processes using the most CPU.

use super::*;

/// Top of the chart for a byte rate: a round number above the peak, at least 1 MB/s.
fn rate_scale(values: &[&std::collections::VecDeque<f32>]) -> f32 {
    let peak = values
        .iter()
        .flat_map(|v| v.iter())
        .fold(0.0f32, |a, b| a.max(*b));
    let mut top = 1024.0 * 1024.0;
    while top < peak * 1.1 {
        top *= 2.0;
    }
    top
}

#[allow(clippy::too_many_arguments)]
fn chart_card(
    ui: &mut Ui,
    width: f32,
    glyph: &str,
    title: &str,
    value: &str,
    detail: &str,
    series: &[(&std::collections::VecDeque<f32>, Color32)],
    max: f32,
) {
    let p = pal(ui);
    card_frame(ui).show(ui, |ui| {
        ui.set_width(width - 22.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(glyph).size(18.0).color(series[0].1));
                ui.label(RichText::new(title).strong().size(14.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(value).size(16.0).strong().color(series[0].1));
                });
            });
            ui.label(RichText::new(detail).small().color(p.text_muted));
            ui.add_space(4.0);
            line_chart(ui, 110.0, series, max);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr!("60 seconds")).small().color(p.text_muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(tr!("now")).small().color(p.text_muted));
                });
            });
        });
    });
}

impl WinPanApp {
    pub(super) fn page_perf(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let Some(sampler) = &self.perf else {
            ui.spinner();
            return;
        };
        let s = sampler.snapshot();
        let paused = sampler.is_paused();
        let sub = if paused {
            tr!("Updating paused (Space to resume)").to_string()
        } else {
            tr!(
                "Updated every second · {} processes · load average {} {} {}",
                s.procs,
                format!("{:.2}", s.load[0]),
                format!("{:.2}", s.load[1]),
                format!("{:.2}", s.load[2])
            )
        };
        page_header(ui, "📈", IC_GREEN, tr!("Performance"), &sub);
        if s.samples == 0 {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr!("Collecting the first data…"));
            });
            return;
        }
        let last = |q: &std::collections::VecDeque<f32>| q.back().copied().unwrap_or(0.0);
        let cpu_c = IC_BLUE;
        let mem_c = IC_PURPLE;
        let disk_r = IC_GREEN;
        let disk_w = IC_ORANGE;
        let net_rx = IC_TEAL;
        let net_tx = IC_YELLOW;

        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                card_grid(ui, 4, 360.0, |ui, i, w| {
                    match i {
                        0 => chart_card(
                            ui,
                            w,
                            "🔲",
                            tr!("Processor (CPU)"),
                            &format!("{:.0} %", last(&s.cpu)),
                            &tr!("{} logical cores", s.cores.len()),
                            &[(&s.cpu, cpu_c)],
                            100.0,
                        ),
                        1 => chart_card(
                            ui,
                            w,
                            "🗐",
                            tr!("Memory"),
                            &format!("{:.0} %", last(&s.mem)),
                            &tr!(
                                "{} in use of {}{}",
                                human_size(s.mem_used),
                                human_size(s.mem_total),
                                if s.swap_total > 0 {
                                    tr!(
                                        " · swap {} of {}",
                                        human_size(s.swap_used),
                                        human_size(s.swap_total)
                                    )
                                } else {
                                    String::new()
                                }
                            ),
                            &[(&s.mem, mem_c)],
                            100.0,
                        ),
                        2 => chart_card(
                            ui,
                            w,
                            "🖴",
                            tr!("Disk"),
                            &perf::rate_label(last(&s.disk_read) + last(&s.disk_write)),
                            &tr!(
                                "Read {} · Write {}",
                                perf::rate_label(last(&s.disk_read)),
                                perf::rate_label(last(&s.disk_write))
                            ),
                            &[(&s.disk_read, disk_r), (&s.disk_write, disk_w)],
                            rate_scale(&[&s.disk_read, &s.disk_write]),
                        ),
                        _ => chart_card(
                            ui,
                            w,
                            "🖧",
                            tr!("Network"),
                            &perf::rate_label(last(&s.net_rx) + last(&s.net_tx)),
                            &tr!(
                                "Receive {} · Send {}",
                                perf::rate_label(last(&s.net_rx)),
                                perf::rate_label(last(&s.net_tx))
                            ),
                            &[(&s.net_rx, net_rx), (&s.net_tx, net_tx)],
                            rate_scale(&[&s.net_rx, &s.net_tx]),
                        ),
                    }
                    false
                });

                ui.add_space(4.0);
                ui.label(RichText::new(tr!("Usage per core")).size(15.0).strong());
                ui.add_space(4.0);
                card_frame(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let n = s.cores.len().max(1);
                    let per_row = ((ui.available_width() + 8.0) / 110.0).floor().max(1.0) as usize;
                    let bar_w = ((ui.available_width() - 8.0 * (per_row as f32 - 1.0))
                        / per_row as f32)
                        .floor();
                    for start in (0..n).step_by(per_row) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for (i, v) in s.cores.iter().enumerate().skip(start).take(per_row) {
                                ui.vertical(|ui| {
                                    ui.set_width(bar_w);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("CPU {i}"))
                                                .small()
                                                .color(p.text_muted),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!("{v:.0} %")).small(),
                                                );
                                            },
                                        );
                                    });
                                    let (r, _) =
                                        ui.allocate_exact_size(vec2(bar_w, 8.0), Sense::hover());
                                    ui.painter()
                                        .rect_filled(r, CornerRadius::same(3), p.usage_bg);
                                    let f = Rect::from_min_size(
                                        r.min,
                                        vec2(r.width() * (v / 100.0).clamp(0.0, 1.0), r.height()),
                                    );
                                    ui.painter().rect_filled(f, CornerRadius::same(3), cpu_c);
                                });
                            }
                        });
                        ui.add_space(4.0);
                    }
                });

                ui.add_space(10.0);
                ui.label(
                    RichText::new(tr!("Processes using the most resources"))
                        .size(15.0)
                        .strong(),
                );
                ui.label(
                    RichText::new(tr!("100 % = one processor core fully used"))
                        .small()
                        .color(p.text_muted),
                );
                ui.add_space(4.0);
                let widths = [
                    col_width(
                        ui,
                        tr!("Name"),
                        s.top.iter().map(|t| t.name.as_str()),
                        0.0,
                        260.0,
                    ),
                    col_width(ui, "PID", ["4194304"], 0.0, 100.0),
                    col_width(ui, "CPU", ["100,0 %"], 60.0, 160.0),
                ];
                let [w_name, w_pid, w_cpu] = widths;
                content_frame(ui).show(ui, |ui| {
                    sized_table(ui, "procs", &widths)
                        .striped(true)
                        .vscroll(false)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(Column::initial(w_name).clip(true))
                        .column(Column::initial(w_pid).clip(true))
                        .column(Column::initial(w_cpu).clip(true))
                        .column(Column::remainder().at_least(80.0).clip(true))
                        .header(ROW_H, |mut h| {
                            for t in [tr!("Name"), "PID", "CPU", tr!("Memory")] {
                                h.col(|ui| {
                                    ui.strong(t);
                                });
                            }
                        })
                        .body(|body| {
                            body.rows(ROW_H, s.top.len(), |mut row| {
                                let t = &s.top[row.index()];
                                row.col(|ui| {
                                    ui.label(&t.name);
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(t.pid.to_string()).color(p.text_muted));
                                });
                                row.col(|ui| {
                                    usage_bar(ui, t.cpu / 100.0, 46.0, p);
                                    ui.label(crate::i18n::decimals(format!("{:.1} %", t.cpu)));
                                });
                                row.col(|ui| {
                                    ui.label(human_size(t.mem));
                                });
                            });
                        });
                });
            });
    }
}
