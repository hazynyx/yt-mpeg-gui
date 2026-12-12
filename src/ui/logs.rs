use crate::icons::VectorIcon;
use crate::theme::{card_frame, ThemePalette};
use crate::ui::icon_button;
use egui::{Color32, RichText, ScrollArea, Ui};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    InfoAndErrors,
    WarningAndErrors,
    ErrorsOnly,
}

impl LogFilter {
    pub fn label(&self) -> &'static str {
        match self {
            LogFilter::All => "All Levels",
            LogFilter::InfoAndErrors => "INFO, WARNING & ERROR",
            LogFilter::WarningAndErrors => "WARNING & ERROR",
            LogFilter::ErrorsOnly => "ERROR Only",
        }
    }

    pub fn all() -> &'static [LogFilter] {
        &[
            LogFilter::All,
            LogFilter::InfoAndErrors,
            LogFilter::WarningAndErrors,
            LogFilter::ErrorsOnly,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: String,
    pub message: String,
}

pub struct LogsState {
    pub entries: Vec<LogEntry>,
    pub filter: LogFilter,
    pub search_query: String,
    pub auto_scroll: bool,
    pub status_notice: String,
    pub log_file: Option<PathBuf>,
}

impl Default for LogsState {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            filter: LogFilter::All,
            search_query: String::new(),
            auto_scroll: true,
            status_notice: String::new(),
            log_file: None,
        }
    }
}

const MAX_LOG_FILE_BYTES: u64 = 1_048_576;

impl LogsState {
    pub fn with_log_file(path: PathBuf) -> Self {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(meta) = fs::metadata(&path) {
            if meta.len() > MAX_LOG_FILE_BYTES {
                let backup = path.with_extension("log.1");
                let _ = fs::remove_file(&backup);
                let _ = fs::rename(&path, &backup);
            }
        }
        Self {
            log_file: Some(path),
            ..Self::default()
        }
    }

    pub fn push(&mut self, level: &str, message: impl Into<String>) {
        let now = chrono::Local::now();
        let ts = now.format("%H:%M:%S").to_string();
        let level_upper = level.to_ascii_uppercase();
        let msg = message.into();
        if let Some(ref path) = self.log_file {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(
                    file,
                    "[{}] [{}] {}",
                    now.format("%Y-%m-%d %H:%M:%S"),
                    level_upper,
                    msg
                );
            }
        }
        self.entries.push(LogEntry {
            timestamp: ts,
            level: level_upper,
            message: msg,
        });
        if self.entries.len() > 3000 {
            let overflow = self.entries.len() - 3000;
            self.entries.drain(0..overflow);
        }
    }

    fn matches(&self, entry: &LogEntry) -> bool {
        match self.filter {
            LogFilter::All => {}
            LogFilter::InfoAndErrors => {
                if entry.level == "DEBUG" {
                    return false;
                }
            }
            LogFilter::WarningAndErrors => {
                if entry.level == "DEBUG" || entry.level == "INFO" || entry.level == "SUCCESS" {
                    return false;
                }
            }
            LogFilter::ErrorsOnly => {
                if entry.level != "ERROR" {
                    return false;
                }
            }
        }

        let q = self.search_query.trim().to_ascii_lowercase();
        q.is_empty()
            || entry.message.to_ascii_lowercase().contains(&q)
            || entry.level.to_ascii_lowercase().contains(&q)
    }
}

pub fn render_logs_tab(ui: &mut Ui, state: &mut LogsState, p: &ThemePalette) {
    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Diagnostic & Execution Logs")
                    .size(14.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(8.0);
            ui.label(RichText::new("Filter:").color(p.text_muted));
            egui::ComboBox::from_id_salt("logs_level_filter")
                .selected_text(state.filter.label())
                .show_ui(ui, |ui| {
                    for &opt in LogFilter::all() {
                        ui.selectable_value(&mut state.filter, opt, opt.label());
                    }
                });

            ui.add(
                egui::TextEdit::singleline(&mut state.search_query)
                    .hint_text("Search logs...")
                    .desired_width(220.0),
            );

            ui.checkbox(&mut state.auto_scroll, "Auto-scroll");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, VectorIcon::Trash, "Clear", p, None).clicked() {
                    state.entries.clear();
                    state.status_notice = "Logs cleared.".to_string();
                }

                if icon_button(ui, VectorIcon::Folder, "Export...", p, None).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("yt-mpeg-gui.log")
                        .add_filter("Log Files", &["log", "txt"])
                        .save_file()
                    {
                        let text: String = state
                            .entries
                            .iter()
                            .map(|e| format!("[{}] [{}] {}\n", e.timestamp, e.level, e.message))
                            .collect();
                        match std::fs::write(&path, text) {
                            Ok(_) => {
                                state.status_notice =
                                    format!("Exported logs to {}", path.display());
                            }
                            Err(e) => {
                                state.status_notice = format!("Export failed: {e}");
                            }
                        }
                    }
                }

                if icon_button(ui, VectorIcon::Copy, "Copy Logs", p, None).clicked() {
                    let text: String = state
                        .entries
                        .iter()
                        .map(|e| format!("[{}] [{}] {}", e.timestamp, e.level, e.message))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        if cb.set_text(text).is_ok() {
                            state.status_notice = "All logs copied to clipboard.".to_string();
                        }
                    }
                }
            });
        });

        if !state.status_notice.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(&state.status_notice)
                    .size(11.5)
                    .color(p.accent),
            );
        }
    });

    ui.add_space(8.0);

    egui::Frame::new()
        .fill(p.bg_input)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            let avail_h = ui.available_height().max(240.0);
            ScrollArea::vertical()
                .id_salt("logs_scroll_area")
                .max_height(avail_h)
                .auto_shrink([false, false])
                .stick_to_bottom(state.auto_scroll)
                .show(ui, |ui| {
                    let mut count = 0usize;
                    for entry in &state.entries {
                        if !state.matches(entry) {
                            continue;
                        }
                        count += 1;
                        let lvl_color = match entry.level.as_str() {
                            "ERROR" => p.danger,
                            "WARNING" => p.warning,
                            "SUCCESS" => p.success,
                            "DEBUG" => p.text_muted,
                            _ => p.accent,
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new(format!("[{}]", entry.timestamp))
                                    .monospace()
                                    .size(12.0)
                                    .color(p.text_muted),
                            );
                            ui.label(
                                RichText::new(format!("[{}]", entry.level))
                                    .monospace()
                                    .strong()
                                    .size(12.0)
                                    .color(lvl_color),
                            );
                            ui.label(
                                RichText::new(&entry.message)
                                    .monospace()
                                    .size(12.0)
                                    .color(Color32::from_rgb(218, 226, 236)),
                            );
                        });
                    }
                    if count == 0 {
                        ui.label(
                            RichText::new("No log lines match the current filter.")
                                .color(p.text_muted),
                        );
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_state_persists_to_disk_and_rotates_oversized_file() {
        let base = std::env::temp_dir().join(format!("yt_mpeg_logs_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let log_path = base.join("yt-mpeg-gui.log");

        // Pre-seed oversized log file to trigger rotation
        let oversized = vec![b'x'; (MAX_LOG_FILE_BYTES as usize) + 64];
        fs::write(&log_path, &oversized).unwrap();

        let mut logs = LogsState::with_log_file(log_path.clone());
        assert!(log_path.with_extension("log.1").is_file());

        logs.push("INFO", "Engine initialized");
        let content = fs::read_to_string(&log_path).unwrap();
        assert!(content.contains("[INFO] Engine initialized"));

        let _ = fs::remove_dir_all(&base);
    }
}
