use crate::icons::{icon_widget, VectorIcon};
use crate::theme::{card_frame, ThemePalette};
use crate::ui::{
    dot_status_pill, icon_button, icon_button_colored, section_header, themed_progress_bar,
};
use crate::updater::{
    relaunch_self_and_exit, ComponentStatus, FullUpdateSnapshot, UpdateComponent, APP_VERSION,
};
use egui::{Color32, RichText, ScrollArea, TextureHandle, Ui};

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
    let mut action: Option<UpdaterAction> = None;

    let avail_h = ui.available_height().max(320.0);
    ScrollArea::vertical()
        .id_salt("updater_scroll_area")
        .max_height(avail_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Restart banner if app binary was replaced
            if state.restart_required {
                egui::Frame::new()
                    .fill(p.success_bg)
                    .stroke(egui::Stroke::new(1.0_f32, p.success))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Application update installed! Restart to launch the new version.")
                                    .strong()
                                    .color(p.success),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(
                                        ui,
                                        VectorIcon::Refresh,
                                        "Restart App Now",
                                        p,
                                        Some(Color32::from_rgb(16, 140, 96)),
                                    )
                                    .clicked()
                                    {
                                        if let Err(e) = relaunch_self_and_exit() {
                                            state.summary_notice = e;
                                        }
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(8.0);
            }

            // Top Toolbar Card
            card_frame(p).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        section_header(
                            ui,
                            VectorIcon::Refresh,
                            "Unified Engine & Application Updater",
                            p,
                        );
                        let checked_lbl = if state.snapshot.checked_at.is_empty() {
                            "Check GitHub releases individually or update all outdated components at once.".to_string()
                        } else {
                            format!("Last checked: {}", state.snapshot.checked_at)
                        };
                        ui.label(RichText::new(checked_lbl).size(11.5).color(p.text_muted));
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

                ui.add_space(6.0);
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
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(&state.summary_notice)
                                .size(12.0)
                                .color(p.accent),
                        );
                    }
                });
            });

            ui.add_space(8.0);

            // Individual Component Cards
            if let Some(a) = render_component_card(
                ui,
                "yt-dlp Core Extractor",
                "Downloads media streams and metadata into ~/.yt-mpeg-gui/bin/ (SHA-256 verified).",
                UpdateComponent::Ytdlp,
                &state.snapshot.ytdlp,
                &state.ytdlp_prog,
                state.is_checking,
                state.is_updating,
                p,
            ) {
                action = Some(a);
            }

            ui.add_space(8.0);

            if let Some(a) = render_component_card(
                ui,
                "FFmpeg Media Processor",
                "Handles stream merging, audio extraction, thumbnail and metadata embedding in ~/.yt-mpeg-gui/bin/.",
                UpdateComponent::Ffmpeg,
                &state.snapshot.ffmpeg,
                &state.ffmpeg_prog,
                state.is_checking,
                state.is_updating,
                p,
            ) {
                action = Some(a);
            }

            ui.add_space(8.0);

            if let Some(a) = render_component_card(
                ui,
                "yt-mpeg-gui Desktop Application",
                "Self-updates the native Rust binary from GitHub Releases (hazynyx/yt-mpeg-gui).",
                UpdateComponent::App,
                &state.snapshot.app,
                &state.app_prog,
                state.is_checking,
                state.is_updating,
                p,
            ) {
                action = Some(a);
            }

            ui.add_space(10.0);

            // About & License Card
            card_frame(p).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref banner) = state.banner_texture {
                        let aspect = banner.aspect_ratio();
                        let h = 96.0;
                        let w = (h * aspect).min(240.0);
                        ui.image((banner.id(), egui::vec2(w, h)));
                        ui.add_space(12.0);
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            icon_widget(ui, VectorIcon::Info, 16.0, p.accent);
                            ui.label(
                                RichText::new(format!("YT-DLP & FFmpeg GUI Studio v{APP_VERSION}"))
                                    .size(14.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                        });
                        ui.label(
                            RichText::new(
                                "Cross-platform native Rust desktop application built with eframe/egui.",
                            )
                            .color(p.text_muted),
                        );
                        ui.label(
                            RichText::new("License: GNU General Public License v3.0 (GPL-3.0)")
                                .size(12.0)
                                .color(p.text_muted),
                        );
                        ui.hyperlink_to(
                            "GitHub Repository: hazynyx/yt-mpeg-gui",
                            "https://github.com/hazynyx/yt-mpeg-gui",
                        );
                    });
                });
            });
        });

    action
}

#[allow(clippy::too_many_arguments)]
fn render_component_card(
    ui: &mut Ui,
    title: &str,
    description: &str,
    component: UpdateComponent,
    status: &ComponentStatus,
    prog: &ComponentProgress,
    is_checking: bool,
    is_updating: bool,
    p: &ThemePalette,
) -> Option<UpdaterAction> {
    let mut action: Option<UpdaterAction> = None;

    card_frame(p).show(ui, |ui| {
        ui.horizontal(|ui| {
            let left_w = (ui.available_width() - 200.0).max(240.0);
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, 0.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.label(
                        RichText::new(title)
                            .size(13.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add(
                        egui::Label::new(RichText::new(description).size(11.5).color(p.text_muted))
                            .wrap(),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let installed = if status.installed_version.is_empty() {
                            "Checking..."
                        } else {
                            &status.installed_version
                        };
                        let latest = if status.latest_version.is_empty() {
                            "Unknown"
                        } else {
                            &status.latest_version
                        };

                        ui.label(
                            RichText::new(format!("Installed: {installed}"))
                                .size(12.0)
                                .color(p.text_primary),
                        );
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(format!("Latest: {latest}"))
                                .size(12.0)
                                .color(p.text_muted),
                        );
                        ui.add_space(12.0);

                        if is_checking {
                            dot_status_pill(
                                ui,
                                "Checking...",
                                p.text_muted,
                                p.text_muted,
                                p.bg_input,
                                p.border,
                            );
                        } else if let Some(ref err) = status.check_error {
                            dot_status_pill(
                                ui,
                                &format!("Check Error: {err}"),
                                p.warning,
                                p.warning,
                                p.warning_bg,
                                p.warning,
                            );
                        } else if status.is_missing {
                            dot_status_pill(
                                ui,
                                "Missing (Install Required)",
                                p.danger,
                                p.danger,
                                p.danger_bg,
                                p.danger,
                            );
                        } else if status.update_available {
                            dot_status_pill(
                                ui,
                                "Update Available",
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
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                        icon_button_colored(ui, VectorIcon::Download, &btn_lbl, p, fill, fg)
                    })
                    .inner
                    .clicked()
                {
                    action = Some(UpdaterAction::UpdateSingle(component));
                }
            });
        });

        if prog.percent > 0.0 || !prog.status.is_empty() || !prog.result_message.is_empty() {
            ui.add_space(6.0);
            let bar_w = ui.available_width();
            themed_progress_bar(
                ui,
                (prog.percent / 100.0).clamp(0.0, 1.0),
                bar_w,
                16.0,
                Some(&format!("{:.0}%", prog.percent)),
                p,
            );
            ui.horizontal(|ui| {
                let msg = if !prog.result_message.is_empty() {
                    &prog.result_message
                } else {
                    &prog.status
                };
                let col = if prog.failed {
                    p.danger
                } else if prog.percent >= 100.0 {
                    p.success
                } else {
                    p.text_muted
                };
                ui.label(RichText::new(msg).size(11.5).color(col));
                if !prog.speed_info.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(&prog.speed_info)
                                .size(11.5)
                                .color(p.text_muted),
                        );
                    });
                }
            });
        }
    });

    action
}
