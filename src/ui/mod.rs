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
    let icon_color = if accent_fill.is_some() {
        Color32::WHITE
    } else {
        p.text_primary
    };
    let text_color = if accent_fill.is_some() {
        Color32::WHITE
    } else {
        p.text_primary
    };

    let font_id = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font_id, text_color);
    let icon_size = 14.0;
    let gap = if label.is_empty() { 0.0 } else { 6.0 };
    let pad_x = 10.0;
    let pad_y = 6.0;
    let desired_size = Vec2::new(
        pad_x * 2.0 + icon_size + gap + galley.size().x,
        (galley.size().y.max(icon_size) + pad_y * 2.0).max(28.0),
    );

    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let bg = if let Some(base) = accent_fill {
            if !enabled {
                base.gamma_multiply(0.35)
            } else if response.is_pointer_button_down_on() {
                base.gamma_multiply(0.85)
            } else if response.hovered() {
                base.gamma_multiply(1.15)
            } else {
                base
            }
        } else if !enabled {
            Color32::from_rgb(24, 26, 32)
        } else if response.is_pointer_button_down_on() {
            p.accent_soft
        } else if response.hovered() {
            p.bg_hover
        } else {
            Color32::from_rgb(32, 36, 44)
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
            CornerRadius::same(5),
            bg,
            Stroke::new(1.0_f32, border_col),
            egui::StrokeKind::Middle,
        );

        let fg = if enabled {
            icon_color
        } else {
            p.text_muted.gamma_multiply(0.6)
        };

        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + pad_x + icon_size * 0.5, rect.center().y),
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
    response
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
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(text).size(11.5).strong().color(fg))
                    .selectable(false),
            );
        })
        .response
}

pub fn clickable_badge(
    ui: &mut Ui,
    text: &str,
    fg: Color32,
    bg: Color32,
    border: Color32,
) -> Response {
    let font_id = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id.clone(), fg);
    let pad = Vec2::new(10.0, 5.0);
    let desired = galley.size() + pad * 2.0;
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            bg.gamma_multiply(1.25)
        } else {
            bg
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(12),
            fill,
            Stroke::new(1.0_f32, if response.hovered() { fg } else { border }),
            egui::StrokeKind::Middle,
        );
        let text_pos = rect.center() - galley.size() * 0.5;
        ui.painter().galley(text_pos, galley, fg);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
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
    let size = Vec2::new(width.max(24.0), height.max(8.0));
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
        let track_bg = Color32::from_rgb(28, 32, 42);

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
                let fill_col = if frac >= 1.0 {
                    Color32::from_rgb(22, 138, 78)
                } else {
                    p.accent_border
                };
                ui.painter()
                    .with_clip_rect(inner)
                    .rect_filled(fill_rect, fill_cr, fill_col);
            }
        }

        if let Some(lbl) = text {
            let font_size = (rect.height() * 0.65).clamp(10.0, 12.5);
            let font_id = egui::FontId::proportional(font_size);
            let galley = ui
                .painter()
                .layout_no_wrap(lbl.to_string(), font_id, Color32::WHITE);
            let pos = rect.center() - galley.size() * 0.5;
            ui.painter()
                .with_clip_rect(rect)
                .galley(pos, galley, Color32::WHITE);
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
