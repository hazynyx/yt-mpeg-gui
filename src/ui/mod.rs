pub mod downloader;
pub mod history;
pub mod logs;
pub mod queue;
pub mod settings;
pub mod updater;

use crate::icons::{paint_icon, VectorIcon};
use crate::theme::ThemePalette;
use egui::{Color32, CornerRadius, Response, RichText, Sense, Stroke, Ui, Vec2};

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
