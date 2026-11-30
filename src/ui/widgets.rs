//! Reusable widgets shared by all pages.

use super::*;

pub(super) fn parent_of(n: Node) -> Option<Node> {
    match n {
        Node::Root => None,
        Node::SystemTools | Node::Storage | Node::ServicesApps => Some(Node::Root),
        Node::Scheduler
        | Node::EventViewer
        | Node::Shares
        | Node::LocalUsers
        | Node::Perf
        | Node::Devices => Some(Node::SystemTools),
        Node::EventLog(_) => Some(Node::EventViewer),
        Node::Users | Node::Groups => Some(Node::LocalUsers),
        Node::DiskMgmt => Some(Node::Storage),
        Node::Services => Some(Node::ServicesApps),
    }
}

pub(super) fn ancestors(n: Node) -> Vec<Node> {
    let mut v = vec![];
    let mut cur = parent_of(n);
    while let Some(p) = cur {
        v.push(p);
        cur = parent_of(p);
    }
    v
}

pub(super) fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

pub(super) fn icon_label(ui: &mut Ui, icon: RichText, text: RichText) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(icon);
        ui.label(text)
    })
    .inner
}

pub(super) fn no_text_focus(ui: &Ui) -> bool {
    ui.ctx().memory(|m| m.focused().is_none())
}

pub(super) struct TreeRow {
    pub resp: egui::Response,
    pub toggle: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn tree_row(
    ui: &mut Ui,
    depth: usize,
    expander: Option<bool>,
    glyph: &str,
    color: Color32,
    label: &str,
    selected: bool,
    badge: Option<(&str, Color32)>,
    count: Option<usize>,
) -> TreeRow {
    tree_row_ex(
        ui, depth, expander, glyph, color, label, selected, badge, count, false,
    )
}

/// A full-width tree row with expander arrow, colored icon, label and optional badge/count,
/// highlighted on hover and selection like the Windows tree view.
#[allow(clippy::too_many_arguments)]
pub(super) fn tree_row_ex(
    ui: &mut Ui,
    depth: usize,
    expander: Option<bool>,
    glyph: &str,
    color: Color32,
    label: &str,
    selected: bool,
    badge: Option<(&str, Color32)>,
    count: Option<usize>,
    dim: bool,
) -> TreeRow {
    let p = pal(ui);
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW_H), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(4), p.sel_bg);
        painter.rect_filled(
            Rect::from_min_size(rect.min + vec2(0.0, 5.0), vec2(3.0, ROW_H - 10.0)),
            CornerRadius::same(2),
            p.accent,
        );
    } else if resp.hovered() {
        painter.rect_filled(
            rect,
            CornerRadius::same(4),
            ui.visuals().widgets.hovered.weak_bg_fill,
        );
    }
    let text_color = if dim {
        p.text_muted
    } else {
        ui.visuals().text_color()
    };
    let mut x = rect.min.x + 6.0 + depth as f32 * 16.0;
    let cy = rect.center().y;
    let mut toggle = false;
    if let Some(open) = expander {
        let arrow_rect = Rect::from_center_size(egui::pos2(x + 6.0, cy), vec2(16.0, ROW_H));
        let ar = ui.interact(arrow_rect, resp.id.with("arrow"), Sense::click());
        toggle = ar.clicked();
        let arrow_color = if ar.hovered() {
            text_color
        } else {
            p.text_muted
        };
        ui.painter().text(
            egui::pos2(x + 6.0, cy),
            Align2::CENTER_CENTER,
            if open { "⏷" } else { "⏵" },
            FontId::proportional(11.0),
            arrow_color,
        );
    }
    x += 16.0;
    let painter = ui.painter();
    painter.text(
        egui::pos2(x + 8.0, cy),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(14.0),
        color,
    );
    x += 22.0;
    let galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(13.5), text_color);
    let text_w = galley.size().x;
    let clip = painter.with_clip_rect(rect.intersect(ui.clip_rect()));
    clip.galley(
        egui::pos2(x, cy - galley.size().y / 2.0),
        galley,
        text_color,
    );
    if dim {
        clip.hline(x..=x + text_w, cy, Stroke::new(1.0, p.text_muted));
    }
    x += text_w + 6.0;
    if let Some(n) = count {
        clip.text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            format!("({n})"),
            FontId::proportional(12.0),
            p.text_muted,
        );
        x += 30.0;
    }
    if let Some((g, c)) = badge {
        clip.text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            g,
            FontId::proportional(13.0),
            c,
        );
    }
    TreeRow { resp, toggle }
}

pub(super) fn page_header(ui: &mut Ui, glyph: &str, color: Color32, title: &str, subtitle: &str) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        ui.label(RichText::new(glyph).size(30.0).color(color));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(title).size(20.0).strong());
            ui.label(RichText::new(subtitle).color(p.text_muted));
        });
    });
    ui.add_space(8.0);
}

pub(super) fn card_frame(ui: &Ui) -> egui::Frame {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(10))
}

/// White (or dark) area holding tables and trees, like the content pane of an MMC snap-in.
pub(super) fn content_frame(ui: &Ui) -> egui::Frame {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.content)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(4))
}

pub(super) fn clickable_card(
    ui: &mut Ui,
    width: f32,
    height: f32,
    add: impl FnOnce(&mut Ui),
) -> egui::Response {
    let p = pal(ui);
    let resp = card_frame(ui)
        .show(ui, |ui| {
            ui.set_width(width - 22.0);
            ui.set_min_height(height);
            add(ui);
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::same(6),
            Stroke::new(1.5, p.accent),
            egui::StrokeKind::Inside,
        );
    }
    resp
}

/// Lays out `count` cards in as many columns as fit (each at least `min_w` wide).
/// Returns the index of the clicked card.
pub(super) fn card_grid(
    ui: &mut Ui,
    count: usize,
    min_w: f32,
    mut card: impl FnMut(&mut Ui, usize, f32) -> bool,
) -> Option<usize> {
    let gap = 12.0;
    let avail = ui.available_width();
    let cols = (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, count.max(1));
    let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let mut clicked = None;
    for start in (0..count).step_by(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in start..(start + cols).min(count) {
                if card(ui, i, w) {
                    clicked = Some(i);
                }
            }
        });
        ui.add_space(gap - 4.0);
    }
    clicked
}

pub(super) fn status_card(
    ui: &mut Ui,
    width: f32,
    glyph: &str,
    color: Color32,
    title: &str,
    text: &str,
) -> egui::Response {
    clickable_card(ui, width, 52.0, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(glyph).size(26.0).color(color));
            ui.vertical(|ui| {
                ui.label(RichText::new(title).strong());
                ui.label(text);
            });
        });
    })
}

pub(super) fn tile(
    ui: &mut Ui,
    width: f32,
    glyph: &str,
    color: Color32,
    title: &str,
    desc: &str,
) -> egui::Response {
    let muted = pal(ui).text_muted;
    clickable_card(ui, width, 44.0, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(glyph).size(28.0).color(color));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).strong().size(14.5));
                ui.label(RichText::new(desc).color(muted));
            });
        });
    })
}

pub(super) fn tabs(ui: &mut Ui, current: &mut usize, names: &[&str]) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        for (i, n) in names.iter().enumerate() {
            let sel = *current == i;
            let r = ui.add(
                egui::Button::new(if sel {
                    RichText::new(*n).strong()
                } else {
                    RichText::new(*n)
                })
                .frame_when_inactive(false)
                .min_size(vec2(70.0, 26.0)),
            );
            if sel {
                let y = r.rect.bottom() + 1.0;
                ui.painter().line_segment(
                    [
                        egui::pos2(r.rect.left() + 8.0, y),
                        egui::pos2(r.rect.right() - 8.0, y),
                    ],
                    Stroke::new(2.5, p.accent),
                );
            }
            if r.clicked() {
                *current = i;
            }
        }
    });
    ui.separator();
}

pub(super) fn search_box(ui: &mut Ui, text: &mut String, hint: &str, width: f32) {
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(format!("🔍  {hint}"))
            .desired_width(width),
    );
    if !text.is_empty() && ui.small_button("✖").on_hover_text(tr!("Clear")).clicked() {
        text.clear();
    }
}

pub(super) fn chip(ui: &mut Ui, glyph: &str, color: Color32, text: &str) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            icon_label(ui, RichText::new(glyph).color(color), RichText::new(text));
        });
}

pub(super) fn status_dot(ui: &mut Ui, s: &Service, p: &Palette) {
    let color = match s.active_state.as_str() {
        "failed" => p.error,
        "activating" | "deactivating" | "reloading" => p.warn,
        _ if s.sub_state == "exited" => p.info,
        "active" => p.ok,
        _ => p.text_muted.gamma_multiply(0.6),
    };
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
}

pub(super) fn usage_bar(ui: &mut Ui, used: f32, width: f32, p: &Palette) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
    ui.painter()
        .rect_filled(r, CornerRadius::same(3), p.usage_bg);
    let color = if used > 0.9 {
        p.error
    } else if used > 0.75 {
        p.warn
    } else {
        p.part_primary
    };
    let fill = Rect::from_min_size(r.min, vec2(r.width() * used.clamp(0.0, 1.0), r.height()));
    ui.painter().rect_filled(fill, CornerRadius::same(3), color);
}

pub(super) fn free_fraction(v: &Volume) -> Option<f32> {
    let avail = v.fsavail?;
    let total = v.fsused.map(|u| u + avail).unwrap_or(v.size).max(1);
    Some(avail as f32 / total as f32)
}

pub(super) fn legend(ui: &mut Ui, color: Color32, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(2), color);
    ui.label(text);
    ui.add_space(10.0);
}

pub(super) fn segment_color(v: &Volume, p: &Palette) -> Color32 {
    if v.fstype == "crypto_LUKS" || v.fstype == "LVM2_member" || !v.children.is_empty() {
        p.part_special
    } else {
        p.part_primary
    }
}

/// One row of the graphical disk map: info box on the left, partitions on the right.
pub(super) fn disk_row(ui: &mut Ui, d: &Disk, selected: Option<&str>) -> Option<String> {
    let p = pal(ui);
    let height = 82.0;
    let width = ui.available_width().max(400.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let text_color = ui.visuals().text_color();
    let font = FontId::proportional(12.0);
    let bold = FontId::proportional(13.5);
    let radius = CornerRadius::same(4);

    // Left info box.
    let info = Rect::from_min_size(rect.min, vec2(160.0, height));
    painter.rect_filled(info, radius, p.header_band);
    painter.rect_stroke(
        info,
        radius,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let (glyph, label) = if d.volume.name.starts_with("sr") {
        ("💿", format!("CD-ROM {}", d.index))
    } else if d.removable {
        ("🔌", tr!("Disk {}", d.index))
    } else {
        ("🖴", tr!("Disk {}", d.index))
    };
    painter.text(
        info.min + vec2(8.0, 8.0),
        Align2::LEFT_TOP,
        glyph,
        FontId::proportional(15.0),
        IC_PURPLE,
    );
    painter.text(
        info.min + vec2(30.0, 8.0),
        Align2::LEFT_TOP,
        label,
        bold.clone(),
        text_color,
    );
    let lines = [
        d.kind_label().to_string(),
        human_size(d.volume.size),
        if d.model.is_empty() {
            tr!("Online").to_string()
        } else {
            d.model.clone()
        },
    ];
    let info_clip = painter.with_clip_rect(info.shrink(2.0));
    for (i, t) in lines.into_iter().enumerate() {
        info_clip.text(
            info.min + vec2(8.0, 28.0 + i as f32 * 16.0),
            Align2::LEFT_TOP,
            t,
            font.clone(),
            if i == 2 { p.text_muted } else { text_color },
        );
    }
    let resp = ui.interact(info, ui.scope_id().with(("disk", d.index)), Sense::hover());
    resp.on_hover_text(tr!(
        "{}\nModel: {}\nSerial: {}\nConnection: {}\nPartition table: {}\nWrite-protected: {}",
        d.volume.path,
        d.model,
        d.serial,
        d.transport,
        d.table,
        if d.readonly { tr!("Yes") } else { tr!("No") }
    ));

    // Partitions.
    let segs = d.segments();
    let area = Rect::from_min_max(egui::pos2(info.max.x + 4.0, rect.min.y), rect.max);
    let total: u64 = segs
        .iter()
        .map(|s| match s {
            Segment::Part(v) => v.size,
            Segment::Free(n) => *n,
        })
        .sum::<u64>()
        .max(1);
    let min_w = 96.0_f32.min(area.width() / segs.len().max(1) as f32);
    let flexible = area.width() - min_w * segs.len() as f32;
    let mut x = area.min.x;
    let mut clicked = None;
    for (i, s) in segs.iter().enumerate() {
        let size = match s {
            Segment::Part(v) => v.size,
            Segment::Free(n) => *n,
        };
        let w = min_w + flexible.max(0.0) * size as f32 / total as f32;
        let r = Rect::from_min_size(egui::pos2(x, area.min.y), vec2(w - 4.0, height));
        x += w;
        let (stripe, title, l2, l3, path, free) = match s {
            Segment::Part(v) => (
                segment_color(v, p),
                v.title(),
                format!("{} {}", human_size(v.size), v.fs_display()),
                v.status(),
                Some(v.path.clone()),
                free_fraction(v),
            ),
            Segment::Free(n) => (
                p.unallocated,
                tr!("Unallocated").to_string(),
                human_size(*n),
                String::new(),
                None,
                None,
            ),
        };
        let seg_resp = path
            .as_ref()
            .map(|_| ui.interact(r, ui.scope_id().with(("seg", d.index, i)), Sense::click()));
        let hovered = seg_resp.as_ref().is_some_and(|r| r.hovered());
        let is_sel = path.is_some() && path.as_deref() == selected;
        let bg = if is_sel {
            p.sel_bg
        } else if hovered {
            ui.visuals().widgets.hovered.weak_bg_fill
        } else {
            p.content
        };
        let painter = ui.painter_at(rect);
        painter.rect_filled(r, radius, bg);
        painter.rect_stroke(
            r,
            radius,
            Stroke::new(
                if is_sel { 1.5 } else { 1.0 },
                if is_sel { p.accent } else { p.border },
            ),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(
            Rect::from_min_size(r.min, vec2(r.width(), 7.0)),
            CornerRadius {
                nw: 4,
                ne: 4,
                sw: 0,
                se: 0,
            },
            stripe,
        );
        let clip = painter.with_clip_rect(r.shrink(3.0));
        clip.text(
            r.min + vec2(8.0, 14.0),
            Align2::LEFT_TOP,
            title,
            bold.clone(),
            text_color,
        );
        clip.text(
            r.min + vec2(8.0, 33.0),
            Align2::LEFT_TOP,
            l2,
            font.clone(),
            text_color,
        );
        clip.text(
            r.min + vec2(8.0, 49.0),
            Align2::LEFT_TOP,
            l3,
            font.clone(),
            p.text_muted,
        );
        if let Some(free) = free {
            let bar = Rect::from_min_size(
                r.min + vec2(8.0, 68.0),
                vec2((r.width() - 16.0).max(0.0), 5.0),
            );
            clip.rect_filled(bar, CornerRadius::same(2), p.usage_bg);
            let used = Rect::from_min_size(bar.min, vec2(bar.width() * (1.0 - free), bar.height()));
            clip.rect_filled(used, CornerRadius::same(2), stripe);
        }
        if let Some(resp) = seg_resp {
            let resp = resp.on_hover_text(tr!("Click to select"));
            if resp.clicked() {
                clicked = path;
            }
        }
    }
    clicked
}

pub(super) fn event_details(ui: &mut Ui, ev: &Event) {
    let p = pal(ui);
    card_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(ui.available_height());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(ev.level.icon())
                    .size(18.0)
                    .color(level_color(ev.level, p)),
            );
            ui.label(
                RichText::new(tr!("Event — {}", ev.source))
                    .strong()
                    .size(14.5),
            );
        });
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(p.content)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(&ev.message).selectable(true).wrap());
                    });
                ui.add_space(8.0);
                let k = |t: &str| RichText::new(t).color(p.text_muted);
                egui::Grid::new("ev_grid")
                    .num_columns(4)
                    .spacing([16.0, 5.0])
                    .show(ui, |ui| {
                        ui.label(k(tr!("Log:")));
                        ui.label("journald");
                        ui.label(k(tr!("Source:")));
                        ui.label(&ev.source);
                        ui.end_row();
                        ui.label(k(tr!("Date and time:")));
                        ui.label(&ev.time);
                        ui.label(k(tr!("Unit:")));
                        ui.label(&ev.unit);
                        ui.end_row();
                        ui.label(k(tr!("Level:")));
                        ui.label(RichText::new(ev.level.label()).color(level_color(ev.level, p)));
                        ui.label(k("PID:"));
                        ui.label(&ev.pid);
                        ui.end_row();
                        ui.label(k(tr!("Computer:")));
                        ui.label(&ev.host);
                        ui.end_row();
                    });
                ui.add_space(4.0);
                egui::CollapsingHeader::new(tr!("All fields (technical details)")).show(ui, |ui| {
                    egui::Grid::new("ev_fields")
                        .num_columns(2)
                        .striped(true)
                        .show(ui, |ui| {
                            for (k, v) in &ev.fields {
                                ui.label(RichText::new(k).monospace().color(p.text_muted));
                                ui.add(egui::Label::new(v).selectable(true).wrap());
                                ui.end_row();
                            }
                        });
                });
            });
    });
}

pub(super) fn list_box(ui: &mut Ui, id: &str, items: &[String]) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.content)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(6.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt(id)
                .max_height(140.0)
                .show(ui, |ui| {
                    if items.is_empty() {
                        ui.label(RichText::new(tr!("(none)")).color(p.text_muted));
                    }
                    for i in items {
                        icon_label(ui, RichText::new("⚙").color(IC_GRAY), RichText::new(i));
                    }
                });
        });
}

pub(super) fn info_banner(ui: &mut Ui, glyph: &str, text: &str) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.banner_bg)
        .stroke(Stroke::new(1.0, p.banner_border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(glyph).size(15.0));
                ui.add(egui::Label::new(text).wrap());
            });
        });
}

pub(super) fn error_box(ui: &mut Ui, title: &str, msg: &str) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.error_bg)
        .stroke(Stroke::new(1.0, p.error_border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("✖  {title}")).strong().color(p.error));
            ui.add_space(4.0);
            ui.add(egui::Label::new(msg).wrap());
        });
}

/// Width of `text` in the body font, in points.
pub(super) fn text_width(ui: &Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.ctx().fonts_mut(|f| {
        f.layout_no_wrap(text.to_string(), font, Color32::WHITE)
            .size()
            .x
    })
}

/// Width a column needs to show its header and its longest value in full:
/// `extra` is room for an icon or bar in front of the text, `max` keeps one very long
/// value from eating the whole table (it is then cut, with the full text on hover).
pub(super) fn col_width<'a>(
    ui: &Ui,
    header: &str,
    values: impl IntoIterator<Item = &'a str>,
    extra: f32,
    max: f32,
) -> f32 {
    let mut w = text_width(ui, header) + 4.0;
    let mut seen = HashSet::new();
    for v in values {
        if seen.insert(v) {
            w = w.max(text_width(ui, v) + extra);
        }
    }
    (w + 16.0).min(max).ceil()
}

/// A table whose columns were sized from its content. The table keeps the same id (so
/// its scroll position and selection never jump); when the measured widths change, only
/// its column widths are reset to the new measurements.
pub(super) fn sized_table<'a>(
    ui: &'a mut Ui,
    name: &'static str,
    widths: &[f32],
) -> TableBuilder<'a> {
    let key = ui.scope_id().with(("table_widths", name));
    let q: Vec<i32> = widths.iter().map(|w| (*w / 4.0).round() as i32).collect();
    let changed = ui.data_mut(|d| {
        let prev = d.get_temp::<Vec<i32>>(key);
        d.insert_temp(key, q.clone());
        prev.is_some_and(|p| p != q)
    });
    let tb = TableBuilder::new(ui).id_salt(name);
    if changed {
        tb.reset();
    }
    tb
}

/// A small colored label at the right end of a row ("New", "Removed").
pub(super) fn row_pill(ui: &Ui, row: Rect, text: &str, color: Color32) {
    let font = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let size = galley.size() + vec2(14.0, 4.0);
    let r = Rect::from_min_size(
        egui::pos2(row.right() - size.x - 8.0, row.center().y - size.y / 2.0),
        size,
    );
    ui.painter().rect_filled(r, CornerRadius::same(8), color);
    ui.painter()
        .galley(r.min + vec2(7.0, 2.0), galley, Color32::WHITE);
}

/// Line chart with a soft fill under the first series, like the Task Manager graphs.
/// `max` is the value at the top of the chart.
pub(super) fn line_chart(
    ui: &mut Ui,
    height: f32,
    series: &[(&std::collections::VecDeque<f32>, Color32)],
    max: f32,
) {
    let p = pal(ui);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(4), p.content);
    let grid = Stroke::new(1.0, p.border.gamma_multiply(0.7));
    for i in 1..4 {
        let y = rect.top() + rect.height() * i as f32 / 4.0;
        painter.hline(rect.x_range(), y, grid);
    }
    for i in 1..6 {
        let x = rect.left() + rect.width() * i as f32 / 6.0;
        painter.vline(x, rect.y_range(), grid);
    }
    let n = crate::perf::HISTORY;
    let max = max.max(f32::EPSILON);
    for (si, (data, color)) in series.iter().enumerate() {
        if data.len() < 2 {
            continue;
        }
        let start = n - data.len();
        let pts: Vec<egui::Pos2> = data
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let x = rect.left() + rect.width() * (start + i) as f32 / (n - 1) as f32;
                let y = rect.bottom() - rect.height() * (v / max).clamp(0.0, 1.0);
                egui::pos2(x, y)
            })
            .collect();
        if si == 0 {
            let mut mesh = egui::Mesh::default();
            let fill = color.gamma_multiply(0.22);
            for w in pts.windows(2) {
                let base = mesh.vertices.len() as u32;
                mesh.colored_vertex(w[0], fill);
                mesh.colored_vertex(w[1], fill);
                mesh.colored_vertex(egui::pos2(w[1].x, rect.bottom()), fill);
                mesh.colored_vertex(egui::pos2(w[0].x, rect.bottom()), fill);
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base, base + 2, base + 3);
            }
            painter.add(egui::Shape::mesh(mesh));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(1.6, *color)));
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
}

/// Opens a folder or file with the desktop's default application.
pub(super) fn open_with_desktop(path: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| tr!("Cannot open {}: {}", path, e))
}

/// Header cell that sorts the table when clicked.
pub(super) fn sort_header<T: PartialEq + Copy>(
    ui: &mut Ui,
    title: &str,
    col: T,
    current: (T, bool),
    clicked: &mut Option<T>,
) {
    let arrow = if col == current.0 {
        if current.1 { "  ⏶" } else { "  ⏷" }
    } else {
        ""
    };
    if ui
        .add(egui::Button::new(RichText::new(format!("{title}{arrow}")).strong()).frame(false))
        .on_hover_text(tr!("Click to sort"))
        .clicked()
    {
        *clicked = Some(col);
    }
}

/// Fits measured column widths into the table's width, leaving the flexible column at
/// least `flex_min`. When space is short the secondary columns give way first (down to
/// about half), then the first (most important) one.
pub(super) fn fit_widths<const N: usize>(ui: &Ui, w: [f32; N], flex_min: f32) -> [f32; N] {
    let mins = w.map(|x| (x * 0.55).max(56.0).min(x));
    fit_widths_min(ui, w, flex_min, mins)
}

/// Like [`fit_widths`] with an explicit minimum per column (equal to the width for
/// columns that must never be cut, such as sizes and percentages).
pub(super) fn fit_widths_min<const N: usize>(
    ui: &Ui,
    mut w: [f32; N],
    flex_min: f32,
    mins: [f32; N],
) -> [f32; N] {
    let gap = ui.spacing().item_spacing.x;
    // Room for the frame margin and the vertical scroll bar.
    let avail = ui.available_width() - gap * (N as f32 + 1.0) - 20.0;
    let mut excess = w.iter().sum::<f32>() + flex_min - avail;
    if excess <= 0.0 {
        return w;
    }
    let room: f32 = (1..N).map(|i| (w[i] - mins[i]).max(0.0)).sum();
    if room > 0.0 {
        let k = (excess / room).min(1.0);
        for i in 1..N {
            w[i] -= (w[i] - mins[i]).max(0.0) * k;
        }
        excess -= room * k;
    }
    if excess > 0.0 && N > 0 {
        let f0 = mins[0].max(w[0] * 0.6).min(w[0]);
        w[0] -= excess.min(w[0] - f0);
    }
    w.map(f32::floor)
}

/// "mar 2026-12-01 06:12:01 CET" (systemd) → "01/12/2026 06:12", like Windows shows dates.
pub(super) fn short_date(s: &str) -> String {
    let mut it = s.split_whitespace();
    let parts: Vec<&str> = it.by_ref().take(3).collect();
    let (date, time) = match parts.as_slice() {
        [_, d, t] if d.len() == 10 && d.as_bytes()[4] == b'-' => (*d, *t),
        [d, t, ..] if d.len() == 10 && d.as_bytes()[4] == b'-' => (*d, *t),
        _ => return s.to_string(),
    };
    let (y, rest) = date.split_at(4);
    let (m, d) = (&rest[1..3], &rest[4..6]);
    format!("{d}/{m}/{y} {}", time.get(..5).unwrap_or(time))
}

#[cfg(test)]
mod tests {
    use super::short_date;

    #[test]
    fn systemd_dates_become_windows_style() {
        assert_eq!(
            short_date("mar 2026-12-01 06:12:01 CET"),
            "01/12/2026 06:12"
        );
        assert_eq!(
            short_date("Tue 2026-12-01 06:12:01 UTC"),
            "01/12/2026 06:12"
        );
        assert_eq!(short_date("—"), "—");
    }
}
