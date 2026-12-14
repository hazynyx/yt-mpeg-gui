use crate::icons::{icon_widget, VectorIcon};
use crate::theme::{card_frame_compact, ThemePalette};
use crate::ui::{
    dot_status_pill, icon_button, icon_button_colored, section_header, themed_progress_bar,
};
use crate::updater::{
    relaunch_self_and_exit, ComponentStatus, FullUpdateSnapshot, UpdateComponent, APP_VERSION,
};
use egui::{Color32, RichText, TextureHandle, Ui, Vec2};

pub enum UpdaterAction {
    CheckAll,
    UpdateSingle(UpdateComponent),
    UpdateAllOutdated,
    CancelUpdates,
    ToggleStartupCheck(bool),
}

#[derive(Debug, Clone, Default)]
pub struct ComponentProgress {
    pub percent: f32,
    pub status: String,
    pub speed_info: String,
    pub result_message: String,
    pub failed: bool,
}

pub struct UpdaterState {
    pub snapshot: FullUpdateSnapshot,
    pub is_checking: bool,
    pub is_updating: bool,
    pub check_startup: bool,
    pub restart_required: bool,
    pub ytdlp_prog: ComponentProgress,
    pub ffmpeg_prog: ComponentProgress,
    pub app_prog: ComponentProgress,
    pub summary_notice: String,
    pub banner_texture: Option<TextureHandle>,
}

impl UpdaterState {
    pub fn new(check_startup: bool) -> Self {
        Self {
            snapshot: FullUpdateSnapshot::default(),
            is_checking: false,
            is_updating: false,
            check_startup,
            restart_required: false,
            ytdlp_prog: ComponentProgress::default(),
            ffmpeg_prog: ComponentProgress::default(),
            app_prog: ComponentProgress::default(),
            summary_notice: String::new(),
            banner_texture: None,
        }
    }

    pub fn progress_mut(&mut self, c: UpdateComponent) -> &mut ComponentProgress {
        match c {
            UpdateComponent::Ytdlp => &mut self.ytdlp_prog,
            UpdateComponent::Ffmpeg => &mut self.ffmpeg_prog,
            UpdateComponent::App => &mut self.app_prog,
        }
    }
}

pub fn render_updater_tab(
    ui: &mut Ui,
    state: &mut UpdaterState,
    p: &ThemePalette,
) -> Option<UpdaterAction> {
    render_updater_tab_inner(ui, state, p).0
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
struct UpdaterLayoutMetrics {
    toolbar_rect: egui::Rect,
    cards_rect: egui::Rect,
    about_rect: egui::Rect,
}

#[derive(Debug, Clone, Copy, Default)]
struct UpdaterRowHeight {
    max_natural_h: f32,
}

fn render_updater_tab_inner(
    ui: &mut Ui,
    state: &mut UpdaterState,
    p: &ThemePalette,
) -> (Option<UpdaterAction>, UpdaterLayoutMetrics) {
    let mut action: Option<UpdaterAction> = None;
    let total_w = ui.available_width();

    // Restart banner if app binary was replaced
    if state.restart_required {
        egui::Frame::new()
            .fill(p.success_bg)
            .stroke(egui::Stroke::new(1.0_f32, p.success))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_min_width((total_w - 26.0).max(200.0));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(
                            "Application update installed. Restart to launch the new version.",
                        )
                        .strong()
                        .size(12.5)
                        .color(p.success),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button_colored(
                            ui,
                            VectorIcon::Refresh,
                            "Restart App Now",
                            p,
                            Some(p.cta_primary),
                            Some(p.cta_primary_on),
                        )
                        .clicked()
                        {
                            if let Err(e) = relaunch_self_and_exit() {
                                state.summary_notice = e;
                            }
                        }
                    });
                });
            });
        ui.add_space(7.0);
    }

    // 1. Top Unified Toolbar Card
    let toolbar_rect = card_frame_compact(p)
        .show(ui, |ui| {
            let inner_w = ui.available_width();
            ui.set_min_width(inner_w);
            ui.spacing_mut().item_spacing.y = 6.0;

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    section_header(
                        ui,
                        VectorIcon::Refresh,
                        "Unified Engine & Application Updater",
                        p,
                    );
                    let checked_lbl = if state.snapshot.checked_at.is_empty() {
                        "Check GitHub releases individually or update all outdated components at once."
                            .to_string()
                    } else {
                        format!("Last checked: {}", state.snapshot.checked_at)
                    };
                    ui.label(RichText::new(checked_lbl).size(11.0).color(p.text_muted));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if state.is_updating {
                        if icon_button(
                            ui,
                            VectorIcon::Cancel,
                            "Cancel Update",
                            p,
                            Some(Color32::from_rgb(128, 44, 44)),
                        )
                        .clicked()
                        {
                            action = Some(UpdaterAction::CancelUpdates);
                        }
                    } else {
                        let outdated_count = state.snapshot.outdated_components().len();
                        let up_all_lbl = if outdated_count > 0 {
                            format!("Update All Outdated ({outdated_count})")
                        } else {
                            "Update All Outdated".to_string()
                        };
                        if ui
                            .add_enabled_ui(outdated_count > 0 && !state.is_checking, |ui| {
                                icon_button_colored(
                                    ui,
                                    VectorIcon::Download,
                                    &up_all_lbl,
                                    p,
                                    Some(p.cta_primary),
                                    Some(p.cta_primary_on),
                                )
                            })
                            .inner
                            .clicked()
                        {
                            action = Some(UpdaterAction::UpdateAllOutdated);
                        }
                    }

                    let check_lbl = if state.is_checking {
                        "Checking..."
                    } else {
                        "Check All"
                    };
                    if ui
                        .add_enabled_ui(!state.is_checking && !state.is_updating, |ui| {
                            icon_button_colored(
                                ui,
                                VectorIcon::Refresh,
                                check_lbl,
                                p,
                                Some(p.accent),
                                Some(p.accent_on),
                            )
                        })
                        .inner
                        .clicked()
                    {
                        action = Some(UpdaterAction::CheckAll);
                    }
                });
            });

            ui.horizontal(|ui| {
                if ui
                    .checkbox(
                        &mut state.check_startup,
                        "Check for updates automatically on launch",
                    )
                    .changed()
                {
                    action = Some(UpdaterAction::ToggleStartupCheck(state.check_startup));
                }
                if !state.summary_notice.is_empty() {
                    ui.add_space(10.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&state.summary_notice)
                                .size(11.5)
                                .color(p.accent),
                        )
                        .truncate(),
                    );
                }
            });
        })
        .response
        .rect;

    ui.add_space(8.0);

    // 2. 3-Column Component Cards Grid (no-scroll across all desktop widths)
    let specs = [
        (
            "yt-dlp Core",
            "Extracts media streams & metadata into ~/.yt-mpeg-gui/bin/ (SHA-256 verified).",
            UpdateComponent::Ytdlp,
            &state.snapshot.ytdlp,
            &state.ytdlp_prog,
        ),
        (
            "FFmpeg Processor",
            "Stream merging, audio extraction, thumbnails & tags in ~/.yt-mpeg-gui/bin/.",
            UpdateComponent::Ffmpeg,
            &state.snapshot.ffmpeg,
            &state.ffmpeg_prog,
        ),
        (
            "yt-mpeg-gui App",
            "Self-updates the native Rust executable from GitHub (hazynyx/yt-mpeg-gui).",
            UpdateComponent::App,
            &state.snapshot.app,
            &state.app_prog,
        ),
    ];

    let cards_rect = if total_w >= 760.0 {
        let gap = ui.spacing().item_spacing.x;
        let col_w = ((total_w - gap * 2.0) / 3.0).max(220.0);
        let row_id = ui.make_persistent_id("updater_cards_row_h");
        let prev = ui
            .ctx()
            .data(|d| d.get_temp::<UpdaterRowHeight>(row_id))
            .unwrap_or_default();
        let target_min_h = prev.max_natural_h.max(210.0);
        let mut max_nat = 0.0_f32;

        let resp = ui
            .horizontal_top(|ui| {
                for (title, desc, comp, status, prog) in specs {
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_max_width(col_w);
                            let (nat_h, act) = render_component_card_col(
                                ui,
                                title,
                                desc,
                                comp,
                                status,
                                prog,
                                state.is_checking,
                                state.is_updating,
                                Some(target_min_h),
                                p,
                            );
                            max_nat = max_nat.max(nat_h);
                            if let Some(a) = act {
                                action = Some(a);
                            }
                        },
                    );
                }
            })
            .response
            .rect;

        if (max_nat - prev.max_natural_h).abs() > 1.0 {
            ui.ctx().request_repaint();
        }
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                row_id,
                UpdaterRowHeight {
                    max_natural_h: max_nat,
                },
            )
        });
        resp
    } else {
        let mut union = egui::Rect::NOTHING;
        for (idx, (title, desc, comp, status, prog)) in specs.into_iter().enumerate() {
            if idx > 0 {
                ui.add_space(6.0);
            }
            let r = ui
                .vertical(|ui| {
                    let (_, act) = render_component_card_col(
                        ui,
                        title,
                        desc,
                        comp,
                        status,
                        prog,
                        state.is_checking,
                        state.is_updating,
                        None,
                        p,
                    );
                    if let Some(a) = act {
                        action = Some(a);
                    }
                })
                .response
                .rect;
            union = if idx == 0 { r } else { union.union(r) };
        }
        union
    };

    ui.add_space(8.0);

    // 3. Compact About & License Footer Card
    let about_rect = card_frame_compact(p)
        .show(ui, |ui| {
            let inner_w = ui.available_width();
            ui.set_min_width(inner_w);
            ui.horizontal(|ui| {
                if let Some(ref banner) = state.banner_texture {
                    let aspect = banner.aspect_ratio();
                    let h = 64.0;
                    let w = (h * aspect).min(176.0);
                    ui.image((banner.id(), Vec2::new(w, h)));
                    ui.add_space(10.0);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        icon_widget(ui, VectorIcon::Info, 15.0, p.accent);
                        ui.label(
                            RichText::new(format!("YT-DLP & FFmpeg GUI Studio v{APP_VERSION}"))
                                .size(13.5)
                                .strong()
                                .color(p.text_primary),
                        );
                    });
                    ui.label(
                        RichText::new(
                            "Cross-platform native Rust desktop application built with eframe/egui (Windows & Linux).",
                        )
                        .size(11.5)
                        .color(p.text_muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("License: GNU GPL-3.0")
                                .size(11.5)
                                .color(p.text_muted),
                        );
                        ui.label(RichText::new("|").size(11.5).color(p.border_subtle));
                        ui.hyperlink_to(
                            "GitHub: hazynyx/yt-mpeg-gui",
                            "https://github.com/hazynyx/yt-mpeg-gui",
                        );
                    });
                });
            });
        })
        .response
        .rect;

    (
        action,
        UpdaterLayoutMetrics {
            toolbar_rect,
            cards_rect,
            about_rect,
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn render_component_card_col(
    ui: &mut Ui,
    title: &str,
    description: &str,
    component: UpdateComponent,
    status: &ComponentStatus,
    prog: &ComponentProgress,
    is_checking: bool,
    is_updating: bool,
    min_inner_h: Option<f32>,
    p: &ThemePalette,
) -> (f32, Option<UpdaterAction>) {
    let mut action: Option<UpdaterAction> = None;
    let mut natural_h = 0.0_f32;

    card_frame_compact(p).show(ui, |ui| {
        let inner_w = ui.available_width();
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);
        ui.spacing_mut().item_spacing.y = 6.0;
        let top_y = ui.cursor().top();
        if let Some(mh) = min_inner_h {
            ui.set_min_height(mh);
        }

        // Card Header + Status Pill
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(title)
                    .size(13.5)
                    .strong()
                    .color(p.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if is_checking {
                    dot_status_pill(
                        ui,
                        "Checking",
                        p.text_muted,
                        p.text_muted,
                        p.bg_input,
                        p.border,
                    );
                } else if status.check_error.is_some() {
                    dot_status_pill(
                        ui,
                        "Check Error",
                        p.warning,
                        p.warning,
                        p.warning_bg,
                        p.warning,
                    );
                } else if status.is_missing {
                    dot_status_pill(ui, "Missing", p.danger, p.danger, p.danger_bg, p.danger);
                } else if status.update_available {
                    dot_status_pill(
                        ui,
                        "Update",
                        p.accent,
                        p.accent,
                        p.accent_soft,
                        p.accent_border,
                    );
                } else {
                    dot_status_pill(
                        ui,
                        "Up to Date",
                        p.success,
                        p.success,
                        p.success_bg,
                        p.success,
                    );
                }
            });
        });

        ui.add(egui::Label::new(RichText::new(description).size(11.0).color(p.text_muted)).wrap());

        // Recessed Version Comparison Box
        egui::Frame::new()
            .fill(p.bg_input)
            .stroke(egui::Stroke::new(1.0_f32, p.border))
            .corner_radius(egui::CornerRadius::same(7))
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_min_width((inner_w - 22.0).max(120.0));
                ui.spacing_mut().item_spacing.y = 4.0;
                let installed = if status.installed_version.is_empty() {
                    "Checking...".to_string()
                } else {
                    status.installed_version.clone()
                };
                let latest = if status.latest_version.is_empty() {
                    "Unknown".to_string()
                } else {
                    status.latest_version.clone()
                };

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Installed").size(11.0).color(p.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&installed)
                                    .size(11.5)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&installed);
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Latest").size(11.0).color(p.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let lat_col = if status.update_available {
                            p.accent
                        } else {
                            p.text_muted
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(&latest).size(11.5).strong().color(lat_col),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&latest);
                    });
                });
            });

        // Progress Track & Status Line
        let has_prog =
            prog.percent > 0.0 || !prog.status.is_empty() || !prog.result_message.is_empty();
        let frac = if has_prog {
            (prog.percent / 100.0).clamp(0.0, 1.0)
        } else if !status.is_missing && !status.update_available && !is_checking {
            1.0
        } else {
            0.0
        };
        themed_progress_bar(ui, frac, inner_w, 7.0, None, p);

        let status_line = if let Some(ref err) = status.check_error {
            (format!("Check error: {err}"), p.warning)
        } else if !prog.result_message.is_empty() {
            (
                prog.result_message.clone(),
                if prog.failed { p.danger } else { p.success },
            )
        } else if !prog.status.is_empty() {
            let txt = if prog.speed_info.is_empty() {
                prog.status.clone()
            } else {
                format!("{} ({})", prog.status, prog.speed_info)
            };
            (txt, p.accent)
        } else if status.is_missing {
            ("Binary not installed yet.".to_string(), p.danger)
        } else if status.update_available {
            ("Newer release ready to install.".to_string(), p.accent)
        } else {
            ("Verified & ready.".to_string(), p.text_muted)
        };
        ui.add(
            egui::Label::new(
                RichText::new(&status_line.0)
                    .size(11.0)
                    .color(status_line.1),
            )
            .truncate(),
        )
        .on_hover_text(&status_line.0);

        // Action Button
        let can_update = !is_checking && !is_updating && !status.download_url.is_empty();
        let btn_lbl = if status.is_missing {
            format!("Install {}", component.label())
        } else if status.update_available {
            format!("Update {}", component.label())
        } else {
            format!("Reinstall {}", component.label())
        };
        let (fill, fg) = if status.is_missing || status.update_available {
            (Some(p.accent), Some(p.accent_on))
        } else {
            (None, None)
        };
        if ui
            .add_enabled_ui(can_update, |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, 32.0),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| icon_button_colored(ui, VectorIcon::Download, &btn_lbl, p, fill, fg),
                )
                .inner
            })
            .inner
            .clicked()
        {
            action = Some(UpdaterAction::UpdateSingle(component));
        }

        natural_h = (ui.cursor().top() - top_y - ui.spacing().item_spacing.y).max(0.0);
    });

    (natural_h, action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ThemeAccent;

    #[test]
    fn updater_fits_without_scrolling_across_desktop_sizes() {
        let ctx = egui::Context::default();
        let palette = crate::theme::apply_theme(&ctx, ThemeAccent::DarkCyan);
        let mut state = UpdaterState::new(true);
        state.restart_required = true;
        state.summary_notice = "1 update available.".to_string();
        state.snapshot.checked_at = "2026-12-14 21:20".to_string();
        state.snapshot.ytdlp.installed_version = "2026.12.06".to_string();
        state.snapshot.ytdlp.latest_version = "2026.12.14".to_string();
        state.snapshot.ytdlp.update_available = true;
        state.snapshot.ytdlp.download_url = "https://example.com/yt-dlp.exe".to_string();
        state.snapshot.ffmpeg.installed_version = "20261209".to_string();
        state.snapshot.ffmpeg.latest_version = "2026-12-09".to_string();
        state.snapshot.ffmpeg.download_url = "https://example.com/ffmpeg.zip".to_string();
        state.snapshot.app.installed_version = "2.0.2".to_string();
        state.snapshot.app.latest_version = "2.0.2".to_string();
        state.snapshot.app.download_url = "https://example.com/app.zip".to_string();
        state.ytdlp_prog = ComponentProgress {
            percent: 62.0,
            status: "Downloading yt-dlp...".to_string(),
            speed_info: "4.2 MB/s".to_string(),
            result_message: String::new(),
            failed: false,
        };

        for &(w, h) in &[(1220.0, 800.0), (1140.0, 720.0), (920.0, 640.0)] {
            let mut metrics = None;
            let mut central_rect = egui::Rect::NOTHING;
            for _ in 0..2 {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(w, h),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    let compact = ctx.screen_rect().width() < 960.0;
                    let sidebar_w = if compact { 62.0 } else { 200.0 };
                    egui::SidePanel::left("left_nav_sidebar")
                        .resizable(false)
                        .exact_width(sidebar_w)
                        .show(ctx, |ui| {
                            ui.label("Sidebar");
                        });
                    egui::TopBottomPanel::bottom("bottom_status_panel").show(ctx, |ui| {
                        ui.label("Ready.");
                    });
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::new()
                                .fill(palette.bg_app)
                                .inner_margin(egui::Margin::same(12)),
                        )
                        .show(ctx, |ui| {
                            central_rect = ui.available_rect_before_wrap();
                            let (_, m) = render_updater_tab_inner(ui, &mut state, &palette);
                            metrics = Some(m);
                        });
                });
            }
            let m = metrics.expect("updater metrics");
            assert!(
                m.toolbar_rect.bottom() < m.cards_rect.top(),
                "Updater toolbar overlapped cards at {w}x{h}: {:?} vs {:?}",
                m.toolbar_rect,
                m.cards_rect
            );
            assert!(
                m.about_rect.bottom() <= central_rect.bottom(),
                "Updater overflowed vertically at {w}x{h}: about.bottom={} > central.bottom={}",
                m.about_rect.bottom(),
                central_rect.bottom()
            );
            assert!(
                m.cards_rect.right() <= central_rect.right() + 0.5,
                "Updater cards overflowed horizontally at {w}x{h}: cards.right={} > {}",
                m.cards_rect.right(),
                central_rect.right()
            );
        }
    }
}
