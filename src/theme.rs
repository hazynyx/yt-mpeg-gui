use crate::config::ThemeAccent;
use egui::{Color32, CornerRadius, Stroke, Style, Visuals};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg_app: Color32,
    pub bg_header: Color32,
    pub bg_card: Color32,
    pub bg_input: Color32,
    pub bg_hover: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub success: Color32,
    pub success_bg: Color32,
    pub warning: Color32,
    pub warning_bg: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
}

impl ThemePalette {
    pub fn for_accent(theme: ThemeAccent) -> Self {
        let (accent, accent_soft, accent_border) = match theme {
            ThemeAccent::DarkCyan => (
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(14, 52, 82),
                Color32::from_rgb(2, 132, 199),
            ),
            ThemeAccent::DarkPurple => (
                Color32::from_rgb(167, 139, 250),
                Color32::from_rgb(46, 26, 84),
                Color32::from_rgb(124, 58, 237),
            ),
            ThemeAccent::DarkEmerald => (
                Color32::from_rgb(52, 211, 153),
                Color32::from_rgb(12, 58, 45),
                Color32::from_rgb(16, 185, 129),
            ),
        };

        Self {
            bg_app: Color32::from_rgb(16, 18, 22),
            bg_header: Color32::from_rgb(12, 14, 18),
            bg_card: Color32::from_rgb(24, 27, 34),
            bg_input: Color32::from_rgb(13, 15, 19),
            bg_hover: Color32::from_rgb(36, 40, 50),
            border: Color32::from_rgb(46, 52, 64),
            text_primary: Color32::from_rgb(232, 238, 246),
            text_muted: Color32::from_rgb(148, 163, 184),
            accent,
            accent_soft,
            accent_border,
            success: Color32::from_rgb(52, 211, 153),
            success_bg: Color32::from_rgb(15, 56, 42),
            warning: Color32::from_rgb(251, 191, 36),
            warning_bg: Color32::from_rgb(66, 44, 12),
            danger: Color32::from_rgb(248, 113, 113),
            danger_bg: Color32::from_rgb(68, 22, 26),
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: ThemeAccent) -> ThemePalette {
    let p = ThemePalette::for_accent(theme);
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.window_fill = p.bg_app;
    visuals.panel_fill = p.bg_app;
    visuals.faint_bg_color = p.bg_card;
    visuals.extreme_bg_color = p.bg_input;
    visuals.code_bg_color = p.bg_input;

    visuals.widgets.noninteractive.bg_fill = p.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(30, 34, 42);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(30, 34, 42);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

    visuals.widgets.hovered.bg_fill = p.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent_border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
    visuals.hyperlink_color = p.accent;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);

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
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(12))
}
