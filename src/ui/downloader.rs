use crate::config::AppConfig;
use crate::icons::VectorIcon;
use crate::paths::{open_path_in_os, show_in_file_manager};
use crate::theme::{card_frame, ThemePalette};
use crate::ui::{
    dot_status_pill, format_bytes, format_duration, format_speed, format_views, icon_button,
    icon_button_colored, section_header, segmented_toggle, status_badge, themed_progress_bar,
    toggle_chip,
};
use crate::ytdlp::{allocate_task_id, DownloadMode, DownloadTask, MediaInfo};
use egui::{Color32, CornerRadius, RichText, ScrollArea, Stroke, TextureHandle, Ui, Vec2};
use std::path::Path;

pub enum DownloaderAction {
    Analyze(String),
    StartDownload(DownloadTask),
    TogglePause,
    CancelDownload,
    AddToQueue(DownloadTask),
    OpenSettings,
}

pub const VIDEO_QUALITIES: &[(&str, &str)] = &[
    ("best", "Best Quality (Auto)"),
    ("2160p", "4K UHD (2160p)"),
    ("1440p", "2K QHD (1440p)"),
    ("1080p", "1080p Full HD"),
    ("720p", "720p HD"),
    ("480p", "480p SD"),
    ("360p", "360p Low"),
];

pub const VIDEO_CONTAINERS: &[(&str, &str)] = &[
    ("mp4", "MP4 (Universal)"),
    ("mkv", "MKV (Matroska)"),
    ("webm", "WEBM"),
    ("avi", "AVI"),
    ("mov", "MOV (QuickTime)"),
];

pub const AUDIO_CODECS: &[(&str, &str)] = &[
    ("mp3", "MP3"),
    ("m4a", "M4A (AAC)"),
    ("flac", "FLAC (Lossless)"),
    ("wav", "WAV (Lossless)"),
    ("opus", "OPUS"),
    ("aac", "AAC"),
];

pub const AUDIO_BITRATES: &[(&str, &str)] = &[
    ("320k", "320 kbps (High)"),
    ("256k", "256 kbps"),
    ("192k", "192 kbps (Standard)"),
    ("128k", "128 kbps (Compact)"),
];

pub struct DownloaderState {
    pub url_input: String,
    pub mode: DownloadMode,
    pub video_quality: String,
    pub video_format: String,
    pub audio_format: String,
    pub audio_bitrate: String,
    pub download_dir: String,
    pub filename_template: String,
    pub embed_thumbnail: bool,
    pub embed_metadata: bool,
    pub embed_chapters: bool,
    pub embed_subtitles: bool,
    pub add_to_queue_on_error: bool,
    pub download_playlist: bool,

    pub is_analyzing: bool,
    pub media_info: Option<MediaInfo>,
    pub analyze_error: Option<String>,
    pub thumbnail_texture: Option<TextureHandle>,
    pub thumbnail_loading_url: String,

    pub is_downloading: bool,
    pub is_paused: bool,
    pub active_task_id: Option<u64>,
    pub active_task: Option<DownloadTask>,
    pub progress_status: String,
    pub progress_percent: f32,
    pub progress_speed: f64,
    pub progress_eta: u64,
    pub progress_downloaded: u64,
    pub progress_total: u64,
    pub last_completed_file: Option<String>,
    pub notice: String,
}

impl DownloaderState {
    pub fn from_config(cfg: &AppConfig) -> Self {
        Self {
            url_input: String::new(),
            mode: if cfg.default_mode.eq_ignore_ascii_case("audio") {
                DownloadMode::Audio
            } else {
                DownloadMode::Video
            },
            video_quality: cfg.video_quality.clone(),
            video_format: cfg.video_format.clone(),
            audio_format: cfg.audio_format.clone(),
            audio_bitrate: cfg.audio_bitrate.clone(),
            download_dir: cfg.download_dir.clone(),
            filename_template: cfg.filename_template.clone(),
            embed_thumbnail: cfg.embed_thumbnail,
            embed_metadata: cfg.embed_metadata,
            embed_chapters: cfg.embed_chapters,
            embed_subtitles: cfg.embed_subtitles,
            add_to_queue_on_error: false,
            download_playlist: false,
            is_analyzing: false,
            media_info: None,
            analyze_error: None,
            thumbnail_texture: None,
            thumbnail_loading_url: String::new(),
            is_downloading: false,
            is_paused: false,
            active_task_id: None,
            active_task: None,
            progress_status: "Status: Idle".to_string(),
            progress_percent: 0.0,
            progress_speed: 0.0,
            progress_eta: 0,
            progress_downloaded: 0,
            progress_total: 0,
            last_completed_file: None,
            notice: String::new(),
        }
    }

    pub fn build_task(&self) -> DownloadTask {
        let url = self.url_input.trim().to_string();
        let (title, channel, thumb) = match &self.media_info {
            Some(info) if info.url == url => (
                info.title.clone(),
                info.uploader.clone(),
                info.thumbnail.clone(),
            ),
            _ => (url.clone(), "Unknown".to_string(), String::new()),
        };

        DownloadTask {
            task_id: allocate_task_id(),
            url,
            title,
            channel,
            thumbnail_url: thumb,
            mode: self.mode,
            video_quality: self.video_quality.clone(),
            video_format: self.video_format.clone(),
            audio_format: self.audio_format.clone(),
            audio_bitrate: self.audio_bitrate.clone(),
            embed_thumbnail: self.embed_thumbnail,
            embed_metadata: self.embed_metadata,
            embed_chapters: self.embed_chapters,
            embed_subtitles: if self.mode == DownloadMode::Video {
                self.embed_subtitles
            } else {
                false
            },
            download_playlist: self.download_playlist,
            download_dir: self.download_dir.trim().to_string(),
            filename_template: self.filename_template.trim().to_string(),
        }
    }
}

fn label_for<'a>(items: &'a [(&str, &'a str)], key: &str) -> &'a str {
    items
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .unwrap_or(items[0].1)
}

pub fn render_downloader_tab(
    ui: &mut Ui,
    state: &mut DownloaderState,
    p: &ThemePalette,
) -> Option<DownloaderAction> {
    render_downloader_tab_inner(ui, state, p).0
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
struct DownloaderLayoutMetrics {
    card1_rect: egui::Rect,
    card2_rect: egui::Rect,
    card3_rect: egui::Rect,
    card4_rect: egui::Rect,
}

#[derive(Debug, Clone, Copy, Default)]
struct MidRowHeights {
    card2_natural: f32,
    card3_natural: f32,
}

fn render_downloader_tab_inner(
    ui: &mut Ui,
    state: &mut DownloaderState,
    p: &ThemePalette,
) -> (Option<DownloaderAction>, DownloaderLayoutMetrics) {
    let mut action: Option<DownloaderAction> = None;
    let mut card1_rect = egui::Rect::NOTHING;
    let mut card2_rect = egui::Rect::NOTHING;
    let mut card3_rect = egui::Rect::NOTHING;
    let mut card4_rect = egui::Rect::NOTHING;

    let avail_h = ui.available_height().max(320.0);
    ScrollArea::vertical()
        .id_salt("downloader_scroll_area")
        .max_height(avail_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let total_w = ui.available_width();

            // 1. Top URL Bar Card
            card1_rect = card_frame(p)
                .show(ui, |ui| {
                    let inner_w = ui.available_width();
                    ui.set_min_width(inner_w);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    section_header(ui, VectorIcon::Link, "Enter Media URL", p);

                    ui.horizontal(|ui| {
                        let btn_reserve = if state.is_analyzing { 226.0 } else { 220.0 };
                        let input_w = (inner_w - btn_reserve).max(160.0);
                        let resp = ui.add_sized(
                            [input_w, 32.0],
                            egui::TextEdit::singleline(&mut state.url_input).hint_text(
                                "https://www.youtube.com/watch?v=... or any supported media link",
                            ),
                        );
                        if resp.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            && !state.is_analyzing
                            && !state.is_downloading
                            && !state.url_input.trim().is_empty()
                        {
                            action = Some(DownloaderAction::Analyze(
                                state.url_input.trim().to_string(),
                            ));
                        }

                        if icon_button(ui, VectorIcon::Copy, "Paste", p, None)
                            .on_hover_text("Paste URL from clipboard and analyze")
                            .clicked()
                        {
                            if let Ok(mut cb) = arboard::Clipboard::new() {
                                if let Ok(text) = cb.get_text() {
                                    let trimmed = text.trim().to_string();
                                    if !trimmed.is_empty() {
                                        state.url_input = trimmed.clone();
                                        state.notice.clear();
                                        if !state.is_analyzing && !state.is_downloading {
                                            action = Some(DownloaderAction::Analyze(trimmed));
                                        }
                                    }
                                }
                            }
                        }

                        let analyze_lbl = if state.is_analyzing {
                            "Analyzing..."
                        } else {
                            "Analyze Link"
                        };
                        if ui
                            .add_enabled_ui(!state.is_analyzing && !state.is_downloading, |ui| {
                                icon_button_colored(
                                    ui,
                                    VectorIcon::Search,
                                    analyze_lbl,
                                    p,
                                    Some(p.accent),
                                    Some(p.accent_on),
                                )
                            })
                            .inner
                            .clicked()
                        {
                            let url = state.url_input.trim().to_string();
                            if url.is_empty() {
                                state.notice =
                                    "Please enter a valid video or audio URL first.".to_string();
                            } else {
                                state.notice.clear();
                                action = Some(DownloaderAction::Analyze(url));
                            }
                        }
                    });
                })
                .response
                .rect;

            ui.add_space(10.0);

            // 2. Balanced Two-Column Grid: Link Information (left) & Download Options (right)
            if total_w >= 700.0 {
                let gap = ui.spacing().item_spacing.x;
                let left_w = ((total_w - gap) * 0.45).clamp(320.0, 520.0);
                let right_w = (total_w - gap - left_w).max(320.0);
                let row_id = ui.make_persistent_id("downloader_mid_row_heights");
                let prev = ui
                    .ctx()
                    .data(|d| d.get_temp::<MidRowHeights>(row_id))
                    .unwrap_or_default();
                let target_min_inner_h = prev.card2_natural.max(prev.card3_natural).max(240.0);
                let mut c2_nat = 0.0_f32;
                let mut c3_nat = 0.0_f32;

                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_max_width(left_w);
                            let (r2, nat2) =
                                render_link_info_card(ui, state, p, Some(target_min_inner_h));
                            card2_rect = r2;
                            c2_nat = nat2;
                        },
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(right_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_max_width(right_w);
                            let (r3, nat3, opt_act) = render_download_options_card(
                                ui,
                                state,
                                p,
                                Some(target_min_inner_h),
                            );
                            card3_rect = r3;
                            c3_nat = nat3;
                            if let Some(a) = opt_act {
                                action = Some(a);
                            }
                        },
                    );
                });

                let next = MidRowHeights {
                    card2_natural: c2_nat,
                    card3_natural: c3_nat,
                };
                let next_target = next.card2_natural.max(next.card3_natural).max(240.0);
                if (next_target - target_min_inner_h).abs() > 1.0 {
                    ui.ctx().request_repaint();
                }
                ui.ctx().data_mut(|d| d.insert_temp(row_id, next));
            } else {
                let (r2, _) = render_link_info_card(ui, state, p, None);
                card2_rect = r2;
                ui.add_space(10.0);
                let (r3, _, opt_act) = render_download_options_card(ui, state, p, None);
                card3_rect = r3;
                if let Some(a) = opt_act {
                    action = Some(a);
                }
            }

            ui.add_space(10.0);

            // 3. Action Toolbar Row
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled_ui(!state.is_downloading && !state.is_analyzing, |ui| {
                        icon_button_colored(
                            ui,
                            VectorIcon::Download,
                            "Start Download Now",
                            p,
                            Some(p.cta_primary),
                            Some(p.cta_primary_on),
                        )
                    })
                    .inner
                    .clicked()
                {
                    if state.url_input.trim().is_empty() {
                        state.notice = "Please enter a valid media link first.".to_string();
                    } else {
                        state.notice.clear();
                        action = Some(DownloaderAction::StartDownload(state.build_task()));
                    }
                }

                let (pause_icon, pause_lbl, pause_bg, pause_fg) = if state.is_paused {
                    (
                        VectorIcon::Play,
                        "Resume",
                        Some(p.accent),
                        Some(p.accent_on),
                    )
                } else {
                    (VectorIcon::Pause, "Pause", None, None)
                };
                if ui
                    .add_enabled_ui(state.is_downloading, |ui| {
                        icon_button_colored(ui, pause_icon, pause_lbl, p, pause_bg, pause_fg)
                    })
                    .inner
                    .clicked()
                {
                    action = Some(DownloaderAction::TogglePause);
                }

                if icon_button(ui, VectorIcon::Queue, "Add to Queue", p, None).clicked() {
                    if state.url_input.trim().is_empty() {
                        state.notice = "Please enter a valid media link first.".to_string();
                    } else {
                        state.notice = "Added task to Batch Queue.".to_string();
                        action = Some(DownloaderAction::AddToQueue(state.build_task()));
                    }
                }

                if ui
                    .add_enabled_ui(state.is_downloading, |ui| {
                        icon_button(
                            ui,
                            VectorIcon::Cancel,
                            "Cancel",
                            p,
                            Some(Color32::from_rgb(128, 44, 44)),
                        )
                    })
                    .inner
                    .clicked()
                {
                    action = Some(DownloaderAction::CancelDownload);
                }

                if !state.notice.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(&state.notice).color(p.warning).size(12.0));
                }
            });

            ui.add_space(10.0);

            // 4. Execution & Progress Card
            card4_rect = card_frame(p)
                .show(ui, |ui| {
                    let inner_w = ui.available_width();
                    ui.set_min_width(inner_w);
                    ui.spacing_mut().item_spacing.y = 6.0;

                    ui.horizontal(|ui| {
                        let (dot_r, dot_p) =
                            ui.allocate_painter(Vec2::splat(10.0), egui::Sense::hover());
                        let dot_col = if state.is_paused {
                            p.warning
                        } else if state.last_completed_file.is_some() && !state.is_downloading {
                            p.success
                        } else if state.is_downloading {
                            p.accent
                        } else {
                            p.text_dim
                        };
                        dot_p.circle_filled(dot_r.rect.center(), 3.5, dot_col);
                        ui.label(
                            RichText::new("Execution & Progress")
                                .size(13.5)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&state.progress_status)
                                    .size(12.0)
                                    .color(dot_col),
                            )
                            .truncate(),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let item_txt = if state.is_downloading {
                                "Item: 1 / 1"
                            } else if state.last_completed_file.is_some() {
                                "Item: 1 / 1 (Done)"
                            } else {
                                "Item: 0 / 0"
                            };
                            status_badge(ui, item_txt, p.text_muted, p.bg_input, p.border);
                        });
                    });

                    let frac = (state.progress_percent / 100.0).clamp(0.0, 1.0);
                    themed_progress_bar(ui, frac, inner_w, 10.0, None, p);

                    let pct_str = format!("{:.1}%", state.progress_percent);
                    let speed_str = if state.is_paused {
                        "0.0 KB/s (Paused)".to_string()
                    } else {
                        format_speed(state.progress_speed)
                    };
                    let eta_str = if state.is_paused {
                        "ETA Paused".to_string()
                    } else if state.progress_eta > 0 {
                        format!("ETA {}", format_duration(state.progress_eta))
                    } else {
                        "ETA --:--".to_string()
                    };
                    let size_str = if state.progress_total > 0 {
                        format!(
                            "{} / {}",
                            format_bytes(state.progress_downloaded),
                            format_bytes(state.progress_total)
                        )
                    } else {
                        format_bytes(state.progress_downloaded)
                    };

                    let completed_file = state
                        .last_completed_file
                        .as_ref()
                        .filter(|_| !state.is_downloading)
                        .cloned();

                    if let Some(ref completed) = completed_file {
                        if inner_w >= 560.0 {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&pct_str)
                                        .strong()
                                        .color(p.text_primary)
                                        .size(12.0),
                                );
                                ui.add_space(12.0);
                                ui.label(RichText::new(&speed_str).color(p.text_muted).size(12.0));
                                ui.add_space(12.0);
                                ui.label(RichText::new(&eta_str).color(p.text_muted).size(12.0));
                                ui.add_space(12.0);
                                ui.label(RichText::new(&size_str).color(p.text_muted).size(12.0));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_button(
                                            ui,
                                            VectorIcon::Folder,
                                            "Open Folder",
                                            p,
                                            None,
                                        )
                                        .clicked()
                                        {
                                            let _ = show_in_file_manager(Path::new(completed));
                                        }
                                        if Path::new(completed).is_file()
                                            && icon_button_colored(
                                                ui,
                                                VectorIcon::Play,
                                                "Open File",
                                                p,
                                                Some(p.accent),
                                                Some(p.accent_on),
                                            )
                                            .clicked()
                                        {
                                            let _ = open_path_in_os(Path::new(completed));
                                        }
                                    },
                                );
                            });
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(&pct_str)
                                        .strong()
                                        .color(p.text_primary)
                                        .size(12.0),
                                );
                                ui.add_space(12.0);
                                ui.label(RichText::new(&speed_str).color(p.text_muted).size(12.0));
                                ui.add_space(12.0);
                                ui.label(RichText::new(&eta_str).color(p.text_muted).size(12.0));
                                ui.add_space(12.0);
                                ui.label(RichText::new(&size_str).color(p.text_muted).size(12.0));
                            });
                            ui.horizontal_wrapped(|ui| {
                                if Path::new(completed).is_file()
                                    && icon_button_colored(
                                        ui,
                                        VectorIcon::Play,
                                        "Open File",
                                        p,
                                        Some(p.accent),
                                        Some(p.accent_on),
                                    )
                                    .clicked()
                                {
                                    let _ = open_path_in_os(Path::new(completed));
                                }
                                if icon_button(ui, VectorIcon::Folder, "Open Folder", p, None)
                                    .clicked()
                                {
                                    let _ = show_in_file_manager(Path::new(completed));
                                }
                            });
                        }
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&pct_str)
                                    .strong()
                                    .color(p.text_primary)
                                    .size(12.0),
                            );
                            ui.add_space(12.0);
                            ui.label(RichText::new(&speed_str).color(p.text_muted).size(12.0));
                            ui.add_space(12.0);
                            ui.label(RichText::new(&eta_str).color(p.text_muted).size(12.0));
                            ui.add_space(12.0);
                            ui.label(RichText::new(&size_str).color(p.text_muted).size(12.0));
                        });
                    }

                    if let Some(ref completed) = completed_file {
                        status_badge(
                            ui,
                            &format!("Saved: {completed}"),
                            p.success,
                            p.success_bg,
                            p.success,
                        );
                    }
                })
                .response
                .rect;
        });

    (
        action,
        DownloaderLayoutMetrics {
            card1_rect,
            card2_rect,
            card3_rect,
            card4_rect,
        },
    )
}

fn render_link_info_card(
    ui: &mut Ui,
    state: &mut DownloaderState,
    p: &ThemePalette,
    min_inner_h: Option<f32>,
) -> (egui::Rect, f32) {
    let mut natural_h = 0.0_f32;
    let rect = card_frame(p)
        .show(ui, |ui| {
            let inner_w = ui.available_width();
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.spacing_mut().item_spacing.y = 6.0;
            let top_y = ui.cursor().top();
            if let Some(mh) = min_inner_h {
                ui.set_min_height(mh);
            }

            let (title, uploader, dur, status_lbl, status_fg, status_bg, status_bd, views, max_q) =
                if state.is_analyzing {
                    (
                        "Fetching media metadata...".to_string(),
                        "--".to_string(),
                        "--:--".to_string(),
                        "Analyzing".to_string(),
                        p.warning,
                        p.warning_bg,
                        p.warning,
                        "--".to_string(),
                        "Detecting...".to_string(),
                    )
                } else if let Some(ref err) = state.analyze_error {
                    (
                        format!("Error: {}", err.lines().next().unwrap_or("Unavailable")),
                        "--".to_string(),
                        "--:--".to_string(),
                        "Error".to_string(),
                        p.danger,
                        p.danger_bg,
                        p.danger,
                        "--".to_string(),
                        "Unavailable".to_string(),
                    )
                } else if let Some(ref info) = state.media_info {
                    let dur_s = if info.duration > 0 {
                        format_duration(info.duration)
                    } else if !info.duration_string.is_empty() {
                        info.duration_string.clone()
                    } else {
                        "--:--".to_string()
                    };
                    let fmt_s = if let Some(top) = info.formats.first() {
                        top.resolution.clone()
                    } else {
                        "Auto".to_string()
                    };
                    (
                        info.title.clone(),
                        info.uploader.clone(),
                        dur_s,
                        "Ready".to_string(),
                        p.success,
                        p.success_bg,
                        p.success,
                        format_views(info.view_count),
                        fmt_s,
                    )
                } else {
                    (
                        "Enter a media URL above and click Analyze Link".to_string(),
                        "No channel loaded".to_string(),
                        "--:--".to_string(),
                        "Idle".to_string(),
                        p.accent,
                        p.accent_soft,
                        p.accent_border,
                        "--".to_string(),
                        "Auto".to_string(),
                    )
                };

            // Card Header with codec badge & dot status pill
            ui.horizontal(|ui| {
                ui.set_min_height(28.0);
                section_header(ui, VectorIcon::Info, "Link Information", p);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    dot_status_pill(ui, &status_lbl, status_fg, status_fg, status_bg, status_bd);
                    status_badge(ui, &max_q, p.accent, p.bg_input, p.border);
                });
            });

            // 16:9 Media Thumbnail Preview Box with overlaid duration pill
            let thumb_w = (inner_w - 2.0).max(120.0);
            let thumb_h = (thumb_w * 9.0 / 16.0).clamp(124.0, 178.0);
            let thumb_size = Vec2::new(thumb_w, thumb_h);
            let thumb_resp = egui::Frame::new()
                .fill(p.bg_input)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(8))
                .show(ui, |ui| {
                    ui.set_min_size(thumb_size);
                    ui.set_max_size(thumb_size);
                    if let Some(ref tex) = state.thumbnail_texture {
                        let tex_size = tex.size_vec2();
                        let scale = (thumb_size.x / tex_size.x)
                            .min(thumb_size.y / tex_size.y)
                            .min(1.0);
                        let draw_size = tex_size * scale;
                        ui.centered_and_justified(|ui| {
                            ui.image((tex.id(), draw_size));
                        });
                    } else {
                        ui.centered_and_justified(|ui| {
                            let txt = if state.is_analyzing {
                                "Analyzing media..."
                            } else if !state.thumbnail_loading_url.is_empty() {
                                "Loading thumbnail..."
                            } else {
                                "No Thumbnail Preview"
                            };
                            ui.label(RichText::new(txt).color(p.text_dim).size(12.0));
                        });
                    }
                })
                .response;

            // Paint overlaid bottom-right duration pill on thumbnail frame
            if ui.is_rect_visible(thumb_resp.rect) {
                let d_galley = ui.painter().layout_no_wrap(
                    dur.clone(),
                    egui::FontId::proportional(10.5),
                    p.text_primary,
                );
                let pill_size = d_galley.size() + Vec2::new(12.0, 6.0);
                let pill_pos = egui::pos2(
                    thumb_resp.rect.right() - pill_size.x - 8.0,
                    thumb_resp.rect.bottom() - pill_size.y - 8.0,
                );
                let pill_rect = egui::Rect::from_min_size(pill_pos, pill_size);
                ui.painter().rect(
                    pill_rect,
                    CornerRadius::same(5),
                    p.bg_input.gamma_multiply(0.92),
                    Stroke::new(1.0_f32, p.border),
                    egui::StrokeKind::Middle,
                );
                ui.painter().galley(
                    pill_rect.center() - d_galley.size() * 0.5,
                    d_galley,
                    p.text_primary,
                );
            }

            // Title & Compact Metadata Row
            ui.add(
                egui::Label::new(RichText::new(&title).size(13.5).strong().color(
                    if state.media_info.is_some() {
                        p.text_primary
                    } else {
                        p.text_muted
                    },
                ))
                .wrap(),
            );
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(&uploader).size(11.5).color(p.text_muted));
                ui.label(RichText::new("|").size(11.5).color(p.border_subtle));
                ui.label(RichText::new(&views).size(11.5).color(p.text_muted));
            });

            if let Some(ref info) = state.media_info {
                if !info.formats.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for f in info.formats.iter().take(6) {
                            let target_q = match f.height {
                                h if h >= 2160 => "2160p",
                                h if h >= 1440 => "1440p",
                                h if h >= 1080 => "1080p",
                                h if h >= 720 => "720p",
                                h if h >= 480 => "480p",
                                _ => "360p",
                            };
                            let selected = state.mode == DownloadMode::Video
                                && state.video_quality == target_q;
                            if ui.selectable_label(selected, &f.resolution).clicked() {
                                state.mode = DownloadMode::Video;
                                state.video_quality = target_q.to_string();
                            }
                        }
                    });
                }
            }

            ui.add(egui::Separator::default().spacing(4.0));

            // Source Mode Segmented Toggle (Single Video / Playlist)
            ui.horizontal(|ui| {
                let source_lbl = if let Some(ref info) = state.media_info {
                    if info.is_playlist {
                        format!("Source Mode ({} items)", info.entry_count)
                    } else {
                        "Source Mode".to_string()
                    }
                } else {
                    "Source Mode".to_string()
                };
                ui.label(RichText::new(source_lbl).size(11.5).color(p.text_muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    segmented_toggle(
                        ui,
                        &mut state.download_playlist,
                        &[(false, "Single Video"), (true, "Playlist")],
                        p,
                        false,
                    );
                });
            });

            natural_h = (ui.cursor().top() - top_y - ui.spacing().item_spacing.y).max(0.0);
        })
        .response
        .rect;

    (rect, natural_h)
}

fn render_download_options_card(
    ui: &mut Ui,
    state: &mut DownloaderState,
    p: &ThemePalette,
    min_inner_h: Option<f32>,
) -> (egui::Rect, f32, Option<DownloaderAction>) {
    let mut action: Option<DownloaderAction> = None;
    let mut natural_h = 0.0_f32;

    let rect = card_frame(p)
        .show(ui, |ui| {
            let inner_w = ui.available_width();
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.spacing_mut().item_spacing.y = 7.0;
            let top_y = ui.cursor().top();
            if let Some(mh) = min_inner_h {
                ui.set_min_height(mh);
            }

            // Header with segmented Video / Audio toggle
            let mode_icon = if state.mode == DownloadMode::Video {
                VectorIcon::Video
            } else {
                VectorIcon::Audio
            };
            if inner_w >= 435.0 {
                ui.horizontal(|ui| {
                    ui.set_min_height(28.0);
                    section_header(ui, mode_icon, "Download Options", p);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        segmented_toggle(
                            ui,
                            &mut state.mode,
                            &[
                                (DownloadMode::Video, "Video Download"),
                                (DownloadMode::Audio, "Audio Extraction"),
                            ],
                            p,
                            true,
                        );
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    section_header(ui, mode_icon, "Download Options", p);
                });
                segmented_toggle(
                    ui,
                    &mut state.mode,
                    &[
                        (DownloadMode::Video, "Video Download"),
                        (DownloadMode::Audio, "Audio Extraction"),
                    ],
                    p,
                    true,
                );
            }

            // 2-Column Aligned Dropdowns
            let col_gap = 10.0;
            let two_cols = inner_w >= 460.0;
            let col_w = if two_cols {
                ((inner_w - col_gap) * 0.5).max(140.0)
            } else {
                inner_w
            };

            if state.mode == DownloadMode::Video {
                if two_cols {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(
                                    RichText::new("Video Resolution")
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                                egui::ComboBox::from_id_salt("dl_video_quality")
                                    .width((col_w - 6.0).max(120.0))
                                    .selected_text(label_for(VIDEO_QUALITIES, &state.video_quality))
                                    .show_ui(ui, |ui| {
                                        for &(k, lbl) in VIDEO_QUALITIES {
                                            ui.selectable_value(
                                                &mut state.video_quality,
                                                k.to_string(),
                                                lbl,
                                            );
                                        }
                                    });
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(RichText::new("Container").size(11.0).color(p.text_muted));
                                egui::ComboBox::from_id_salt("dl_video_container")
                                    .width((col_w - 6.0).max(120.0))
                                    .selected_text(label_for(VIDEO_CONTAINERS, &state.video_format))
                                    .show_ui(ui, |ui| {
                                        for &(k, lbl) in VIDEO_CONTAINERS {
                                            ui.selectable_value(
                                                &mut state.video_format,
                                                k.to_string(),
                                                lbl,
                                            );
                                        }
                                    });
                            },
                        );
                    });
                } else {
                    ui.label(
                        RichText::new("Video Resolution")
                            .size(11.0)
                            .color(p.text_muted),
                    );
                    egui::ComboBox::from_id_salt("dl_video_quality")
                        .width(inner_w)
                        .selected_text(label_for(VIDEO_QUALITIES, &state.video_quality))
                        .show_ui(ui, |ui| {
                            for &(k, lbl) in VIDEO_QUALITIES {
                                ui.selectable_value(&mut state.video_quality, k.to_string(), lbl);
                            }
                        });
                    ui.label(RichText::new("Container").size(11.0).color(p.text_muted));
                    egui::ComboBox::from_id_salt("dl_video_container")
                        .width(inner_w)
                        .selected_text(label_for(VIDEO_CONTAINERS, &state.video_format))
                        .show_ui(ui, |ui| {
                            for &(k, lbl) in VIDEO_CONTAINERS {
                                ui.selectable_value(&mut state.video_format, k.to_string(), lbl);
                            }
                        });
                }
            } else if two_cols {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_w, 0.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new("Audio Format / Codec")
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                            egui::ComboBox::from_id_salt("dl_audio_codec")
                                .width((col_w - 6.0).max(120.0))
                                .selected_text(label_for(AUDIO_CODECS, &state.audio_format))
                                .show_ui(ui, |ui| {
                                    for &(k, lbl) in AUDIO_CODECS {
                                        ui.selectable_value(
                                            &mut state.audio_format,
                                            k.to_string(),
                                            lbl,
                                        );
                                    }
                                });
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_w, 0.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new("Audio Quality / Bitrate")
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                            egui::ComboBox::from_id_salt("dl_audio_bitrate")
                                .width((col_w - 6.0).max(120.0))
                                .selected_text(label_for(AUDIO_BITRATES, &state.audio_bitrate))
                                .show_ui(ui, |ui| {
                                    for &(k, lbl) in AUDIO_BITRATES {
                                        ui.selectable_value(
                                            &mut state.audio_bitrate,
                                            k.to_string(),
                                            lbl,
                                        );
                                    }
                                });
                        },
                    );
                });
            } else {
                ui.label(
                    RichText::new("Audio Format / Codec")
                        .size(11.0)
                        .color(p.text_muted),
                );
                egui::ComboBox::from_id_salt("dl_audio_codec")
                    .width(inner_w)
                    .selected_text(label_for(AUDIO_CODECS, &state.audio_format))
                    .show_ui(ui, |ui| {
                        for &(k, lbl) in AUDIO_CODECS {
                            ui.selectable_value(&mut state.audio_format, k.to_string(), lbl);
                        }
                    });
                ui.label(
                    RichText::new("Audio Quality / Bitrate")
                        .size(11.0)
                        .color(p.text_muted),
                );
                egui::ComboBox::from_id_salt("dl_audio_bitrate")
                    .width(inner_w)
                    .selected_text(label_for(AUDIO_BITRATES, &state.audio_bitrate))
                    .show_ui(ui, |ui| {
                        for &(k, lbl) in AUDIO_BITRATES {
                            ui.selectable_value(&mut state.audio_bitrate, k.to_string(), lbl);
                        }
                    });
            }

            // Output Folder
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(
                    RichText::new("Output Folder")
                        .size(11.0)
                        .color(p.text_muted),
                );
                ui.horizontal(|ui| {
                    let edit_w = (inner_w - 46.0).max(100.0);
                    ui.add_sized(
                        [edit_w, 30.0],
                        egui::TextEdit::singleline(&mut state.download_dir),
                    );
                    if icon_button(ui, VectorIcon::Folder, "", p, None)
                        .on_hover_text("Choose output folder")
                        .clicked()
                    {
                        let mut dlg = rfd::FileDialog::new();
                        if Path::new(&state.download_dir).is_dir() {
                            dlg = dlg.set_directory(&state.download_dir);
                        }
                        if let Some(dir) = dlg.pick_folder() {
                            state.download_dir = dir.to_string_lossy().into_owned();
                        }
                    }
                });
            });

            // Filename Template
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(
                    RichText::new("Filename Template")
                        .size(11.0)
                        .color(p.text_muted),
                );
                ui.add_sized(
                    [inner_w, 30.0],
                    egui::TextEdit::singleline(&mut state.filename_template),
                );
            });

            // Pill Toggle Chips (explicit rows so they never overflow inner_w)
            if inner_w >= 390.0 {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    toggle_chip(ui, &mut state.embed_thumbnail, "Embed Thumbnail", p);
                    toggle_chip(ui, &mut state.embed_metadata, "Embed Metadata", p);
                    toggle_chip(ui, &mut state.embed_chapters, "Chapters", p);
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add_enabled_ui(state.mode == DownloadMode::Video, |ui| {
                        toggle_chip(ui, &mut state.embed_subtitles, "Subtitles", p);
                    });
                    toggle_chip(ui, &mut state.add_to_queue_on_error, "Queue on Error", p);
                });
            } else {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    toggle_chip(ui, &mut state.embed_thumbnail, "Embed Thumbnail", p);
                    toggle_chip(ui, &mut state.embed_metadata, "Embed Metadata", p);
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    toggle_chip(ui, &mut state.embed_chapters, "Chapters", p);
                    ui.add_enabled_ui(state.mode == DownloadMode::Video, |ui| {
                        toggle_chip(ui, &mut state.embed_subtitles, "Subtitles", p);
                    });
                });
                ui.horizontal(|ui| {
                    toggle_chip(ui, &mut state.add_to_queue_on_error, "Queue on Error", p);
                });
            }

            ui.add(egui::Separator::default().spacing(4.0));

            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, VectorIcon::Tune, "Advanced Options", p, None).clicked() {
                        action = Some(DownloaderAction::OpenSettings);
                    }
                });
            });

            natural_h = (ui.cursor().top() - top_y - ui.spacing().item_spacing.y).max(0.0);
        })
        .response
        .rect;

    (rect, natural_h, action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ThemeAccent;
    use crate::ytdlp::FormatOption;

    fn run_layout_pass(
        state: &mut DownloaderState,
        panel_size: egui::Vec2,
    ) -> DownloaderLayoutMetrics {
        let ctx = egui::Context::default();
        let palette = crate::theme::apply_theme(&ctx, ThemeAccent::DarkCyan);
        let mut metrics = None;

        for _ in 0..2 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, panel_size)),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(palette.bg_app)
                            .inner_margin(egui::Margin::same(16)),
                    )
                    .show(ctx, |ui| {
                        let (_, m) = render_downloader_tab_inner(ui, state, &palette);
                        metrics = Some(m);
                    });
            });
        }

        metrics.expect("layout metrics should be populated")
    }

    fn run_full_window_layout_pass(
        state: &mut DownloaderState,
        window_size: egui::Vec2,
    ) -> (DownloaderLayoutMetrics, egui::Rect) {
        let ctx = egui::Context::default();
        let palette = crate::theme::apply_theme(&ctx, ThemeAccent::DarkCyan);
        let mut metrics = None;
        let mut central_rect = egui::Rect::NOTHING;

        for _ in 0..2 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, window_size)),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                let compact = ctx.screen_rect().width() < 980.0;
                let sidebar_w = if compact { 64.0 } else { 210.0 };
                egui::SidePanel::left("left_nav_sidebar")
                    .resizable(false)
                    .exact_width(sidebar_w)
                    .frame(
                        egui::Frame::new()
                            .fill(palette.bg_sidebar)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .inner_margin(egui::Margin::symmetric(12, 14)),
                    )
                    .show(ctx, |ui| {
                        ui.label("YT-DLP & FFmpeg");
                    });

                egui::TopBottomPanel::bottom("bottom_status_panel")
                    .frame(
                        egui::Frame::new()
                            .fill(palette.bg_header)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .inner_margin(egui::Margin::symmetric(14, 6)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Ready.").size(11.5));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(RichText::new("0.0%").size(11.5).strong());
                                    themed_progress_bar(ui, 0.0, 136.0, 8.0, None, &palette);
                                    ui.label(RichText::new("Total Progress").size(11.5));
                                },
                            );
                        });
                    });

                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(palette.bg_app)
                            .inner_margin(egui::Margin::same(16)),
                    )
                    .show(ctx, |ui| {
                        central_rect = ui.available_rect_before_wrap();
                        let (_, m) = render_downloader_tab_inner(ui, state, &palette);
                        metrics = Some(m);
                    });
            });
        }

        (metrics.expect("layout metrics"), central_rect)
    }

    #[test]
    fn downloader_places_options_beside_link_info_and_fits_without_clipping() {
        let cfg = AppConfig::default();
        for &mode in &[DownloadMode::Video, DownloadMode::Audio] {
            let mut state = DownloaderState::from_config(&cfg);
            state.mode = mode;
            let (m, central) = run_full_window_layout_pass(&mut state, egui::vec2(1220.0, 800.0));

            assert!(
                m.card2_rect.right() < m.card3_rect.left(),
                "expected Card 3 to the right of Card 2 ({mode:?}): card2={:?}, card3={:?}",
                m.card2_rect,
                m.card3_rect
            );
            assert!(
                (m.card2_rect.top() - m.card3_rect.top()).abs() < 1.0,
                "expected Card 2 and Card 3 top edges aligned ({mode:?}): card2={}, card3={}",
                m.card2_rect.top(),
                m.card3_rect.top()
            );
            assert!(
                (m.card2_rect.height() - m.card3_rect.height()).abs() < 1.0,
                "expected Card 2 and Card 3 equal heights ({mode:?}): card2_h={}, card3_h={}",
                m.card2_rect.height(),
                m.card3_rect.height()
            );
            assert!(
                (m.card1_rect.right() - m.card3_rect.right()).abs() < 2.0,
                "card1={:?}, card2={:?}, card3={:?}, card4={:?}",
                m.card1_rect,
                m.card2_rect,
                m.card3_rect,
                m.card4_rect
            );
            assert!(
                m.card3_rect.right() <= central.right() + 0.5,
                "card3 overflowed central width ({mode:?}): {} > {}",
                m.card3_rect.right(),
                central.right()
            );
            assert!(
                m.card4_rect.bottom() <= central.bottom(),
                "expected Card 4 to fit inside 1220x800 window ({mode:?}), got bottom={} > central.bottom={}",
                m.card4_rect.bottom(),
                central.bottom()
            );
        }
    }

    #[test]
    fn downloader_handles_width_sweep_populated_state_and_shrink_recovery() {
        let cfg = AppConfig::default();
        for &mode in &[DownloadMode::Video, DownloadMode::Audio] {
            for &(w, h) in &[
                (1220.0, 800.0),
                (1140.0, 780.0),
                (1080.0, 740.0),
                (1000.0, 700.0),
                (960.0, 680.0),
                (920.0, 640.0),
            ] {
                let mut state = DownloaderState::from_config(&cfg);
                state.mode = mode;
                let (m, central) = run_full_window_layout_pass(&mut state, egui::vec2(w, h));
                assert!(
                    m.card2_rect.right() < m.card3_rect.left(),
                    "overlap at {w}x{h} ({mode:?}): card2={:?}, card3={:?}",
                    m.card2_rect,
                    m.card3_rect
                );
                assert!(
                    m.card3_rect.right() <= central.right() + 0.5,
                    "overflow at {w}x{h} ({mode:?}): card3.right={} > {}",
                    m.card3_rect.right(),
                    central.right()
                );
                assert!(
                    (m.card2_rect.height() - m.card3_rect.height()).abs() < 1.0,
                    "height mismatch at {w}x{h} ({mode:?}): c2={}, c3={}",
                    m.card2_rect.height(),
                    m.card3_rect.height()
                );
            }
        }

        // Dynamic height sync & shrink recovery on a single persistent egui::Context
        let ctx = egui::Context::default();
        let palette = crate::theme::apply_theme(&ctx, ThemeAccent::DarkPurple);
        let mut state = DownloaderState::from_config(&cfg);
        state.media_info = Some(MediaInfo {
            url: "https://example.com/watch?v=123".to_string(),
            title: "SuperLongUnbrokenTitleWithoutSpacesOrBreaks_1234567890_ABCDEFGHIJKLMNOPQRSTUVWXYZ_ExtraMetadata".to_string(),
            uploader: "VeryLongChannelNameWithoutSpacesForWrapStressTesting".to_string(),
            duration: 3661,
            duration_string: "01:01:01".to_string(),
            view_count: 1_234_567,
            thumbnail: String::new(),
            is_playlist: true,
            entry_count: 12,
            formats: vec![
                FormatOption {
                    format_id: "1".to_string(),
                    resolution: "2160p 4K".to_string(),
                    height: 2160,
                    fps: 60,
                    ext: "mp4".to_string(),
                    filesize: 0,
                    vcodec: "av01".to_string(),
                    acodec: "opus".to_string(),
                },
                FormatOption {
                    format_id: "2".to_string(),
                    resolution: "1080p".to_string(),
                    height: 1080,
                    fps: 60,
                    ext: "mp4".to_string(),
                    filesize: 0,
                    vcodec: "avc1".to_string(),
                    acodec: "mp4a".to_string(),
                },
            ],
            ..Default::default()
        });
        state.last_completed_file = Some(
            "C:\\Users\\user\\Downloads\\VeryLongFilenameWithoutSpacesOrBreaks_1234567890_ABCDEFGHIJKLMNOPQRSTUVWXYZ_1080p.mp4".to_string(),
        );

        let run_ctx = |st: &mut DownloaderState| -> DownloaderLayoutMetrics {
            let mut m_out = None;
            for _ in 0..2 {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1010.0, 740.0),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::new()
                                .fill(palette.bg_app)
                                .inner_margin(egui::Margin::same(16)),
                        )
                        .show(ctx, |ui| {
                            let (_, m) = render_downloader_tab_inner(ui, st, &palette);
                            m_out = Some(m);
                        });
                });
            }
            m_out.unwrap()
        };

        let m_pop = run_ctx(&mut state);
        assert!(
            (m_pop.card2_rect.height() - m_pop.card3_rect.height()).abs() < 1.0,
            "populated Card 2 & Card 3 heights should match: c2={}, c3={}",
            m_pop.card2_rect.height(),
            m_pop.card3_rect.height()
        );
        assert!(
            m_pop.card4_rect.right() <= 1010.0,
            "populated Card 4 overflowed width: {:?}",
            m_pop.card4_rect
        );

        state.media_info = None;
        state.last_completed_file = None;
        let m_cleared = run_ctx(&mut state);
        assert!(
            m_cleared.card2_rect.height() < m_pop.card2_rect.height() - 10.0,
            "Card 2 height should shrink when media_info is cleared: pop={}, cleared={}",
            m_pop.card2_rect.height(),
            m_cleared.card2_rect.height()
        );
        assert!(
            (m_cleared.card2_rect.height() - m_cleared.card3_rect.height()).abs() < 1.0,
            "cleared Card 2 & Card 3 heights should match: c2={}, c3={}",
            m_cleared.card2_rect.height(),
            m_cleared.card3_rect.height()
        );
    }

    #[test]
    fn downloader_handles_min_window_width_long_title_audio_mode_and_narrow_stack() {
        let cfg = AppConfig::default();
        let mut state = DownloaderState::from_config(&cfg);
        state.mode = DownloadMode::Audio;
        state.is_downloading = true;
        state.progress_percent = 42.5;
        state.media_info = Some(MediaInfo {
            url: "https://example.com/watch?v=123".to_string(),
            title: "SuperLongUnbrokenTitleWithoutSpacesOrBreaks_1234567890_ABCDEFGHIJKLMNOPQRSTUVWXYZ_ExtraMetadata".to_string(),
            uploader: "VeryLongChannelNameWithoutSpacesForWrapStressTesting".to_string(),
            duration: 3661,
            duration_string: "01:01:01".to_string(),
            view_count: 1_234_567,
            thumbnail: String::new(),
            is_playlist: true,
            entry_count: 12,
            formats: vec![
                FormatOption {
                    format_id: "1".to_string(),
                    resolution: "2160p 4K".to_string(),
                    height: 2160,
                    fps: 60,
                    ext: "mp4".to_string(),
                    filesize: 0,
                    vcodec: "av01".to_string(),
                    acodec: "opus".to_string(),
                },
                FormatOption {
                    format_id: "2".to_string(),
                    resolution: "1080p".to_string(),
                    height: 1080,
                    fps: 60,
                    ext: "mp4".to_string(),
                    filesize: 0,
                    vcodec: "avc1".to_string(),
                    acodec: "mp4a".to_string(),
                },
                FormatOption {
                    format_id: "3".to_string(),
                    resolution: "720p".to_string(),
                    height: 720,
                    fps: 30,
                    ext: "mp4".to_string(),
                    filesize: 0,
                    vcodec: "avc1".to_string(),
                    acodec: "mp4a".to_string(),
                },
            ],
            ..Default::default()
        });

        let m_min = run_layout_pass(&mut state, egui::vec2(856.0, 640.0));
        assert!(m_min.card2_rect.right() < m_min.card3_rect.left());
        assert!(
            m_min.card3_rect.right() <= 856.0,
            "card3 overflowed 856px panel: card2={:?}, card3={:?}",
            m_min.card2_rect,
            m_min.card3_rect
        );

        let m_narrow = run_layout_pass(&mut state, egui::vec2(640.0, 600.0));
        assert!(
            m_narrow.card3_rect.top() > m_narrow.card2_rect.bottom(),
            "expected narrow viewport to stack Card 3 below Card 2: card2={:?}, card3={:?}",
            m_narrow.card2_rect,
            m_narrow.card3_rect
        );
    }
}
