use crate::config::ThemeAccent;
use egui::{Color32, CornerRadius, Stroke, Style, Visuals};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_light: bool,
    pub bg_app: Color32,
    pub bg_sidebar: Color32,
    pub bg_header: Color32,
    pub bg_card: Color32,
    pub bg_card_alt: Color32,
    pub bg_input: Color32,
    pub bg_hover: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub text_dim: Color32,
    pub accent: Color32,
    pub accent_on: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub cta_primary: Color32,
    pub cta_primary_on: Color32,
    pub success: Color32,
    pub success_bg: Color32,
    pub warning: Color32,
    pub warning_bg: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
}

impl ThemePalette {
    pub fn for_accent(theme: ThemeAccent) -> Self {
        if theme == ThemeAccent::LightSlate {
            return Self {
                is_light: true,
                bg_app: Color32::from_rgb(242, 245, 250),
                bg_sidebar: Color32::from_rgb(232, 237, 246),
                bg_header: Color32::from_rgb(235, 240, 248),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_card_alt: Color32::from_rgb(241, 245, 252),
                bg_input: Color32::from_rgb(248, 250, 253),
                bg_hover: Color32::from_rgb(226, 232, 244),
                border: Color32::from_rgb(203, 213, 225),
                border_subtle: Color32::from_rgb(180, 192, 208),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_muted: Color32::from_rgb(71, 85, 105),
                text_dim: Color32::from_rgb(100, 116, 139),
                accent: Color32::from_rgb(2, 132, 199),
                accent_on: Color32::WHITE,
                accent_soft: Color32::from_rgb(219, 239, 254),
                accent_border: Color32::from_rgb(14, 165, 233),
                cta_primary: Color32::from_rgb(5, 150, 105),
                cta_primary_on: Color32::WHITE,
                success: Color32::from_rgb(5, 150, 105),
                success_bg: Color32::from_rgb(220, 252, 231),
                warning: Color32::from_rgb(180, 83, 9),
                warning_bg: Color32::from_rgb(254, 243, 199),
                danger: Color32::from_rgb(220, 38, 38),
                danger_bg: Color32::from_rgb(254, 226, 226),
            };
        }

        #[allow(clippy::type_complexity)]
        let (
            bg_app,
            bg_sidebar,
            bg_card,
            bg_card_alt,
            bg_hover,
            border,
            accent,
            accent_on,
            accent_soft,
            accent_border,
            cta_primary,
            cta_primary_on,
        ) = match theme {
            ThemeAccent::DarkCyan => (
                Color32::from_rgb(16, 19, 27),
                Color32::from_rgb(11, 14, 22),
                Color32::from_rgb(24, 27, 36),
                Color32::from_rgb(28, 31, 40),
                Color32::from_rgb(39, 42, 50),
                Color32::from_rgb(38, 44, 59),
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(0, 53, 74),
                Color32::from_rgb(16, 46, 68),
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(52, 211, 153),
                Color32::from_rgb(0, 56, 37),
            ),
            ThemeAccent::DarkPurple => (
                Color32::from_rgb(18, 16, 29),
                Color32::from_rgb(13, 11, 22),
                Color32::from_rgb(26, 23, 40),
                Color32::from_rgb(32, 28, 48),
                Color32::from_rgb(44, 38, 66),
                Color32::from_rgb(50, 44, 74),
                Color32::from_rgb(167, 139, 250),
                Color32::from_rgb(38, 18, 72),
                Color32::from_rgb(46, 28, 82),
                Color32::from_rgb(139, 92, 246),
                Color32::from_rgb(52, 211, 153),
                Color32::from_rgb(0, 56, 37),
            ),
            ThemeAccent::DarkEmerald => (
                Color32::from_rgb(13, 21, 19),
                Color32::from_rgb(9, 15, 14),
                Color32::from_rgb(19, 30, 27),
                Color32::from_rgb(24, 37, 33),
                Color32::from_rgb(32, 49, 44),
                Color32::from_rgb(35, 56, 49),
                Color32::from_rgb(52, 211, 153),
                Color32::from_rgb(0, 56, 37),
                Color32::from_rgb(13, 52, 42),
                Color32::from_rgb(16, 185, 129),
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(0, 53, 74),
            ),
            ThemeAccent::DarkRose => (
                Color32::from_rgb(23, 16, 21),
                Color32::from_rgb(17, 11, 15),
                Color32::from_rgb(33, 23, 30),
                Color32::from_rgb(40, 28, 36),
                Color32::from_rgb(54, 36, 48),
                Color32::from_rgb(64, 42, 56),
                Color32::from_rgb(251, 113, 133),
                Color32::from_rgb(68, 12, 26),
                Color32::from_rgb(70, 24, 39),
                Color32::from_rgb(244, 63, 94),
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(0, 53, 74),
            ),
            ThemeAccent::DarkAmber => (
                Color32::from_rgb(22, 18, 14),
                Color32::from_rgb(16, 13, 10),
                Color32::from_rgb(32, 26, 20),
                Color32::from_rgb(39, 32, 25),
                Color32::from_rgb(52, 42, 32),
                Color32::from_rgb(64, 52, 38),
                Color32::from_rgb(251, 191, 36),
                Color32::from_rgb(62, 38, 0),
                Color32::from_rgb(66, 44, 12),
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(52, 211, 153),
                Color32::from_rgb(0, 56, 37),
            ),
            ThemeAccent::DarkIndigo => (
                Color32::from_rgb(14, 19, 32),
                Color32::from_rgb(10, 14, 24),
                Color32::from_rgb(21, 28, 46),
                Color32::from_rgb(26, 35, 56),
                Color32::from_rgb(35, 47, 74),
                Color32::from_rgb(44, 58, 90),
                Color32::from_rgb(96, 165, 250),
                Color32::from_rgb(12, 38, 78),
                Color32::from_rgb(24, 48, 88),
                Color32::from_rgb(59, 130, 246),
                Color32::from_rgb(45, 212, 191),
                Color32::from_rgb(0, 54, 48),
            ),
            ThemeAccent::DarkTeal => (
                Color32::from_rgb(13, 22, 24),
                Color32::from_rgb(9, 16, 18),
                Color32::from_rgb(20, 32, 35),
                Color32::from_rgb(25, 40, 44),
                Color32::from_rgb(34, 52, 58),
                Color32::from_rgb(38, 60, 66),
                Color32::from_rgb(45, 212, 191),
                Color32::from_rgb(0, 54, 48),
                Color32::from_rgb(14, 54, 52),
                Color32::from_rgb(20, 184, 166),
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(0, 53, 74),
            ),
            ThemeAccent::LightSlate => unreachable!(),
        };

        Self {
            is_light: false,
            bg_app,
            bg_sidebar,
            bg_header: bg_sidebar,
            bg_card,
            bg_card_alt,
            bg_input: bg_sidebar,
            bg_hover,
            border,
            border_subtle: Color32::from_rgb(
                border.r().saturating_add(16),
                border.g().saturating_add(16),
                border.b().saturating_add(16),
            ),
            text_primary: Color32::from_rgb(228, 232, 242),
            text_muted: Color32::from_rgb(148, 163, 184),
            text_dim: Color32::from_rgb(100, 116, 139),
            accent,
            accent_on,
            accent_soft,
            accent_border,
            cta_primary,
            cta_primary_on,
            success: Color32::from_rgb(69, 223, 164),
            success_bg: Color32::from_rgb(14, 48, 38),
            warning: Color32::from_rgb(255, 193, 118),
            warning_bg: Color32::from_rgb(62, 42, 16),
            danger: Color32::from_rgb(248, 113, 113),
            danger_bg: Color32::from_rgb(68, 22, 26),
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: ThemeAccent) -> ThemePalette {
    let p = ThemePalette::for_accent(theme);
    let mut style = Style::default();
    let mut visuals = if p.is_light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.window_fill = p.bg_card;
    visuals.panel_fill = p.bg_app;
    visuals.faint_bg_color = p.bg_card;
    visuals.extreme_bg_color = p.bg_input;
    visuals.code_bg_color = p.bg_input;

    visuals.widgets.noninteractive.bg_fill = p.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = p.bg_card_alt;
    visuals.widgets.inactive.weak_bg_fill = p.bg_card_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = p.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent_border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
    visuals.hyperlink_color = p.accent;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_corner_radius = CornerRadius::same(10);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size.y = 26.0;
    ctx.set_style(style);
    p
}

pub fn card_frame(p: &ThemePalette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
}

pub fn card_frame_compact(p: &ThemePalette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(11))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_roundtrip_and_build_valid_palettes() {
        assert_eq!(ThemeAccent::all().len(), 8);
        for &t in ThemeAccent::all() {
            assert_eq!(ThemeAccent::from_str_lossy(t.as_str()), t);
            let p = ThemePalette::for_accent(t);
            assert_eq!(p.is_light, t == ThemeAccent::LightSlate);
            assert_ne!(p.bg_app, p.accent);
            assert_ne!(p.text_primary, p.bg_card);
        }
    }
}
