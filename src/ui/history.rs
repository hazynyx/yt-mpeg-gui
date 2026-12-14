use crate::config::HistoryEntry;
use crate::icons::VectorIcon;
use crate::paths::{open_path_in_os, show_in_file_manager};
use crate::theme::{card_frame, ThemePalette};
use crate::ui::{format_bytes, icon_button, icon_button_colored, section_header, status_badge};
use egui::{RichText, ScrollArea, Ui};
use std::path::Path;

pub enum HistoryAction {
    Redownload(HistoryEntry),
    Delete { id: String, timestamp: u64 },
    ClearAll,
}

#[derive(Default)]
pub struct HistoryState {
    pub items: Vec<HistoryEntry>,
    pub search_query: String,
    pub confirm_clear_open: bool,
    pub notice: String,
}

pub fn render_history_tab(
    ui: &mut Ui,
    state: &mut HistoryState,
    p: &ThemePalette,
) -> Option<HistoryAction> {
    let mut action: Option<HistoryAction> = None;

    let q = state.search_query.trim().to_ascii_lowercase();
    let filtered_indices: Vec<usize> = state
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            if q.is_empty() {
                return true;
            }
            item.title.to_ascii_lowercase().contains(&q)
                || item.channel.to_ascii_lowercase().contains(&q)
                || item.url.to_ascii_lowercase().contains(&q)
                || item.format.to_ascii_lowercase().contains(&q)
        })
        .map(|(i, _)| i)
        .collect();

    card_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            section_header(
                ui,
                VectorIcon::History,
                &format!("Download History ({} items)", filtered_indices.len()),
                p,
            );
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::singleline(&mut state.search_query)
                    .hint_text("Search by title, channel, URL, or format...")
                    .desired_width(300.0),
            );
            if !state.search_query.is_empty() && ui.button("Clear Search").clicked() {
                state.search_query.clear();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(!state.items.is_empty(), egui::Button::new("Clear History"))
                    .clicked()
                {
                    state.confirm_clear_open = true;
                }
            });
        });

        if !state.notice.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(&state.notice).size(11.5).color(p.accent));
        }
    });

    if state.confirm_clear_open {
        egui::Window::new("Confirm Clear History")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                ui.label("Are you sure you want to remove all download history entries?");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if icon_button(
                        ui,
                        VectorIcon::Trash,
                        "Yes, Clear All",
                        p,
                        Some(p.danger_bg),
                    )
                    .clicked()
                    {
                        action = Some(HistoryAction::ClearAll);
                        state.confirm_clear_open = false;
                        state.notice = "History cleared.".to_string();
                    }
                    if ui.button("Cancel").clicked() {
                        state.confirm_clear_open = false;
                    }
                });
            });
    }

    ui.add_space(8.0);

    if filtered_indices.is_empty() {
        card_frame(p).show(ui, |ui| {
            ui.centered_and_justified(|ui| {
                let msg = if state.items.is_empty() {
                    "No downloads recorded yet."
                } else {
                    "No history entries match your search."
                };
                ui.label(RichText::new(msg).color(p.text_muted));
            });
        });
        return action;
    }

    let avail_h = ui.available_height().max(240.0);
    ScrollArea::vertical()
        .id_salt("history_scroll_area")
        .max_height(avail_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for idx in filtered_indices {
                let item = state.items[idx].clone();
                let date_str = if item.timestamp > 0 {
                    chrono::DateTime::from_timestamp(item.timestamp as i64, 0)
                        .map(|dt| {
                            dt.with_timezone(&chrono::Local)
                                .format("%Y-%m-%d %H:%M")
                                .to_string()
                        })
                        .unwrap_or_else(|| "--".to_string())
                } else {
                    "--".to_string()
                };
                let file_exists =
                    !item.file_path.is_empty() && Path::new(&item.file_path).is_file();

                card_frame(p).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let left_w = (ui.available_width() - 360.0).max(220.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                let title = if item.title.is_empty() {
                                    item.url.clone()
                                } else {
                                    item.title.clone()
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(title)
                                            .strong()
                                            .size(13.5)
                                            .color(p.text_primary),
                                    )
                                    .wrap(),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("{} | {}", item.channel, date_str))
                                            .size(11.5)
                                            .color(p.text_muted),
                                    );
                                    status_badge(
                                        ui,
                                        &item.format,
                                        p.accent,
                                        p.accent_soft,
                                        p.accent_border,
                                    );
                                    if item.file_size > 0 {
                                        ui.label(
                                            RichText::new(format_bytes(item.file_size))
                                                .size(11.5)
                                                .color(p.text_muted),
                                        );
                                    }
                                });
                                if !item.file_path.is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&item.file_path).size(11.0).color(
                                                if file_exists { p.text_muted } else { p.warning },
                                            ),
                                        )
                                        .wrap(),
                                    );
                                }
                            },
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, VectorIcon::Trash, "", p, None)
                                .on_hover_text("Remove from history")
                                .clicked()
                            {
                                action = Some(HistoryAction::Delete {
                                    id: item.id.clone(),
                                    timestamp: item.timestamp,
                                });
                            }

                            if icon_button(ui, VectorIcon::Refresh, "Re-download", p, None)
                                .on_hover_text("Load URL into Downloader")
                                .clicked()
                            {
                                action = Some(HistoryAction::Redownload(item.clone()));
                            }

                            if icon_button(ui, VectorIcon::Copy, "Copy URL", p, None)
                                .on_hover_text("Copy source URL")
                                .clicked()
                            {
                                if let Ok(mut cb) = arboard::Clipboard::new() {
                                    if cb.set_text(item.url.clone()).is_ok() {
                                        state.notice = format!("Copied URL: {}", item.url);
                                    }
                                }
                            }

                            if icon_button(ui, VectorIcon::Folder, "Folder", p, None)
                                .on_hover_text("Show in containing folder")
                                .clicked()
                            {
                                if let Err(e) = show_in_file_manager(Path::new(&item.file_path)) {
                                    state.notice = e;
                                }
                            }

                            if ui
                                .add_enabled_ui(file_exists, |ui| {
                                    icon_button_colored(
                                        ui,
                                        VectorIcon::Play,
                                        "Open",
                                        p,
                                        Some(p.accent),
                                        Some(p.accent_on),
                                    )
                                })
                                .inner
                                .on_hover_text("Open media file")
                                .clicked()
                            {
                                if let Err(e) = open_path_in_os(Path::new(&item.file_path)) {
                                    state.notice = e;
                                }
                            }
                        });
                    });
                });
                ui.add_space(4.0);
            }
        });

    action
}
