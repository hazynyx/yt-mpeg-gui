use crate::config::ThemeAccent;
use egui::{Color32, CornerRadius, Stroke, Style, Visuals};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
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
        let (accent, accent_on, accent_soft, accent_border, cta_primary, cta_primary_on) =
            match theme {
                ThemeAccent::DarkCyan => (
                    Color32::from_rgb(56, 189, 248),
                    Color32::from_rgb(0, 53, 74),
                    Color32::from_rgb(16, 46, 68),
                    Color32::from_rgb(56, 189, 248),
                    Color32::from_rgb(52, 211, 153),
                    Color32::from_rgb(0, 56, 37),
                ),
                ThemeAccent::DarkPurple => (
                    Color32::from_rgb(167, 139, 250),
                    Color32::from_rgb(38, 18, 72),
                    Color32::from_rgb(44, 28, 78),
                    Color32::from_rgb(139, 92, 246),
                    Color32::from_rgb(52, 211, 153),
                    Color32::from_rgb(0, 56, 37),
                ),
                ThemeAccent::DarkEmerald => (
                    Color32::from_rgb(52, 211, 153),
                    Color32::from_rgb(0, 56, 37),
                    Color32::from_rgb(13, 52, 42),
                    Color32::from_rgb(16, 185, 129),
                    Color32::from_rgb(56, 189, 248),
                    Color32::from_rgb(0, 53, 74),
                ),
            };

        Self {
            bg_app: Color32::from_rgb(16, 19, 27),
            bg_sidebar: Color32::from_rgb(11, 14, 22),
            bg_header: Color32::from_rgb(11, 14, 22),
            bg_card: Color32::from_rgb(24, 27, 36),
            bg_card_alt: Color32::from_rgb(28, 31, 40),
            bg_input: Color32::from_rgb(11, 14, 22),
            bg_hover: Color32::from_rgb(39, 42, 50),
            border: Color32::from_rgb(38, 44, 59),
            border_subtle: Color32::from_rgb(50, 58, 74),
            text_primary: Color32::from_rgb(224, 226, 238),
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
    let mut visuals = Visuals::dark();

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
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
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
