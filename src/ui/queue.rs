use crate::config::AppConfig;
use crate::icons::VectorIcon;
use crate::theme::{card_frame, ThemePalette};
use crate::ui::{icon_button, status_badge, themed_progress_bar};
use crate::ytdlp::{allocate_task_id, DownloadMode, DownloadTask};
use egui::{Color32, RichText, ScrollArea, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueItemStatus {
    Pending,
    Downloading,
    Paused,
    Processing,
    Completed,
    Failed,
    Cancelled,
}

impl QueueItemStatus {
    pub fn label(&self) -> &'static str {
        match self {
            QueueItemStatus::Pending => "Pending",
            QueueItemStatus::Downloading => "Downloading",
            QueueItemStatus::Paused => "Paused",
            QueueItemStatus::Processing => "Processing",
            QueueItemStatus::Completed => "Completed",
            QueueItemStatus::Failed => "Failed",
            QueueItemStatus::Cancelled => "Cancelled",
        }
    }
}

#[derive(Debug, Clone)]
pub struct QueueItem {
    pub task: DownloadTask,
    pub status: QueueItemStatus,
    pub progress: f32,
    pub error_message: String,
}

pub enum QueueAction {
    StartBatch(Vec<DownloadTask>),
    TogglePause,
    CancelBatch,
    ContinueOnErrorChanged(bool),
}

pub const BATCH_PRESETS: &[&str] = &[
    "Video: Best Quality (MP4)",
    "Video: 1080p FHD (MP4)",
    "Video: 720p HD (MP4)",
    "Audio: MP3 (320 kbps)",
    "Audio: M4A (AAC)",
    "Audio: FLAC Lossless",
];

pub struct QueueState {
    pub bulk_urls_text: String,
    pub selected_preset_idx: usize,
    pub items: Vec<QueueItem>,
    pub is_running: bool,
    pub is_paused: bool,
    pub continue_on_error: bool,
    pub notice: String,
}

impl QueueState {
    pub fn new(continue_on_error: bool) -> Self {
        Self {
            bulk_urls_text: String::new(),
            selected_preset_idx: 0,
            items: Vec::new(),
            is_running: false,
            is_paused: false,
            continue_on_error,
            notice: String::new(),
        }
    }

    pub fn push_task(&mut self, task: DownloadTask) {
        self.items.push(QueueItem {
            task,
            status: QueueItemStatus::Pending,
            progress: 0.0,
            error_message: String::new(),
        });
    }

    pub fn add_bulk_urls(&mut self, cfg: &AppConfig) -> usize {
        let lines: Vec<String> = self
            .bulk_urls_text
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("http://") || l.starts_with("https://"))
            .map(str::to_string)
            .collect();
        if lines.is_empty() {
            return 0;
        }

        let preset = BATCH_PRESETS
            .get(self.selected_preset_idx)
            .copied()
            .unwrap_or(BATCH_PRESETS[0]);
        let (mode, video_q, video_fmt, audio_fmt, audio_br) = match preset {
            "Video: 1080p FHD (MP4)" => (DownloadMode::Video, "1080p", "mp4", "mp3", "320k"),
            "Video: 720p HD (MP4)" => (DownloadMode::Video, "720p", "mp4", "mp3", "320k"),
            "Audio: MP3 (320 kbps)" => (DownloadMode::Audio, "best", "mp4", "mp3", "320k"),
            "Audio: M4A (AAC)" => (DownloadMode::Audio, "best", "mp4", "m4a", "256k"),
            "Audio: FLAC Lossless" => (DownloadMode::Audio, "best", "mp4", "flac", "320k"),
            _ => (DownloadMode::Video, "best", "mp4", "mp3", "320k"),
        };

        let count = lines.len();
        for url in lines {
            self.push_task(DownloadTask {
                task_id: allocate_task_id(),
                url: url.clone(),
                title: url,
                channel: "Pending".to_string(),
                thumbnail_url: String::new(),
                mode,
                video_quality: video_q.to_string(),
                video_format: video_fmt.to_string(),
                audio_format: audio_fmt.to_string(),
                audio_bitrate: audio_br.to_string(),
                embed_thumbnail: cfg.embed_thumbnail,
                embed_metadata: cfg.embed_metadata,
                embed_chapters: cfg.embed_chapters,
                embed_subtitles: cfg.embed_subtitles,
                download_playlist: false,
                download_dir: cfg.download_dir.clone(),
                filename_template: cfg.filename_template.clone(),
            });
        }
        self.bulk_urls_text.clear();
        count
    }

    pub fn runnable_tasks(&self) -> Vec<DownloadTask> {
        self.items
            .iter()
            .filter(|it| {
                matches!(
                    it.status,
                    QueueItemStatus::Pending
                        | QueueItemStatus::Failed
                        | QueueItemStatus::Cancelled
                        | QueueItemStatus::Paused
                )
            })
            .map(|it| it.task.clone())
            .collect()
    }
}

pub fn render_queue_tab(
    ui: &mut Ui,
    state: &mut QueueState,
    cfg: &AppConfig,
    p: &ThemePalette,
) -> Option<QueueAction> {
    let mut action: Option<QueueAction> = None;

    // 1. Bulk URL Importer
    card_frame(p).show(ui, |ui| {
        ui.label(
            RichText::new("Bulk URL Importer (one URL per line)")
                .size(13.5)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::multiline(&mut state.bulk_urls_text)
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .hint_text(
                    "https://www.youtube.com/watch?v=...\nhttps://www.youtube.com/watch?v=...",
                ),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Default Format for Batch:");
            let current_preset = BATCH_PRESETS
                .get(state.selected_preset_idx)
                .copied()
                .unwrap_or(BATCH_PRESETS[0]);
            egui::ComboBox::from_id_salt("queue_batch_preset")
                .selected_text(current_preset)
                .show_ui(ui, |ui| {
                    for (idx, &lbl) in BATCH_PRESETS.iter().enumerate() {
                        ui.selectable_value(&mut state.selected_preset_idx, idx, lbl);
                    }
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(
                    ui,
                    VectorIcon::Plus,
                    "Add URLs to Queue",
                    p,
                    Some(p.accent_border),
                )
                .clicked()
                {
                    let added = state.add_bulk_urls(cfg);
                    if added == 0 {
                        state.notice =
                            "No valid http:// or https:// URLs found in input.".to_string();
                    } else {
                        state.notice = format!("Added {added} URL(s) to batch queue.");
                    }
                }
                if ui.button("Clear Input").clicked() {
                    state.bulk_urls_text.clear();
                }
            });
        });
    });

    ui.add_space(8.0);

    // 2. Queue Controls & List
    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("Batch Queue ({} items)", state.items.len()))
                    .size(13.5)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(8.0);
            if ui
                .checkbox(&mut state.continue_on_error, "Continue queue on error")
                .changed()
            {
                action = Some(QueueAction::ContinueOnErrorChanged(state.continue_on_error));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled_ui(!state.is_running, |ui| {
                        icon_button(
                            ui,
                            VectorIcon::Download,
                            "Start Batch",
                            p,
                            Some(Color32::from_rgb(30, 112, 56)),
                        )
                    })
                    .inner
                    .clicked()
                {
                    let tasks = state.runnable_tasks();
                    if tasks.is_empty() {
                        state.notice = "No pending or failed tasks in the queue.".to_string();
                    } else {
                        state.notice.clear();
                        action = Some(QueueAction::StartBatch(tasks));
                    }
                }

                if ui
                    .add_enabled_ui(state.is_running, |ui| {
                        icon_button(
                            ui,
                            VectorIcon::Cancel,
                            "Stop / Cancel",
                            p,
                            Some(Color32::from_rgb(128, 44, 44)),
                        )
                    })
                    .inner
                    .clicked()
                {
                    action = Some(QueueAction::CancelBatch);
                }

                let (p_icon, p_lbl, p_bg) = if state.is_paused {
                    (
                        VectorIcon::Play,
                        "Resume Queue",
                        Color32::from_rgb(2, 132, 199),
                    )
                } else {
                    (
                        VectorIcon::Pause,
                        "Pause Queue",
                        Color32::from_rgb(161, 98, 7),
                    )
                };
                if ui
                    .add_enabled_ui(state.is_running, |ui| {
                        icon_button(ui, p_icon, p_lbl, p, Some(p_bg))
                    })
                    .inner
                    .clicked()
                {
                    action = Some(QueueAction::TogglePause);
                }

                if ui
                    .add_enabled_ui(!state.is_running && !state.items.is_empty(), |ui| {
                        icon_button(ui, VectorIcon::Trash, "Clear All", p, None)
                    })
                    .inner
                    .clicked()
                {
                    state.items.clear();
                }

                if icon_button(ui, VectorIcon::Check, "Clear Done", p, None).clicked() {
                    state
                        .items
                        .retain(|it| it.status != QueueItemStatus::Completed);
                }
            });
        });

        if !state.notice.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(&state.notice).size(11.5).color(p.accent));
        }

        ui.add_space(6.0);

        if state.items.is_empty() {
            ui.label(
                RichText::new("Queue is empty. Add URLs above or from the Downloader tab.")
                    .color(p.text_muted),
            );
            return;
        }

        let avail_h = ui.available_height().max(200.0);
        let mut move_swap: Option<(usize, usize)> = None;
        let mut remove_idx: Option<usize> = None;
        let mut retry_idx: Option<usize> = None;

        ScrollArea::vertical()
            .id_salt("queue_items_scroll")
            .max_height(avail_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let len = state.items.len();
                for idx in 0..len {
                    let item = &state.items[idx];
                    let is_active_row = matches!(
                        item.status,
                        QueueItemStatus::Downloading
                            | QueueItemStatus::Paused
                            | QueueItemStatus::Processing
                    );
                    let (fg, bg, border) = match item.status {
                        QueueItemStatus::Completed => (p.success, p.success_bg, p.success),
                        QueueItemStatus::Downloading | QueueItemStatus::Processing => {
                            (p.accent, p.accent_soft, p.accent_border)
                        }
                        QueueItemStatus::Paused => (p.warning, p.warning_bg, p.warning),
                        QueueItemStatus::Failed | QueueItemStatus::Cancelled => {
                            (p.danger, p.danger_bg, p.danger)
                        }
                        QueueItemStatus::Pending => (p.text_muted, p.bg_input, p.border),
                    };

                    egui::Frame::new()
                        .fill(p.bg_input)
                        .stroke(egui::Stroke::new(1.0_f32, p.border))
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "#{} [id:{}]",
                                        idx + 1,
                                        item.task.task_id
                                    ))
                                    .size(11.5)
                                    .color(p.text_muted),
                                );
                                let left_w = (ui.available_width() - 320.0).max(200.0);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(left_w, 0.0),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&item.task.title)
                                                    .strong()
                                                    .color(p.text_primary),
                                            )
                                            .wrap(),
                                        );
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(item.task.format_summary())
                                                    .size(11.5)
                                                    .color(p.accent),
                                            );
                                            status_badge(ui, item.status.label(), fg, bg, border);
                                            if !item.error_message.is_empty() {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&item.error_message)
                                                            .size(11.0)
                                                            .color(p.danger),
                                                    )
                                                    .wrap(),
                                                );
                                            }
                                        });
                                    },
                                );

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add_enabled_ui(!is_active_row, |ui| {
                                                icon_button(ui, VectorIcon::Trash, "", p, None)
                                            })
                                            .inner
                                            .on_hover_text("Remove from queue")
                                            .clicked()
                                        {
                                            remove_idx = Some(idx);
                                        }

                                        if matches!(
                                            item.status,
                                            QueueItemStatus::Failed | QueueItemStatus::Cancelled
                                        ) && !state.is_running
                                            && icon_button(
                                                ui,
                                                VectorIcon::Refresh,
                                                "Retry",
                                                p,
                                                None,
                                            )
                                            .clicked()
                                        {
                                            retry_idx = Some(idx);
                                        }

                                        if ui
                                            .add_enabled_ui(!is_active_row && idx + 1 < len, |ui| {
                                                icon_button(ui, VectorIcon::ArrowDown, "", p, None)
                                            })
                                            .inner
                                            .on_hover_text("Move down")
                                            .clicked()
                                        {
                                            move_swap = Some((idx, idx + 1));
                                        }

                                        if ui
                                            .add_enabled_ui(!is_active_row && idx > 0, |ui| {
                                                icon_button(ui, VectorIcon::ArrowUp, "", p, None)
                                            })
                                            .inner
                                            .on_hover_text("Move up")
                                            .clicked()
                                        {
                                            move_swap = Some((idx, idx - 1));
                                        }

                                        themed_progress_bar(
                                            ui,
                                            (item.progress / 100.0).clamp(0.0, 1.0),
                                            140.0,
                                            18.0,
                                            Some(&format!("{:.0}%", item.progress)),
                                            p,
                                        );
                                    },
                                );
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some((a, b)) = move_swap {
            state.items.swap(a, b);
        }
        if let Some(i) = remove_idx {
            state.items.remove(i);
        }
        if let Some(i) = retry_idx {
            state.items[i].status = QueueItemStatus::Pending;
            state.items[i].progress = 0.0;
            state.items[i].error_message.clear();
        }
    });

    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bulk_urls_preserves_duplicates_with_unique_ids_and_skips_invalid() {
        let cfg = AppConfig::default();
        let mut q = QueueState::new(true);
        q.bulk_urls_text =
            "https://example.com/v1\nnot-a-url\n\nhttps://example.com/v1\nhttp://example.com/v2"
                .to_string();
        let count = q.add_bulk_urls(&cfg);
        assert_eq!(count, 3);
        assert_eq!(q.items.len(), 3);
        assert_ne!(q.items[0].task.task_id, q.items[1].task.task_id);
        assert_eq!(q.items[0].task.url, q.items[1].task.url);
        assert_eq!(q.items[2].task.url, "http://example.com/v2");
        assert!(q.bulk_urls_text.is_empty());
    }
}
