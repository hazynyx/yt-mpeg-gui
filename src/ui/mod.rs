pub mod downloader;
pub mod history;
pub mod logs;
pub mod queue;
pub mod settings;
pub mod updater;

use crate::icons::{paint_icon, VectorIcon};
use crate::theme::ThemePalette;
use egui::{
    Color32, CornerRadius, Response, RichText, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetType,
};

pub fn icon_button(
    ui: &mut Ui,
    icon: VectorIcon,
    label: &str,
    p: &ThemePalette,
    accent_fill: Option<Color32>,
) -> Response {
    icon_button_colored(ui, icon, label, p, accent_fill, None)
}

pub fn icon_button_colored(
    ui: &mut Ui,
    icon: VectorIcon,
    label: &str,
    p: &ThemePalette,
    accent_fill: Option<Color32>,
    fg_override: Option<Color32>,
) -> Response {
    icon_button_sized(ui, icon, label, p, accent_fill, fg_override, None)
}

pub fn icon_button_sized(
    ui: &mut Ui,
    icon: VectorIcon,
    label: &str,
    p: &ThemePalette,
    accent_fill: Option<Color32>,
    fg_override: Option<Color32>,
    exact_width: Option<f32>,
) -> Response {
    let text_color = fg_override.unwrap_or_else(|| {
        if accent_fill.is_some() {
            Color32::WHITE
        } else {
            p.text_primary
        }
    });

    let font_id = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font_id, text_color);
    let icon_size = 14.0;
    let gap = if label.is_empty() { 0.0 } else { 7.0 };
    let pad_x = 12.0;
    let pad_y = 7.0;
    let content_w = icon_size + gap + galley.size().x;
    let desired_size = Vec2::new(
        exact_width.unwrap_or(pad_x * 2.0 + content_w),
        (galley.size().y.max(icon_size) + pad_y * 2.0).max(32.0),
    );

    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let bg = if let Some(base) = accent_fill {
            if !enabled {
                base.gamma_multiply(0.32)
            } else if response.is_pointer_button_down_on() {
                base.gamma_multiply(0.86)
            } else if response.hovered() {
                base.gamma_multiply(1.12)
            } else {
                base
            }
        } else if !enabled {
            p.bg_input
        } else if response.is_pointer_button_down_on() {
            p.accent_soft
        } else if response.hovered() {
            p.bg_hover
        } else {
            p.bg_card_alt
        };

        let border_col = if !enabled {
            p.border
        } else if response.hovered() {
            p.accent_border
        } else if accent_fill.is_some() {
            Color32::TRANSPARENT
        } else {
            p.border
        };

        ui.painter().rect(
            rect,
            CornerRadius::same(8),
            bg,
            Stroke::new(1.0_f32, border_col),
            egui::StrokeKind::Middle,
        );

        let fg = if enabled {
            text_color
        } else {
            p.text_muted.gamma_multiply(0.8)
        };

        let start_x = if exact_width.is_some() {
            rect.center().x - content_w * 0.5
        } else {
            rect.left() + pad_x
        };
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(start_x + icon_size * 0.5, rect.center().y),
            Vec2::splat(icon_size),
        );
        paint_icon(ui, icon_rect, icon, fg);

        if !label.is_empty() {
            let text_pos = egui::pos2(
                icon_rect.right() + gap,
                rect.center().y - galley.size().y * 0.5,
            );
            let text_galley = ui.painter().layout_no_wrap(
                label.to_string(),
                egui::TextStyle::Button.resolve(ui.style()),
                fg,
            );
            ui.painter().galley(text_pos, text_galley, fg);
        }
    }
    if ui.is_enabled() {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn section_header(ui: &mut Ui, icon: VectorIcon, title: &str, p: &ThemePalette) {
    ui.horizontal(|ui| {
        crate::icons::icon_widget(ui, icon, 15.0, p.accent);
        ui.label(
            RichText::new(title)
                .size(13.5)
                .strong()
                .color(p.text_primary),
        );
    });
}

pub fn dot_status_pill(
    ui: &mut Ui,
    text: &str,
    dot_color: Color32,
    fg: Color32,
    bg: Color32,
    border: Color32,
) -> Response {
    let font_id = egui::FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font_id, fg);
    let dot_d = 6.0;
    let gap = 6.0;
    let pad = Vec2::new(9.0, 4.0);
    let desired = Vec2::new(
        pad.x * 2.0 + dot_d + gap + galley.size().x,
        (galley.size().y + pad.y * 2.0).max(22.0),
    );
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            CornerRadius::same(11),
            bg,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Middle,
        );
        let dot_center = egui::pos2(rect.left() + pad.x + dot_d * 0.5, rect.center().y);
        ui.painter()
            .circle_filled(dot_center, dot_d * 0.5, dot_color);
        let text_pos = egui::pos2(
            dot_center.x + dot_d * 0.5 + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
    }
    resp
}

pub fn segmented_toggle<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
    p: &ThemePalette,
    accent_selected: bool,
) -> bool {
    let mut changed = false;
    let font_id = egui::FontId::proportional(11.5);
    let mut seg_widths = Vec::with_capacity(options.len());
    for &(_, label) in options {
        let galley =
            ui.painter()
                .layout_no_wrap(label.to_string(), font_id.clone(), p.text_primary);
        seg_widths.push(galley.size().x + 18.0);
    }
    let gap = 2.0_f32;
    let total_inner_w =
        seg_widths.iter().sum::<f32>() + gap * (options.len().saturating_sub(1) as f32);

    egui::Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(total_inner_w, 24.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (&(val, label), &seg_w) in options.iter().zip(seg_widths.iter()) {
                        let selected = *current == val;
                        let fg = if selected {
                            if accent_selected {
                                p.accent_on
                            } else {
                                p.text_primary
                            }
                        } else {
                            p.text_muted
                        };
                        let galley =
                            ui.painter()
                                .layout_no_wrap(label.to_string(), font_id.clone(), fg);
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(seg_w, 24.0), Sense::click());
                        if ui.is_rect_visible(rect) {
                            let bg = if selected {
                                if accent_selected {
                                    p.accent
                                } else {
                                    p.bg_hover
                                }
                            } else if resp.hovered() {
                                p.bg_card_alt
                            } else {
                                Color32::TRANSPARENT
                            };
                            if bg != Color32::TRANSPARENT {
                                ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
                            }
                            let text_pos = rect.center() - galley.size() * 0.5;
                            ui.painter().galley(text_pos, galley, fg);
                        }
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        if resp.clicked() && !selected {
                            *current = val;
                            changed = true;
                        }
                    }
                },
            );
        });
    changed
}

pub fn toggle_chip(ui: &mut Ui, checked: &mut bool, label: &str, p: &ThemePalette) -> Response {
    let font_id = egui::FontId::proportional(11.5);
    let fg = if *checked {
        p.text_primary
    } else {
        p.text_muted
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, fg);
    let box_sz = 14.0;
    let gap = 7.0;
    let pad_x = 10.0;
    let desired = Vec2::new(pad_x * 2.0 + box_sz + gap + galley.size().x, 26.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *checked = !*checked;
    }
    if ui.is_rect_visible(rect) {
        let bg = if *checked {
            p.accent_soft.gamma_multiply(0.55)
        } else if resp.hovered() {
            p.bg_card_alt
        } else {
            p.bg_input
        };
        let border = if resp.hovered() {
            p.accent_border
        } else if *checked {
            p.accent_border.gamma_multiply(0.6)
        } else {
            p.border
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(7),
            bg,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Middle,
        );

        let cb_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + pad_x + box_sz * 0.5, rect.center().y),
            Vec2::splat(box_sz),
        );
        if *checked {
            ui.painter()
                .rect_filled(cb_rect, CornerRadius::same(4), p.accent);
            paint_icon(ui, cb_rect.shrink(2.0), VectorIcon::Check, p.accent_on);
        } else {
            ui.painter().rect(
                cb_rect,
                CornerRadius::same(4),
                p.bg_card_alt,
                Stroke::new(1.0_f32, p.border_subtle),
                egui::StrokeKind::Middle,
            );
        }

        let text_pos = egui::pos2(
            cb_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn status_badge(
    ui: &mut Ui,
    text: &str,
    fg: Color32,
    bg: Color32,
    border: Color32,
) -> Response {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(text).size(11.0).strong().color(fg))
                    .selectable(false),
            );
        })
        .response
}

pub fn themed_progress_bar(
    ui: &mut Ui,
    fraction: f32,
    width: f32,
    height: f32,
    text: Option<&str>,
    p: &ThemePalette,
) -> Response {
    let frac = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let size = Vec2::new(width.max(24.0), height.max(6.0));
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());

    response.widget_info(|| {
        let mut info = if let Some(lbl) = text {
            WidgetInfo::labeled(WidgetType::ProgressIndicator, ui.is_enabled(), lbl)
        } else {
            WidgetInfo::new(WidgetType::ProgressIndicator)
        };
        info.value = Some((frac as f64 * 100.0).floor());
        info
    });

    if ui.is_rect_visible(rect) {
        let radius = (rect.height() * 0.5).min(6.0);
        let cr = CornerRadius::same(radius.round() as u8);
        let track_bg = p.bg_card_alt;

        ui.painter().rect(
            rect,
            cr,
            track_bg,
            Stroke::new(1.0_f32, p.border),
            egui::StrokeKind::Middle,
        );

        if frac > 0.0 {
            let inner = rect.shrink(1.0);
            if inner.width() > 0.0 && inner.height() > 0.0 {
                let fill_w = (inner.width() * frac).max(inner.height().min(inner.width()));
                let fill_rect =
                    egui::Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height()));
                let fill_cr = CornerRadius::same((radius - 1.0).max(1.0).round() as u8);
                let fill_col = if frac >= 1.0 { p.success } else { p.accent };
                ui.painter()
                    .with_clip_rect(inner)
                    .rect_filled(fill_rect, fill_cr, fill_col);
            }
        }

        if let Some(lbl) = text {
            let font_size = (rect.height() * 0.65).clamp(10.0, 12.0);
            let font_id = egui::FontId::proportional(font_size);
            let txt_col = if frac > 0.5 || !p.is_light {
                Color32::WHITE
            } else {
                p.text_primary
            };
            let galley = ui
                .painter()
                .layout_no_wrap(lbl.to_string(), font_id, txt_col);
            let pos = rect.center() - galley.size() * 0.5;
            ui.painter()
                .with_clip_rect(rect)
                .galley(pos, galley, txt_col);
        }
    }

    response
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec <= 0.0 {
        return "-- MB/s".to_string();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    if bytes_per_sec >= MB {
        format!("{:.1} MB/s", bytes_per_sec / MB)
    } else if bytes_per_sec >= KB {
        format!("{:.1} KB/s", bytes_per_sec / KB)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

pub fn format_duration(secs: u64) -> String {
    if secs == 0 {
        return "--:--".to_string();
    }
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn format_views(views: u64) -> String {
    if views == 0 {
        return "Online Media".to_string();
    }
    let s = views.to_string();
    let mut out = String::new();
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    format!("{formatted} views")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ThemeAccent;

    #[test]
    fn themed_progress_bar_allocates_exact_dimensions_and_clamps_bounds() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::for_accent(ThemeAccent::DarkPurple);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 200.0),
            )),
            ..Default::default()
        };

        let mut rects = Vec::new();
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for &val in &[0.0_f32, 0.5, 1.0, -0.5, 1.5, f32::NAN] {
                    let resp = themed_progress_bar(ui, val, 136.0, 11.0, None, &palette);
                    rects.push(resp.rect);
                }
            });
        });

        assert_eq!(rects.len(), 6);
        for r in rects {
            assert!(
                (r.width() - 136.0).abs() < 0.5,
                "expected width 136.0, got {}",
                r.width()
            );
            assert!(
                (r.height() - 11.0).abs() < 0.5,
                "expected height 11.0, got {}",
                r.height()
            );
        }
    }
}
