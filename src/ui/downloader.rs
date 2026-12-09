use crate::config::AppConfig;
use crate::icons::{icon_widget, VectorIcon};
use crate::paths::{open_path_in_os, show_in_file_manager};
use crate::theme::{card_frame, ThemePalette};
use crate::ui::{
    format_bytes, format_duration, format_speed, format_views, icon_button, status_badge,
};
use crate::ytdlp::{allocate_task_id, DownloadMode, DownloadTask, MediaInfo};
use egui::{Color32, RichText, ScrollArea, TextureHandle, Ui};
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
    ("best", "Best Quality (Auto-merged)"),
    ("2160p", "4K Ultra HD (2160p)"),
    ("1440p", "2K Quad HD (1440p)"),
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
    ("320k", "320 kbps (High Quality)"),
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
    let mut action: Option<DownloaderAction> = None;

    let avail_h = ui.available_height().max(320.0);
    ScrollArea::vertical()
        .id_salt("downloader_scroll_area")
        .max_height(avail_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // 1. Enter Media URL
            card_frame(p).show(ui, |ui| {
                ui.label(
                    RichText::new("1. Enter Media URL")
                        .size(13.5)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let input_w = (ui.available_width() - 255.0).max(200.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.url_input)
                            .hint_text(
                                "https://www.youtube.com/watch?v=... or any supported media link",
                            )
                            .desired_width(input_w),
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

                    if icon_button(ui, VectorIcon::Plus, "Paste", p, None)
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
                            icon_button(
                                ui,
                                VectorIcon::Search,
                                analyze_lbl,
                                p,
                                Some(p.accent_border),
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
            });

            ui.add_space(8.0);

            // 2. Link Information
            card_frame(p).show(ui, |ui| {
                ui.label(
                    RichText::new("2. Link Information")
                        .size(13.5)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    // Thumbnail preview box
                    let thumb_size = egui::vec2(192.0, 112.0);
                    egui::Frame::new()
                        .fill(p.bg_input)
                        .stroke(egui::Stroke::new(1.0_f32, p.border))
                        .corner_radius(egui::CornerRadius::same(6))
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
                                        "Analyzing..."
                                    } else if !state.thumbnail_loading_url.is_empty() {
                                        "Loading preview..."
                                    } else {
                                        "No Thumbnail"
                                    };
                                    ui.label(RichText::new(txt).color(p.text_muted).size(11.5));
                                });
                            }
                        });

                    ui.add_space(10.0);

                    ui.vertical(|ui| {
                        let (title, uploader, dur, avail_txt, avail_col, views, max_q) = if state
                            .is_analyzing
                        {
                            (
                                "Fetching media metadata...".to_string(),
                                "--".to_string(),
                                "--".to_string(),
                                "Analyzing media...".to_string(),
                                p.warning,
                                "--".to_string(),
                                "--".to_string(),
                            )
                        } else if let Some(ref err) = state.analyze_error {
                            (
                                "Analysis failed".to_string(),
                                "--".to_string(),
                                "--".to_string(),
                                format!("Error: {}", err.lines().next().unwrap_or("Unavailable")),
                                p.danger,
                                "--".to_string(),
                                "--".to_string(),
                            )
                        } else if let Some(ref info) = state.media_info {
                            let dur_s = if info.duration > 0 {
                                format_duration(info.duration)
                            } else if !info.duration_string.is_empty() {
                                info.duration_string.clone()
                            } else {
                                "--".to_string()
                            };
                            let fmt_s = if let Some(top) = info.formats.first() {
                                format!("{} ({} streams)", top.resolution, info.formats.len())
                            } else {
                                "Auto Extracted".to_string()
                            };
                            (
                                info.title.clone(),
                                info.uploader.clone(),
                                dur_s,
                                "Available (Stream Ready)".to_string(),
                                p.success,
                                format_views(info.view_count),
                                fmt_s,
                            )
                        } else {
                            (
                                "--".to_string(),
                                "--".to_string(),
                                "--".to_string(),
                                "Idle / Ready".to_string(),
                                p.accent,
                                "--".to_string(),
                                "--".to_string(),
                            )
                        };

                        egui::Grid::new("downloader_info_grid")
                            .num_columns(2)
                            .spacing([24.0, 4.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Title").size(11.0).color(p.text_muted));
                                ui.label(
                                    RichText::new("Availability").size(11.0).color(p.text_muted),
                                );
                                ui.end_row();

                                ui.label(RichText::new(title).strong().color(p.text_primary));
                                ui.label(RichText::new(avail_txt).strong().color(avail_col));
                                ui.end_row();

                                ui.label(
                                    RichText::new("Uploader / Channel")
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                                ui.label(
                                    RichText::new("Views / Stats")
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                                ui.end_row();

                                ui.label(RichText::new(uploader).color(p.text_primary));
                                ui.label(RichText::new(views).color(p.text_primary));
                                ui.end_row();

                                ui.label(RichText::new("Duration").size(11.0).color(p.text_muted));
                                ui.label(
                                    RichText::new("Max Quality Detected")
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                                ui.end_row();

                                ui.label(RichText::new(dur).color(p.text_primary));
                                ui.label(RichText::new(max_q).color(p.text_primary));
                                ui.end_row();
                            });

                        if let Some(ref info) = state.media_info {
                            if !info.formats.is_empty() {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("Detected Resolutions:")
                                            .size(11.0)
                                            .color(p.text_muted),
                                    );
                                    for f in info.formats.iter().take(7) {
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

                            if info.is_playlist {
                                ui.add_space(6.0);
                                egui::Frame::new()
                                    .fill(p.warning_bg)
                                    .stroke(egui::Stroke::new(1.0_f32, p.warning))
                                    .corner_radius(egui::CornerRadius::same(6))
                                    .inner_margin(egui::Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "Playlist detected ({} items):",
                                                    info.entry_count
                                                ))
                                                .strong()
                                                .color(p.warning),
                                            );
                                            ui.radio_value(
                                                &mut state.download_playlist,
                                                false,
                                                "Single Video Only",
                                            );
                                            ui.radio_value(
                                                &mut state.download_playlist,
                                                true,
                                                "Download Entire Playlist",
                                            );
                                        });
                                    });
                            }
                        }
                    });
                });
            });

            ui.add_space(8.0);

            // 3. Download Options
            card_frame(p).show(ui, |ui| {
                ui.label(
                    RichText::new("3. Download Options")
                        .size(13.5)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Download Type:")
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(8.0);
                    icon_widget(ui, VectorIcon::Video, 15.0, p.accent);
                    if ui
                        .radio(state.mode == DownloadMode::Video, "Video Download")
                        .clicked()
                    {
                        state.mode = DownloadMode::Video;
                    }
                    ui.add_space(8.0);
                    icon_widget(ui, VectorIcon::Audio, 15.0, p.success);
                    if ui
                        .radio(state.mode == DownloadMode::Audio, "Audio Extraction")
                        .clicked()
                    {
                        state.mode = DownloadMode::Audio;
                    }
                });

                ui.add_space(4.0);
                if state.mode == DownloadMode::Video {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Video Resolution:");
                        egui::ComboBox::from_id_salt("dl_video_quality")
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

                        ui.add_space(12.0);
                        ui.label("Video Container:");
                        egui::ComboBox::from_id_salt("dl_video_container")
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
                    });
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Audio Format / Codec:");
                        egui::ComboBox::from_id_salt("dl_audio_codec")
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

                        ui.add_space(12.0);
                        ui.label("Audio Quality / Bitrate:");
                        egui::ComboBox::from_id_salt("dl_audio_bitrate")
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
                    });
                }

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Output Folder:");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.download_dir).desired_width(280.0),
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

                    ui.add_space(8.0);
                    ui.label("Filename Template:");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.filename_template)
                            .desired_width(240.0),
                    );
                });

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut state.embed_thumbnail, "Embed Thumbnail");
                    ui.checkbox(&mut state.embed_metadata, "Embed Metadata");
                    ui.checkbox(&mut state.embed_chapters, "Chapters");
                    ui.add_enabled_ui(state.mode == DownloadMode::Video, |ui| {
                        ui.checkbox(&mut state.embed_subtitles, "Embed Subtitles");
                    });
                    ui.checkbox(&mut state.add_to_queue_on_error, "Add to Queue if errors");

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, VectorIcon::Settings, "Advanced Options...", p, None)
                            .clicked()
                        {
                            action = Some(DownloaderAction::OpenSettings);
                        }
                    });
                });
            });

            ui.add_space(8.0);

            // Action Buttons Bar
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled_ui(!state.is_downloading && !state.is_analyzing, |ui| {
                        icon_button(
                            ui,
                            VectorIcon::Download,
                            "Start Download Now",
                            p,
                            Some(Color32::from_rgb(30, 112, 56)),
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

                let (pause_icon, pause_lbl, pause_bg) = if state.is_paused {
                    (VectorIcon::Play, "Resume", Color32::from_rgb(2, 132, 199))
                } else {
                    (VectorIcon::Pause, "Pause", Color32::from_rgb(161, 98, 7))
                };
                if ui
                    .add_enabled_ui(state.is_downloading, |ui| {
                        icon_button(ui, pause_icon, pause_lbl, p, Some(pause_bg))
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

            ui.add_space(8.0);

            // 4. Progress
            card_frame(p).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("4. Progress")
                            .size(13.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let item_txt = if state.is_downloading {
                            "Item: 1 / 1"
                        } else if state.last_completed_file.is_some() {
                            "Item: 1 / 1 (Done)"
                        } else {
                            "Item: 0 / 0"
                        };
                        ui.label(RichText::new(item_txt).color(p.text_muted).size(12.0));
                    });
                });

                ui.add_space(4.0);
                ui.label(RichText::new(&state.progress_status).strong().color(
                    if state.is_paused {
                        p.warning
                    } else if state.last_completed_file.is_some() && !state.is_downloading {
                        p.success
                    } else {
                        p.accent
                    },
                ));

                ui.add_space(4.0);
                let frac = (state.progress_percent / 100.0).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .desired_height(18.0)
                        .text(format!("{:.1}%", state.progress_percent)),
                );

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let speed_str = if state.is_paused {
                        "Speed: 0.0 KB/s (Paused)".to_string()
                    } else {
                        format!("Speed: {}", format_speed(state.progress_speed))
                    };
                    let eta_str = if state.is_paused {
                        "ETA: Paused".to_string()
                    } else if state.progress_eta > 0 {
                        format!("ETA: {}", format_duration(state.progress_eta))
                    } else {
                        "ETA: --:--".to_string()
                    };
                    let size_str = if state.progress_total > 0 {
                        format!(
                            "Size: {} / {}",
                            format_bytes(state.progress_downloaded),
                            format_bytes(state.progress_total)
                        )
                    } else {
                        format!("Size: {}", format_bytes(state.progress_downloaded))
                    };

                    ui.label(RichText::new(speed_str).color(p.text_muted).size(12.0));
                    ui.add_space(16.0);
                    ui.label(RichText::new(eta_str).color(p.text_muted).size(12.0));
                    ui.add_space(16.0);
                    ui.label(RichText::new(size_str).color(p.text_muted).size(12.0));

                    if let Some(ref completed) = state.last_completed_file {
                        if !state.is_downloading {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(ui, VectorIcon::Folder, "Open Folder", p, None)
                                        .clicked()
                                    {
                                        let _ = show_in_file_manager(Path::new(completed));
                                    }
                                    if Path::new(completed).is_file()
                                        && icon_button(
                                            ui,
                                            VectorIcon::Play,
                                            "Open File",
                                            p,
                                            Some(p.accent_border),
                                        )
                                        .clicked()
                                    {
                                        let _ = open_path_in_os(Path::new(completed));
                                    }
                                },
                            );
                        }
                    }
                });

                if let Some(ref completed) = state.last_completed_file {
                    if !state.is_downloading {
                        ui.add_space(4.0);
                        status_badge(
                            ui,
                            &format!("Saved: {completed}"),
                            p.success,
                            p.success_bg,
                            p.success,
                        );
                    }
                }
            });
        });

    action
}
