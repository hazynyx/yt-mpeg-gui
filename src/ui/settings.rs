use crate::config::{AppConfig, ThemeAccent, SPONSORBLOCK_ALL_CATEGORIES};
use crate::icons::{icon_widget, VectorIcon};
use crate::paths::find_ffmpeg_binary;
use crate::theme::{card_frame, ThemePalette};
use crate::ui::{icon_button, status_badge};
use egui::{RichText, ScrollArea, Ui};

pub enum SettingsAction {
    Save(Box<AppConfig>),
    ThemeChanged(ThemeAccent),
    OpenUpdater,
}

pub struct SettingsState {
    pub draft: AppConfig,
    pub confirm_reset_open: bool,
    pub notice: String,
}

impl SettingsState {
    pub fn new(cfg: AppConfig) -> Self {
        Self {
            draft: cfg,
            confirm_reset_open: false,
            notice: String::new(),
        }
    }
}

pub fn render_settings_tab(
    ui: &mut Ui,
    state: &mut SettingsState,
    p: &ThemePalette,
) -> Option<SettingsAction> {
    let mut action: Option<SettingsAction> = None;

    let avail_h = ui.available_height().max(300.0);
    ScrollArea::vertical()
        .id_salt("settings_scroll_area")
        .max_height(avail_h - 48.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // 1. Output & File Naming
            card_frame(p).show(ui, |ui| {
                ui.label(
                    RichText::new("Download & File Naming")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                egui::Grid::new("settings_output_grid")
                    .num_columns(2)
                    .spacing([14.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Default Download Folder:");
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.draft.download_dir)
                                    .desired_width(380.0),
                            );
                            if icon_button(ui, VectorIcon::Folder, "Browse...", p, None).clicked() {
                                let mut dlg = rfd::FileDialog::new();
                                if std::path::Path::new(&state.draft.download_dir).is_dir() {
                                    dlg = dlg.set_directory(&state.draft.download_dir);
                                }
                                if let Some(dir) = dlg.pick_folder() {
                                    state.draft.download_dir = dir.to_string_lossy().into_owned();
                                }
                            }
                        });
                        ui.end_row();

                        ui.label("Filename Template:");
                        ui.vertical(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.draft.filename_template)
                                    .desired_width(460.0),
                            );
                            ui.label(
                                RichText::new("Tags: %(title)s, %(uploader)s, %(resolution)s, %(id)s, %(ext)s, %(playlist_index)s")
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                        });
                        ui.end_row();
                    });
            });

            ui.add_space(8.0);

            // 2. FFmpeg & Post-Processing
            card_frame(p).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("FFmpeg & Post-Processing")
                            .size(14.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, VectorIcon::Refresh, "Manage Engines...", p, None)
                            .clicked()
                        {
                            action = Some(SettingsAction::OpenUpdater);
                        }
                    });
                });
                ui.add_space(6.0);

                let detected = find_ffmpeg_binary(Some(&state.draft.custom_ffmpeg_path));
                ui.horizontal(|ui| {
                    ui.label("FFmpeg Detection:");
                    if let Some(ref path) = detected {
                        status_badge(
                            ui,
                            &format!("Detected: {}", path.display()),
                            p.success,
                            p.success_bg,
                            p.success,
                        );
                    } else {
                        status_badge(
                            ui,
                            "Not Found (Update FFmpeg in Updates tab)",
                            p.danger,
                            p.danger_bg,
                            p.danger,
                        );
                    }
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Custom FFmpeg Path:");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.draft.custom_ffmpeg_path)
                            .hint_text("Leave blank to use ~/.yt-mpeg-gui/bin/ or PATH")
                            .desired_width(360.0),
                    );
                    if icon_button(ui, VectorIcon::Folder, "Browse...", p, None).clicked() {
                        if let Some(file) = rfd::FileDialog::new().pick_file() {
                            state.draft.custom_ffmpeg_path = file.to_string_lossy().into_owned();
                        }
                    }
                    if !state.draft.custom_ffmpeg_path.is_empty() && ui.button("Clear").clicked() {
                        state.draft.custom_ffmpeg_path.clear();
                    }
                });

                ui.add_space(6.0);
                ui.checkbox(
                    &mut state.draft.embed_thumbnail,
                    "Embed video thumbnail directly into media file",
                );
                ui.checkbox(
                    &mut state.draft.embed_metadata,
                    "Embed metadata and description tags",
                );
                ui.checkbox(
                    &mut state.draft.embed_chapters,
                    "Embed chapter markers",
                );
            });

            ui.add_space(8.0);

            // 3. Subtitles & SponsorBlock
            card_frame(p).show(ui, |ui| {
                ui.label(
                    RichText::new("Subtitles & SponsorBlock")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(
                        &mut state.draft.embed_subtitles,
                        "Embed subtitles into video container",
                    );
                    ui.checkbox(
                        &mut state.draft.write_subtitles,
                        "Write external subtitle files (.srt / .vtt)",
                    );
                    ui.checkbox(
                        &mut state.draft.auto_subtitles,
                        "Include auto-generated subtitles",
                    );
                });

                ui.horizontal(|ui| {
                    ui.label("Subtitle Languages (comma-separated):");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.draft.subtitles_languages)
                            .hint_text("en, es, fr")
                            .desired_width(220.0),
                    );
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    icon_widget(ui, VectorIcon::Shield, 16.0, p.accent);
                    ui.checkbox(
                        &mut state.draft.sponsorblock_enabled,
                        "Enable SponsorBlock (remove selected segments automatically)",
                    );
                });
                ui.add_enabled_ui(state.draft.sponsorblock_enabled, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for &(key, label) in SPONSORBLOCK_ALL_CATEGORIES {
                            let mut checked = state
                                .draft
                                .sponsorblock_categories
                                .iter()
                                .any(|c| c == key);
                            if ui.checkbox(&mut checked, label).changed() {
                                if checked {
                                    if !state
                                        .draft
                                        .sponsorblock_categories
                                        .iter()
                                        .any(|c| c == key)
                                    {
                                        state.draft.sponsorblock_categories.push(key.to_string());
                                    }
                                } else {
                                    state
                                        .draft
                                        .sponsorblock_categories
                                        .retain(|c| c != key);
                                }
                            }
                        }
                    });
                });
            });

            ui.add_space(8.0);

            // 4. Network, Cookies & Performance
            card_frame(p).show(ui, |ui| {
                ui.label(
                    RichText::new("Network, Authentication & Performance")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                egui::Grid::new("settings_net_grid")
                    .num_columns(2)
                    .spacing([14.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Browser Cookies Extraction:");
                        let browsers = [
                            "none",
                            "chrome",
                            "firefox",
                            "edge",
                            "brave",
                            "opera",
                            "vivaldi",
                            "custom_file",
                        ];
                        egui::ComboBox::from_id_salt("settings_browser_cookies")
                            .selected_text(&state.draft.browser_cookies)
                            .show_ui(ui, |ui| {
                                for b in browsers {
                                    ui.selectable_value(
                                        &mut state.draft.browser_cookies,
                                        b.to_string(),
                                        b,
                                    );
                                }
                            });
                        ui.end_row();

                        ui.label("Custom Cookies File:");
                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut state.draft.custom_cookies_file)
                                    .hint_text("Path to cookies.txt")
                                    .desired_width(340.0),
                            );
                            if resp.changed()
                                && !state.draft.custom_cookies_file.trim().is_empty()
                                && (state.draft.browser_cookies == "none"
                                    || state.draft.browser_cookies.trim().is_empty())
                            {
                                state.draft.browser_cookies = "custom_file".to_string();
                            }
                            if icon_button(ui, VectorIcon::Folder, "Browse...", p, None).clicked() {
                                if let Some(f) = rfd::FileDialog::new()
                                    .add_filter("Cookies", &["txt"])
                                    .pick_file()
                                {
                                    state.draft.custom_cookies_file =
                                        f.to_string_lossy().into_owned();
                                    if state.draft.browser_cookies == "none"
                                        || state.draft.browser_cookies.trim().is_empty()
                                    {
                                        state.draft.browser_cookies = "custom_file".to_string();
                                    }
                                }
                            }
                        });
                        ui.end_row();

                        ui.label("Rate Limit (e.g., 5M or empty):");
                        ui.add(
                            egui::TextEdit::singleline(&mut state.draft.rate_limit)
                                .desired_width(200.0),
                        );
                        ui.end_row();

                        ui.label("Concurrent Fragment Downloads:");
                        ui.add(
                            egui::Slider::new(&mut state.draft.concurrent_fragments, 1..=16)
                                .integer(),
                        );
                        ui.end_row();

                        ui.label("Proxy URL (e.g., socks5://127.0.0.1:1080):");
                        ui.add(
                            egui::TextEdit::singleline(&mut state.draft.proxy)
                                .desired_width(340.0),
                        );
                        ui.end_row();
                    });
            });

            ui.add_space(8.0);

            // 5. Appearance, Startup & Extra Args
            card_frame(p).show(ui, |ui| {
                ui.label(
                    RichText::new("Appearance, Updates & Custom Options")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                egui::Grid::new("settings_adv_grid")
                    .num_columns(2)
                    .spacing([14.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Theme Accent:");
                        let current_theme = state.draft.theme_accent();
                        egui::ComboBox::from_id_salt("settings_theme_accent")
                            .selected_text(current_theme.display_name())
                            .show_ui(ui, |ui| {
                                for &t in ThemeAccent::all() {
                                    if ui
                                        .selectable_label(current_theme == t, t.display_name())
                                        .clicked()
                                    {
                                        state.draft.theme = t.as_str().to_string();
                                        action = Some(SettingsAction::ThemeChanged(t));
                                    }
                                }
                            });
                        ui.end_row();

                        ui.label("Extra yt-dlp Arguments:");
                        ui.add(
                            egui::TextEdit::singleline(&mut state.draft.custom_args)
                                .hint_text("e.g., --geo-bypass --no-check-certificates")
                                .desired_width(420.0),
                        );
                        ui.end_row();
                    });

                ui.add_space(6.0);
                ui.checkbox(
                    &mut state.draft.check_updates_startup,
                    "Check for engine and application updates on startup",
                );
                ui.checkbox(
                    &mut state.draft.continue_queue_on_error,
                    "Continue batch queue when an item fails",
                );
            });
        });

    ui.add_space(6.0);

    // Sticky Save / Reset Footer
    ui.horizontal(|ui| {
        if !state.notice.is_empty() {
            ui.label(RichText::new(&state.notice).color(p.success).size(12.0));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(
                ui,
                VectorIcon::Check,
                "Save All Settings",
                p,
                Some(p.accent_border),
            )
            .clicked()
            {
                state.notice = "Settings saved to ~/.yt-mpeg-gui/config.json".to_string();
                action = Some(SettingsAction::Save(Box::new(state.draft.clone())));
            }
            if icon_button(ui, VectorIcon::Refresh, "Reset Defaults", p, None).clicked() {
                state.confirm_reset_open = true;
            }
        });
    });

    if state.confirm_reset_open {
        egui::Window::new("Reset Settings to Defaults")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                ui.label("Reset all settings to their default values?");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if icon_button(ui, VectorIcon::Refresh, "Reset", p, Some(p.danger_bg)).clicked()
                    {
                        state.draft = AppConfig::default();
                        state.confirm_reset_open = false;
                        state.notice = "Reset to defaults. Click Save All Settings or applied now."
                            .to_string();
                        action = Some(SettingsAction::Save(Box::new(state.draft.clone())));
                    }
                    if ui.button("Cancel").clicked() {
                        state.confirm_reset_open = false;
                    }
                });
            });
    }

    action
}
