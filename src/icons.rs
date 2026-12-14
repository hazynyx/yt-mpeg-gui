use egui::{Color32, ColorImage, Pos2, Rect, Stroke, TextureHandle, TextureOptions, Ui, Vec2};

pub const APP_ICO_BYTES: &[u8] = include_bytes!("../assets/app.ico");
pub const LOGO_PNG_BYTES: &[u8] = include_bytes!("../assets/logo.png");
pub const BANNER_BYTES: &[u8] = include_bytes!("../assets/banner.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorIcon {
    Download,
    Pause,
    Play,
    Queue,
    History,
    Settings,
    Logs,
    Refresh,
    Trash,
    Search,
    Folder,
    Video,
    Audio,
    Check,
    Plus,
    Cancel,
    Info,
    ArrowUp,
    ArrowDown,
    Copy,
    Shield,
    Link,
    Tune,
}

pub fn load_color_image_from_bytes(bytes: &[u8]) -> Result<ColorImage, String> {
    // Decode by inspecting magic bytes rather than trusting file extension
    let img =
        image::load_from_memory(bytes).map_err(|e| format!("Failed to decode image bytes: {e}"))?;
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

pub fn load_window_icon_data() -> Option<egui::IconData> {
    let img = image::load_from_memory(LOGO_PNG_BYTES)
        .or_else(|_| image::load_from_memory(APP_ICO_BYTES))
        .ok()?;
    let resized = img.resize(128, 128, image::imageops::FilterType::Lanczos3);
    let rgba = resized.to_rgba8();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width: resized.width(),
        height: resized.height(),
    })
}

pub fn load_texture_from_bytes(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
) -> Option<TextureHandle> {
    let color_img = load_color_image_from_bytes(bytes).ok()?;
    Some(ctx.load_texture(name, color_img, TextureOptions::LINEAR))
}

pub fn paint_icon(ui: &Ui, rect: Rect, icon: VectorIcon, color: Color32) {
    let p = ui.painter();
    let stroke = Stroke::new((rect.width() * 0.11).clamp(1.2, 2.4), color);
    let l = rect.left() + rect.width() * 0.16;
    let r = rect.right() - rect.width() * 0.16;
    let t = rect.top() + rect.height() * 0.16;
    let b = rect.bottom() - rect.height() * 0.16;
    let cx = rect.center().x;
    let cy = rect.center().y;
    let w = r - l;
    let h = b - t;

    match icon {
        VectorIcon::Download => {
            p.line_segment([Pos2::new(cx, t), Pos2::new(cx, t + h * 0.68)], stroke);
            p.line_segment(
                [
                    Pos2::new(cx - w * 0.25, t + h * 0.44),
                    Pos2::new(cx, t + h * 0.68),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(cx + w * 0.25, t + h * 0.44),
                    Pos2::new(cx, t + h * 0.68),
                ],
                stroke,
            );
            p.line_segment([Pos2::new(l, t + h * 0.72), Pos2::new(l, b)], stroke);
            p.line_segment([Pos2::new(l, b), Pos2::new(r, b)], stroke);
            p.line_segment([Pos2::new(r, b), Pos2::new(r, t + h * 0.72)], stroke);
        }
        VectorIcon::Pause => {
            let bw = w * 0.26;
            p.rect_filled(
                Rect::from_min_max(Pos2::new(l + w * 0.12, t), Pos2::new(l + w * 0.12 + bw, b)),
                1.5,
                color,
            );
            p.rect_filled(
                Rect::from_min_max(Pos2::new(r - w * 0.12 - bw, t), Pos2::new(r - w * 0.12, b)),
                1.5,
                color,
            );
        }
        VectorIcon::Play => {
            let pts = vec![
                Pos2::new(l + w * 0.15, t),
                Pos2::new(r - w * 0.05, cy),
                Pos2::new(l + w * 0.15, b),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        VectorIcon::Queue => {
            for frac in [0.22, 0.50, 0.78] {
                let y = t + h * frac;
                p.circle_filled(Pos2::new(l + w * 0.1, y), (w * 0.07).max(1.2), color);
                p.line_segment([Pos2::new(l + w * 0.28, y), Pos2::new(r, y)], stroke);
            }
        }
        VectorIcon::History => {
            let rad = w.min(h) * 0.48;
            p.circle_stroke(Pos2::new(cx, cy), rad, stroke);
            p.line_segment([Pos2::new(cx, cy), Pos2::new(cx, cy - rad * 0.55)], stroke);
            p.line_segment(
                [
                    Pos2::new(cx, cy),
                    Pos2::new(cx + rad * 0.45, cy + rad * 0.25),
                ],
                stroke,
            );
        }
        VectorIcon::Settings => {
            let rad_out = w.min(h) * 0.44;
            let rad_in = w.min(h) * 0.18;
            p.circle_stroke(Pos2::new(cx, cy), rad_out, stroke);
            p.circle_stroke(Pos2::new(cx, cy), rad_in, stroke);
        }
        VectorIcon::Logs => {
            p.line_segment([Pos2::new(l, t + h * 0.18), Pos2::new(cx, cy)], stroke);
            p.line_segment([Pos2::new(l, b - h * 0.18), Pos2::new(cx, cy)], stroke);
            p.line_segment(
                [
                    Pos2::new(cx + w * 0.05, b - h * 0.18),
                    Pos2::new(r, b - h * 0.18),
                ],
                stroke,
            );
        }
        VectorIcon::Refresh => {
            let rad = w.min(h) * 0.44;
            let n = 16;
            let mut pts = Vec::with_capacity(n);
            for i in 0..n {
                let ang = (i as f32 / (n - 1) as f32) * std::f32::consts::PI * 1.55 + 0.35;
                pts.push(Pos2::new(cx + rad * ang.cos(), cy + rad * ang.sin()));
            }
            p.add(egui::Shape::line(pts, stroke));
            let tip = Pos2::new(cx + rad * 0.35f32.cos(), cy + rad * 0.35f32.sin());
            p.line_segment([tip, Pos2::new(tip.x - w * 0.22, tip.y - h * 0.08)], stroke);
            p.line_segment([tip, Pos2::new(tip.x + w * 0.05, tip.y - h * 0.24)], stroke);
        }
        VectorIcon::Trash => {
            p.line_segment(
                [Pos2::new(l, t + h * 0.2), Pos2::new(r, t + h * 0.2)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(cx - w * 0.18, t), Pos2::new(cx + w * 0.18, t)],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(l + w * 0.14, t + h * 0.2),
                    Pos2::new(l + w * 0.22, b),
                ],
                stroke,
            );
            p.line_segment(
                [Pos2::new(l + w * 0.22, b), Pos2::new(r - w * 0.22, b)],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(r - w * 0.22, b),
                    Pos2::new(r - w * 0.14, t + h * 0.2),
                ],
                stroke,
            );
        }
        VectorIcon::Search => {
            let rad = w.min(h) * 0.32;
            let c = Pos2::new(l + rad + w * 0.05, t + rad + h * 0.05);
            p.circle_stroke(c, rad, stroke);
            p.line_segment(
                [
                    Pos2::new(c.x + rad * 0.72, c.y + rad * 0.72),
                    Pos2::new(r, b),
                ],
                stroke,
            );
        }
        VectorIcon::Folder => {
            let pts = vec![
                Pos2::new(l, t + h * 0.15),
                Pos2::new(l + w * 0.38, t + h * 0.15),
                Pos2::new(l + w * 0.5, t + h * 0.3),
                Pos2::new(r, t + h * 0.3),
                Pos2::new(r, b),
                Pos2::new(l, b),
                Pos2::new(l, t + h * 0.15),
            ];
            p.add(egui::Shape::line(pts, stroke));
        }
        VectorIcon::Video => {
            let box_rect = Rect::from_min_max(
                Pos2::new(l, t + h * 0.18),
                Pos2::new(l + w * 0.64, b - h * 0.18),
            );
            p.rect_stroke(box_rect, 2.0, stroke, egui::StrokeKind::Middle);
            let pts = vec![
                Pos2::new(l + w * 0.68, cy - h * 0.12),
                Pos2::new(r, t + h * 0.18),
                Pos2::new(r, b - h * 0.18),
                Pos2::new(l + w * 0.68, cy + h * 0.12),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        VectorIcon::Audio => {
            let rad = w.min(h) * 0.42;
            let n = 12;
            let mut pts = Vec::with_capacity(n);
            for i in 0..n {
                let ang = std::f32::consts::PI + (i as f32 / (n - 1) as f32) * std::f32::consts::PI;
                pts.push(Pos2::new(
                    cx + rad * ang.cos(),
                    cy + rad * ang.sin() + h * 0.08,
                ));
            }
            p.add(egui::Shape::line(pts, stroke));
            p.rect_filled(
                Rect::from_min_max(Pos2::new(l, cy), Pos2::new(l + w * 0.22, b - h * 0.05)),
                2.0,
                color,
            );
            p.rect_filled(
                Rect::from_min_max(Pos2::new(r - w * 0.22, cy), Pos2::new(r, b - h * 0.05)),
                2.0,
                color,
            );
        }
        VectorIcon::Check => {
            p.line_segment(
                [
                    Pos2::new(l, cy + h * 0.05),
                    Pos2::new(cx - w * 0.05, b - h * 0.12),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(cx - w * 0.05, b - h * 0.12),
                    Pos2::new(r, t + h * 0.12),
                ],
                stroke,
            );
        }
        VectorIcon::Plus => {
            p.line_segment([Pos2::new(cx, t), Pos2::new(cx, b)], stroke);
            p.line_segment([Pos2::new(l, cy), Pos2::new(r, cy)], stroke);
        }
        VectorIcon::Cancel => {
            p.line_segment([Pos2::new(l, t), Pos2::new(r, b)], stroke);
            p.line_segment([Pos2::new(r, t), Pos2::new(l, b)], stroke);
        }
        VectorIcon::Info => {
            let rad = w.min(h) * 0.48;
            p.circle_stroke(Pos2::new(cx, cy), rad, stroke);
            p.circle_filled(Pos2::new(cx, cy - rad * 0.42), (w * 0.07).max(1.2), color);
            p.line_segment(
                [
                    Pos2::new(cx, cy - rad * 0.12),
                    Pos2::new(cx, cy + rad * 0.5),
                ],
                stroke,
            );
        }
        VectorIcon::ArrowUp => {
            p.line_segment([Pos2::new(cx, t), Pos2::new(cx, b)], stroke);
            p.line_segment([Pos2::new(l + w * 0.15, cy), Pos2::new(cx, t)], stroke);
            p.line_segment([Pos2::new(r - w * 0.15, cy), Pos2::new(cx, t)], stroke);
        }
        VectorIcon::ArrowDown => {
            p.line_segment([Pos2::new(cx, t), Pos2::new(cx, b)], stroke);
            p.line_segment([Pos2::new(l + w * 0.15, cy), Pos2::new(cx, b)], stroke);
            p.line_segment([Pos2::new(r - w * 0.15, cy), Pos2::new(cx, b)], stroke);
        }
        VectorIcon::Copy => {
            let back = Rect::from_min_max(Pos2::new(l + w * 0.25, t), Pos2::new(r, b - h * 0.25));
            let front = Rect::from_min_max(Pos2::new(l, t + h * 0.25), Pos2::new(r - w * 0.25, b));
            p.rect_stroke(back, 1.5, stroke, egui::StrokeKind::Middle);
            p.rect_stroke(front, 1.5, stroke, egui::StrokeKind::Middle);
        }
        VectorIcon::Shield => {
            let pts = vec![
                Pos2::new(cx, t),
                Pos2::new(r, t + h * 0.18),
                Pos2::new(r - w * 0.08, cy + h * 0.18),
                Pos2::new(cx, b),
                Pos2::new(l + w * 0.08, cy + h * 0.18),
                Pos2::new(l, t + h * 0.18),
                Pos2::new(cx, t),
            ];
            p.add(egui::Shape::line(pts, stroke));
        }
        VectorIcon::Link => {
            let left_box = Rect::from_min_max(
                Pos2::new(l, cy - h * 0.22),
                Pos2::new(cx + w * 0.1, cy + h * 0.22),
            );
            let right_box = Rect::from_min_max(
                Pos2::new(cx - w * 0.1, cy - h * 0.22),
                Pos2::new(r, cy + h * 0.22),
            );
            p.rect_stroke(left_box, h * 0.2, stroke, egui::StrokeKind::Middle);
            p.rect_stroke(right_box, h * 0.2, stroke, egui::StrokeKind::Middle);
        }
        VectorIcon::Tune => {
            for (idx, knob_x) in [0.35_f32, 0.7, 0.45].iter().enumerate() {
                let y = t + h * (0.2 + idx as f32 * 0.3);
                let kx = l + w * knob_x;
                p.line_segment([Pos2::new(l, y), Pos2::new(r, y)], stroke);
                p.circle_filled(Pos2::new(kx, y), (w * 0.13).max(1.8), color);
            }
        }
    }
}

pub fn icon_widget(ui: &mut Ui, icon: VectorIcon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_icon(ui, rect, icon, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_assets_decode_regardless_of_extension() {
        assert!(load_color_image_from_bytes(LOGO_PNG_BYTES).is_ok());
        assert!(load_color_image_from_bytes(BANNER_BYTES).is_ok());
        assert!(load_color_image_from_bytes(APP_ICO_BYTES).is_ok());
        assert!(load_window_icon_data().is_some());
    }
}
