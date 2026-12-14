use crate::config::{AppConfig, StorageManager};
use crate::icons::{
    load_color_image_from_bytes, load_texture_from_bytes, paint_icon, VectorIcon, BANNER_BYTES,
    LOGO_PNG_BYTES,
};
use crate::paths::{
    find_ffmpeg_binary, find_ytdlp_binary, open_path_in_os, parse_ffmpeg_short_version,
    query_ffmpeg_version, query_ytdlp_version,
};
use crate::theme::{apply_theme, ThemePalette};
use crate::ui::downloader::{render_downloader_tab, DownloaderAction, DownloaderState};
use crate::ui::history::{render_history_tab, HistoryAction, HistoryState};
use crate::ui::logs::{render_logs_tab, LogsState};
use crate::ui::queue::{render_queue_tab, QueueAction, QueueItemStatus, QueueState};
use crate::ui::settings::{render_settings_tab, SettingsAction, SettingsState};
use crate::ui::updater::{render_updater_tab, UpdaterAction, UpdaterState};
use crate::ui::{icon_button, icon_button_sized, themed_progress_bar};
use crate::updater::{
    cleanup_old_self_update_file, spawn_check_updates, spawn_update_components, UpdateComponent,
    UpdaterEvent, APP_VERSION,
};
use crate::ytdlp::{spawn_analyze_worker, spawn_download_worker, EngineEvent, WorkerControl};
use egui::{Color32, ColorImage, RichText, TextureHandle, TextureOptions, Vec2};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Downloader,
    Queue,
    History,
    Settings,
    Logs,
    Updates,
}

impl ActiveTab {
    fn label(&self) -> &'static str {
        match self {
            ActiveTab::Downloader => "Downloader",
            ActiveTab::Queue => "Batch Queue",
            ActiveTab::History => "History",
            ActiveTab::Settings => "Settings",
            ActiveTab::Logs => "Logs",
            ActiveTab::Updates => "Updates / About",
        }
    }

    fn icon(&self) -> VectorIcon {
        match self {
            ActiveTab::Downloader => VectorIcon::Download,
            ActiveTab::Queue => VectorIcon::Queue,
            ActiveTab::History => VectorIcon::History,
            ActiveTab::Settings => VectorIcon::Settings,
            ActiveTab::Logs => VectorIcon::Logs,
            ActiveTab::Updates => VectorIcon::Refresh,
        }
    }
}

enum AuxEvent {
    ThumbnailReady {
        url: String,
        image: ColorImage,
    },
    LocalEngineProbe {
        ytdlp_ver: Option<String>,
        ffmpeg_ver: Option<String>,
        ffmpeg_path: Option<String>,
    },
}

pub struct YtMpegApp {
    storage: StorageManager,
    config: AppConfig,
    palette: ThemePalette,
    active_tab: ActiveTab,

    logo_texture: Option<TextureHandle>,

    downloader: DownloaderState,
    queue: QueueState,
    history: HistoryState,
    settings: SettingsState,
    logs: LogsState,
    updater: UpdaterState,

    ytdlp_badge_ver: String,
    ffmpeg_badge_ready: bool,
    ffmpeg_badge_label: String,

    status_bar_text: String,
    status_bar_progress: f32,

    single_ctrl: Option<WorkerControl>,
    queue_ctrl: Option<WorkerControl>,
    updater_cancel: Arc<AtomicBool>,

    single_tx: Sender<EngineEvent>,
    single_rx: Receiver<EngineEvent>,
    queue_tx: Sender<EngineEvent>,
    queue_rx: Receiver<EngineEvent>,
    updater_tx: Sender<UpdaterEvent>,
    updater_rx: Receiver<UpdaterEvent>,
    aux_tx: Sender<AuxEvent>,
    aux_rx: Receiver<AuxEvent>,
}

impl YtMpegApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cleanup_old_self_update_file();

        let storage = StorageManager::default_location().unwrap_or_else(|_| {
            StorageManager::new(std::env::temp_dir().join("yt-mpeg-gui"))
                .expect("Failed to initialize fallback storage")
        });
        let config = storage.load_config();
        let history_items = storage.load_history();
        let palette = apply_theme(&cc.egui_ctx, config.theme_accent());

        let logo_texture = load_texture_from_bytes(&cc.egui_ctx, "app_logo", LOGO_PNG_BYTES);
        let banner_texture = load_texture_from_bytes(&cc.egui_ctx, "app_banner", BANNER_BYTES);

        let (single_tx, single_rx) = mpsc::channel();
        let (queue_tx, queue_rx) = mpsc::channel();
        let (updater_tx, updater_rx) = mpsc::channel();
        let (aux_tx, aux_rx) = mpsc::channel();

        let mut logs = LogsState::with_log_file(storage.config_dir.join("yt-mpeg-gui.log"));
        logs.push(
            "INFO",
            format!("Starting YT-DLP & FFmpeg GUI Studio v{APP_VERSION}..."),
        );

        let downloader = DownloaderState::from_config(&config);
        let queue = QueueState::new(config.continue_queue_on_error);
        let history = HistoryState {
            items: history_items,
            ..Default::default()
        };
        let settings = SettingsState::new(config.clone());
        let mut updater = UpdaterState::new(config.check_updates_startup);
        updater.banner_texture = banner_texture;

        let mut app = Self {
            storage,
            config,
            palette,
            active_tab: ActiveTab::Downloader,
            logo_texture,
            downloader,
            queue,
            history,
            settings,
            logs,
            updater,
            ytdlp_badge_ver: "Checking...".to_string(),
            ffmpeg_badge_ready: false,
            ffmpeg_badge_label: "FFmpeg: Checking...".to_string(),
            status_bar_text: "Ready.".to_string(),
            status_bar_progress: 0.0,
            single_ctrl: None,
            queue_ctrl: None,
            updater_cancel: Arc::new(AtomicBool::new(false)),
            single_tx,
            single_rx,
            queue_tx,
            queue_rx,
            updater_tx,
            updater_rx,
            aux_tx,
            aux_rx,
        };

        app.spawn_local_engine_probe();
        if app.config.check_updates_startup {
            app.trigger_update_check();
        }
        app
    }

    fn spawn_local_engine_probe(&self) {
        let tx = self.aux_tx.clone();
        let custom_ff = self.config.custom_ffmpeg_path.clone();
        std::thread::spawn(move || {
            let yt_ver = find_ytdlp_binary().and_then(|p| query_ytdlp_version(&p).ok());
            let ff_path = find_ffmpeg_binary(Some(&custom_ff));
            let ff_ver = ff_path
                .as_ref()
                .and_then(|p| query_ffmpeg_version(p).ok())
                .map(|line| parse_ffmpeg_short_version(&line));
            let ff_path_str = ff_path.map(|p| p.to_string_lossy().into_owned());
            let _ = tx.send(AuxEvent::LocalEngineProbe {
                ytdlp_ver: yt_ver,
                ffmpeg_ver: ff_ver,
                ffmpeg_path: ff_path_str,
            });
        });
    }

    fn trigger_update_check(&mut self) {
        if self.updater.is_checking {
            return;
        }
        self.updater.is_checking = true;
        spawn_check_updates(
            self.storage.clone(),
            self.config.custom_ffmpeg_path.clone(),
            self.updater_tx.clone(),
        );
    }

    fn spawn_thumbnail_fetch(&mut self, url: &str) {
        if url.trim().is_empty() {
            self.downloader.thumbnail_texture = None;
            self.downloader.thumbnail_loading_url.clear();
            return;
        }
        self.downloader.thumbnail_loading_url = url.to_string();
        let url_owned = url.to_string();
        let tx = self.aux_tx.clone();
        std::thread::spawn(move || {
            let client = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(8))
                .build();
            if let Ok(c) = client {
                if let Ok(resp) = c.get(&url_owned).send() {
                    if resp.status().is_success() {
                        if let Ok(bytes) = resp.bytes() {
                            if let Ok(img) = load_color_image_from_bytes(&bytes) {
                                let _ = tx.send(AuxEvent::ThumbnailReady {
                                    url: url_owned,
                                    image: img,
                                });
                            }
                        }
                    }
                }
            }
        });
    }

    fn poll_channels(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.aux_rx.try_recv() {
            match ev {
                AuxEvent::ThumbnailReady { url, image } => {
                    if self.downloader.thumbnail_loading_url == url {
                        let tex =
                            ctx.load_texture(format!("thumb_{url}"), image, TextureOptions::LINEAR);
                        self.downloader.thumbnail_texture = Some(tex);
                        self.downloader.thumbnail_loading_url.clear();
                    }
                }
                AuxEvent::LocalEngineProbe {
                    ytdlp_ver,
                    ffmpeg_ver,
                    ffmpeg_path,
                } => {
                    if let Some(ref v) = ytdlp_ver {
                        self.ytdlp_badge_ver = format!("v{v}");
                        self.updater.snapshot.ytdlp.installed_version = v.clone();
                        self.updater.snapshot.ytdlp.is_missing = false;
                        self.logs.push("INFO", format!("yt-dlp located: v{v}"));
                    } else {
                        self.ytdlp_badge_ver = "Missing".to_string();
                        self.updater.snapshot.ytdlp.installed_version = "Not Found".to_string();
                        self.updater.snapshot.ytdlp.is_missing = true;
                        self.logs.push(
                            "WARNING",
                            "yt-dlp binary not found. Open Updates / About to install.",
                        );
                    }

                    if let (Some(ver), Some(path)) = (ffmpeg_ver, ffmpeg_path) {
                        self.ffmpeg_badge_ready = true;
                        self.ffmpeg_badge_label = "FFmpeg: Ready".to_string();
                        self.updater.snapshot.ffmpeg.installed_version = ver.clone();
                        self.updater.snapshot.ffmpeg.is_missing = false;
                        self.logs
                            .push("INFO", format!("FFmpeg located: {path} ({ver})"));
                    } else {
                        self.ffmpeg_badge_ready = false;
                        self.ffmpeg_badge_label = "FFmpeg: Not Found".to_string();
                        self.updater.snapshot.ffmpeg.installed_version = "Not Found".to_string();
                        self.updater.snapshot.ffmpeg.is_missing = true;
                        self.logs.push(
                            "WARNING",
                            "FFmpeg binary not detected. Open Updates / About to install.",
                        );
                    }
                }
            }
        }

        while let Ok(ev) = self.single_rx.try_recv() {
            match ev {
                EngineEvent::Log { level, message } => {
                    self.logs.push(&level, message);
                }
                EngineEvent::AnalyzeSucceeded(info) => {
                    self.downloader.is_analyzing = false;
                    self.downloader.analyze_error = None;
                    let thumb = info.thumbnail.clone();
                    self.downloader.download_playlist = false;
                    self.downloader.media_info = Some(info);
                    self.spawn_thumbnail_fetch(&thumb);
                    self.status_bar_text = "Media analysis complete.".to_string();
                }
                EngineEvent::AnalyzeFailed(err) => {
                    self.downloader.is_analyzing = false;
                    self.downloader.analyze_error = Some(err.clone());
                    self.logs.push("ERROR", format!("Analyze failed: {err}"));
                    self.status_bar_text = "Media analysis failed.".to_string();
                }
                EngineEvent::TaskStarted { title, .. } => {
                    self.downloader.progress_status = format!("Status: Downloading... {title}");
                    self.status_bar_text = format!("Downloading: {title}");
                }
                EngineEvent::Progress(p) => {
                    self.downloader.progress_percent = p.percent;
                    self.downloader.progress_downloaded = p.downloaded_bytes;
                    self.downloader.progress_total = p.total_bytes;
                    self.downloader.progress_speed = p.speed_bytes_per_sec;
                    self.downloader.progress_eta = p.eta_secs;
                    self.status_bar_progress = (p.percent / 100.0).clamp(0.0, 1.0);
                    if p.status == "paused" || self.downloader.is_paused {
                        self.downloader.progress_status =
                            "Status: Paused (Click Resume to continue)".to_string();
                    } else if p.status == "processing" {
                        self.downloader.progress_status =
                            format!("Status: Processing / Merging (FFmpeg)... {}", p.filename);
                    } else {
                        self.downloader.progress_status =
                            format!("Status: Downloading... {}", p.filename);
                    }
                }
                EngineEvent::TaskFinished { entry, .. } => {
                    let saved_path = entry.file_path.clone();
                    let title = entry.title.clone();
                    if let Ok(updated) = self.storage.add_history_entry(entry) {
                        self.history.items = updated;
                    }
                    self.downloader.last_completed_file = Some(saved_path);
                    self.downloader.progress_percent = 100.0;
                    self.downloader.progress_status =
                        "Status: Download Completed Successfully!".to_string();
                    self.status_bar_progress = 1.0;
                    self.status_bar_text = format!("Completed: {title}");
                }
                EngineEvent::TaskFailed { url, error, .. } => {
                    self.downloader.progress_status = format!("Status: Download Failed ({error})");
                    self.status_bar_text = "Download failed.".to_string();
                    if self.downloader.add_to_queue_on_error {
                        if let Some(mut failed_task) = self.downloader.active_task.take() {
                            failed_task.task_id = crate::ytdlp::allocate_task_id();
                            self.queue.push_task(failed_task);
                            self.logs.push(
                                "INFO",
                                format!("Added failed download to Batch Queue: {url}"),
                            );
                        }
                    }
                }
                EngineEvent::BatchFinished { cancelled } => {
                    self.downloader.is_downloading = false;
                    self.downloader.is_paused = false;
                    self.downloader.active_task_id = None;
                    self.downloader.active_task = None;
                    self.single_ctrl = None;
                    if cancelled {
                        self.downloader.progress_status = "Status: Cancelled".to_string();
                        self.status_bar_text = "Download cancelled.".to_string();
                    }
                }
            }
        }

        while let Ok(ev) = self.queue_rx.try_recv() {
            match ev {
                EngineEvent::Log { level, message } => {
                    self.logs.push(&level, message);
                }
                EngineEvent::TaskStarted { task_id, title } => {
                    if let Some(it) = self
                        .queue
                        .items
                        .iter_mut()
                        .find(|i| i.task.task_id == task_id)
                    {
                        it.status = QueueItemStatus::Downloading;
                        it.error_message.clear();
                    }
                    self.status_bar_text = format!("Batch downloading: {title}");
                }
                EngineEvent::Progress(p) => {
                    if let Some(it) = self
                        .queue
                        .items
                        .iter_mut()
                        .find(|i| i.task.task_id == p.task_id)
                    {
                        it.progress = p.percent;
                        it.status = if p.status == "paused" || self.queue.is_paused {
                            QueueItemStatus::Paused
                        } else if p.status == "processing" {
                            QueueItemStatus::Processing
                        } else {
                            QueueItemStatus::Downloading
                        };
                    }
                    self.update_queue_total_progress();
                }
                EngineEvent::TaskFinished { task_id, entry } => {
                    let title = entry.title.clone();
                    if let Some(it) = self
                        .queue
                        .items
                        .iter_mut()
                        .find(|i| i.task.task_id == task_id)
                    {
                        it.status = QueueItemStatus::Completed;
                        it.progress = 100.0;
                        if !title.is_empty() {
                            it.task.title = title.clone();
                        }
                    }
                    if let Ok(updated) = self.storage.add_history_entry(entry) {
                        self.history.items = updated;
                    }
                    self.update_queue_total_progress();
                }
                EngineEvent::TaskFailed { task_id, error, .. } => {
                    if let Some(it) = self
                        .queue
                        .items
                        .iter_mut()
                        .find(|i| i.task.task_id == task_id)
                    {
                        it.status = QueueItemStatus::Failed;
                        it.error_message = error;
                    }
                    self.update_queue_total_progress();
                }
                EngineEvent::BatchFinished { cancelled } => {
                    self.queue.is_running = false;
                    self.queue.is_paused = false;
                    self.queue_ctrl = None;
                    if cancelled {
                        for it in &mut self.queue.items {
                            if matches!(
                                it.status,
                                QueueItemStatus::Downloading
                                    | QueueItemStatus::Paused
                                    | QueueItemStatus::Processing
                            ) {
                                it.status = QueueItemStatus::Cancelled;
                            }
                        }
                        self.status_bar_text = "Batch queue cancelled.".to_string();
                    } else {
                        self.status_bar_text = "Batch queue finished.".to_string();
                    }
                    self.update_queue_total_progress();
                }
                EngineEvent::AnalyzeSucceeded(_) | EngineEvent::AnalyzeFailed(_) => {}
            }
        }

        while let Ok(ev) = self.updater_rx.try_recv() {
            match ev {
                UpdaterEvent::CheckStarted => {
                    self.updater.is_checking = true;
                }
                UpdaterEvent::CheckFinished(snap) => {
                    let snap = *snap;
                    self.updater.is_checking = false;
                    self.ytdlp_badge_ver = if snap.ytdlp.is_missing {
                        "Missing".to_string()
                    } else if snap.ytdlp.update_available {
                        format!("v{} (Update)", snap.ytdlp.installed_version)
                    } else {
                        format!("v{}", snap.ytdlp.installed_version)
                    };
                    self.ffmpeg_badge_ready = !snap.ffmpeg.is_missing;
                    self.ffmpeg_badge_label = if snap.ffmpeg.is_missing {
                        "FFmpeg: Missing".to_string()
                    } else if snap.ffmpeg.update_available {
                        "FFmpeg: Update".to_string()
                    } else {
                        "FFmpeg: Ready".to_string()
                    };
                    if snap.ytdlp.update_available {
                        self.logs.push(
                            "INFO",
                            format!("Newer yt-dlp available: v{}", snap.ytdlp.latest_version),
                        );
                    }
                    if snap.ffmpeg.update_available {
                        self.logs.push(
                            "INFO",
                            format!(
                                "Newer FFmpeg build available: {}",
                                snap.ffmpeg.latest_version
                            ),
                        );
                    }
                    if snap.app.update_available {
                        self.logs.push(
                            "INFO",
                            format!(
                                "Newer yt-mpeg-gui release available: v{}",
                                snap.app.latest_version
                            ),
                        );
                    }
                    self.updater.snapshot = snap;
                }
                UpdaterEvent::Progress {
                    component,
                    percent,
                    status,
                    speed_info,
                } => {
                    let p = self.updater.progress_mut(component);
                    p.percent = percent;
                    p.status = status;
                    p.speed_info = speed_info;
                    p.result_message.clear();
                    p.failed = false;
                }
                UpdaterEvent::ComponentFinished {
                    component,
                    success,
                    message,
                    restart_required,
                } => {
                    if restart_required {
                        self.updater.restart_required = true;
                    }
                    let p = self.updater.progress_mut(component);
                    p.failed = !success;
                    p.result_message = message;
                    if success {
                        p.percent = 100.0;
                    }
                }
                UpdaterEvent::AllUpdatesFinished {
                    success,
                    summary,
                    restart_required,
                } => {
                    self.updater.is_updating = false;
                    if restart_required {
                        self.updater.restart_required = true;
                    }
                    self.updater.summary_notice = summary;
                    if success {
                        self.spawn_local_engine_probe();
                        self.trigger_update_check();
                    }
                }
                UpdaterEvent::Log { level, message } => {
                    self.logs.push(&level, message);
                }
            }
        }
    }

    fn update_queue_total_progress(&mut self) {
        if self.queue.items.is_empty() {
            self.status_bar_progress = 0.0;
            return;
        }
        let sum: f32 = self.queue.items.iter().map(|i| i.progress).sum();
        self.status_bar_progress = (sum / (self.queue.items.len() as f32 * 100.0)).clamp(0.0, 1.0);
    }

    fn start_updater(&mut self, components: Vec<UpdateComponent>) {
        if self.updater.is_updating || components.is_empty() {
            return;
        }
        for &c in &components {
            let p = self.updater.progress_mut(c);
            p.percent = 0.0;
            p.status = "Queued...".to_string();
            p.speed_info.clear();
            p.result_message.clear();
            p.failed = false;
        }
        self.updater.is_updating = true;
        self.updater.summary_notice.clear();
        self.updater_cancel = Arc::new(AtomicBool::new(false));
        spawn_update_components(
            self.storage.clone(),
            self.updater.snapshot.clone(),
            components,
            self.updater_cancel.clone(),
            self.updater_tx.clone(),
        );
    }
}

impl eframe::App for YtMpegApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_channels(ctx);

        let busy = self.downloader.is_analyzing
            || self.downloader.is_downloading
            || self.queue.is_running
            || self.updater.is_checking
            || self.updater.is_updating
            || !self.downloader.thumbnail_loading_url.is_empty();
        if busy {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        let p = self.palette;

        // Left Navigation Sidebar (Stitch design system, top-down layout immune to overlap)
        let compact_rail = ctx.screen_rect().width() < 960.0;
        let sidebar_w = if compact_rail { 62.0 } else { 200.0 };
        let mut active_tab = self.active_tab;
        let mut open_downloads = false;
        let yt_dot = if self.updater.snapshot.ytdlp.is_missing {
            p.danger
        } else if self.updater.snapshot.ytdlp.update_available {
            p.warning
        } else {
            p.success
        };
        let yt_lbl = format!("yt-dlp {}", self.ytdlp_badge_ver);
        let ff_dot = if !self.ffmpeg_badge_ready {
            p.danger
        } else if self.updater.snapshot.ffmpeg.update_available {
            p.warning
        } else {
            p.success
        };
        let ff_lbl = self.ffmpeg_badge_label.clone();
        let (app_dot, app_lbl) = if self.updater.snapshot.app.update_available {
            (
                p.accent,
                format!(
                    "App v{APP_VERSION} -> v{}",
                    self.updater.snapshot.app.latest_version
                ),
            )
        } else {
            (p.accent, "App Up to Date".to_string())
        };

        render_left_sidebar(
            ctx,
            sidebar_w,
            compact_rail,
            self.logo_texture.as_ref(),
            self.queue.items.len(),
            &yt_lbl,
            yt_dot,
            &ff_lbl,
            ff_dot,
            &app_lbl,
            app_dot,
            &mut active_tab,
            &mut open_downloads,
            &p,
        );
        self.active_tab = active_tab;
        if open_downloads {
            let dir = PathBuf::from(&self.config.download_dir);
            let _ = std::fs::create_dir_all(&dir);
            let _ = open_path_in_os(&dir);
        }

        // Bottom Status Bar
        render_bottom_status_bar(ctx, &self.status_bar_text, self.status_bar_progress, &p);

        // Central View
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg_app)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| match self.active_tab {
                ActiveTab::Downloader => {
                    if let Some(act) = render_downloader_tab(ui, &mut self.downloader, &p) {
                        match act {
                            DownloaderAction::Analyze(url) => {
                                self.downloader.is_analyzing = true;
                                self.downloader.analyze_error = None;
                                self.downloader.thumbnail_texture = None;
                                self.status_bar_text = format!("Analyzing: {url}");
                                spawn_analyze_worker(
                                    url,
                                    self.config.clone(),
                                    self.single_tx.clone(),
                                );
                            }
                            DownloaderAction::StartDownload(task) => {
                                self.downloader.is_downloading = true;
                                self.downloader.is_paused = false;
                                self.downloader.active_task_id = Some(task.task_id);
                                self.downloader.active_task = Some(task.clone());
                                self.downloader.last_completed_file = None;
                                self.downloader.progress_percent = 0.0;
                                self.downloader.progress_downloaded = 0;
                                self.downloader.progress_total = 0;
                                self.downloader.progress_speed = 0.0;
                                self.downloader.progress_eta = 0;
                                self.downloader.progress_status =
                                    format!("Status: Starting... {}", task.title);

                                let ctrl = WorkerControl::new();
                                self.single_ctrl = Some(ctrl.clone());
                                spawn_download_worker(
                                    vec![task],
                                    self.config.clone(),
                                    false,
                                    ctrl,
                                    self.single_tx.clone(),
                                );
                            }
                            DownloaderAction::TogglePause => {
                                if let Some(ref ctrl) = self.single_ctrl {
                                    match ctrl.toggle_pause() {
                                        Ok(paused) => {
                                            self.downloader.is_paused = paused;
                                            let msg = if paused {
                                                "Download paused."
                                            } else {
                                                "Download resumed."
                                            };
                                            self.downloader.progress_status =
                                                format!("Status: {msg}");
                                            self.logs.push("INFO", msg);
                                        }
                                        Err(e) => {
                                            self.logs.push("WARNING", e);
                                        }
                                    }
                                }
                            }
                            DownloaderAction::CancelDownload => {
                                if let Some(ref ctrl) = self.single_ctrl {
                                    ctrl.cancel();
                                    self.downloader.progress_status =
                                        "Status: Cancelling...".to_string();
                                }
                            }
                            DownloaderAction::AddToQueue(task) => {
                                self.queue.push_task(task);
                                self.active_tab = ActiveTab::Queue;
                            }
                            DownloaderAction::OpenSettings => {
                                self.active_tab = ActiveTab::Settings;
                            }
                        }
                    }
                }
                ActiveTab::Queue => {
                    if let Some(act) = render_queue_tab(ui, &mut self.queue, &self.config, &p) {
                        match act {
                            QueueAction::StartBatch(tasks) => {
                                self.queue.is_running = true;
                                self.queue.is_paused = false;
                                let ctrl = WorkerControl::new();
                                self.queue_ctrl = Some(ctrl.clone());
                                spawn_download_worker(
                                    tasks,
                                    self.config.clone(),
                                    self.queue.continue_on_error,
                                    ctrl,
                                    self.queue_tx.clone(),
                                );
                            }
                            QueueAction::TogglePause => {
                                if let Some(ref ctrl) = self.queue_ctrl {
                                    match ctrl.toggle_pause() {
                                        Ok(paused) => {
                                            self.queue.is_paused = paused;
                                            for it in &mut self.queue.items {
                                                if paused
                                                    && it.status == QueueItemStatus::Downloading
                                                {
                                                    it.status = QueueItemStatus::Paused;
                                                } else if !paused
                                                    && it.status == QueueItemStatus::Paused
                                                {
                                                    it.status = QueueItemStatus::Downloading;
                                                }
                                            }
                                            self.logs.push(
                                                "INFO",
                                                if paused {
                                                    "Batch queue paused."
                                                } else {
                                                    "Batch queue resumed."
                                                },
                                            );
                                        }
                                        Err(e) => {
                                            self.logs.push("WARNING", e);
                                        }
                                    }
                                }
                            }
                            QueueAction::CancelBatch => {
                                if let Some(ref ctrl) = self.queue_ctrl {
                                    ctrl.cancel();
                                }
                            }
                            QueueAction::ContinueOnErrorChanged(val) => {
                                self.config.continue_queue_on_error = val;
                                self.settings.draft.continue_queue_on_error = val;
                                let _ = self.storage.save_config(&self.config);
                            }
                        }
                    }
                }
                ActiveTab::History => {
                    if let Some(act) = render_history_tab(ui, &mut self.history, &p) {
                        match act {
                            HistoryAction::Redownload(entry) => {
                                self.downloader.url_input = entry.url;
                                self.downloader.media_info = None;
                                self.downloader.analyze_error = None;
                                self.downloader.thumbnail_texture = None;
                                self.downloader.thumbnail_loading_url.clear();
                                self.active_tab = ActiveTab::Downloader;
                            }
                            HistoryAction::Delete { id, timestamp } => {
                                if let Ok(updated) =
                                    self.storage.remove_history_entry(&id, timestamp)
                                {
                                    self.history.items = updated;
                                }
                            }
                            HistoryAction::ClearAll => {
                                if self.storage.clear_history().is_ok() {
                                    self.history.items.clear();
                                }
                            }
                        }
                    }
                }
                ActiveTab::Settings => {
                    if let Some(act) = render_settings_tab(ui, &mut self.settings, &p) {
                        match act {
                            SettingsAction::Save(new_cfg) => {
                                let new_cfg = *new_cfg;
                                self.palette = apply_theme(ctx, new_cfg.theme_accent());
                                self.config = new_cfg.clone();
                                self.queue.continue_on_error = new_cfg.continue_queue_on_error;
                                self.updater.check_startup = new_cfg.check_updates_startup;
                                self.downloader.download_dir = new_cfg.download_dir.clone();
                                self.downloader.filename_template =
                                    new_cfg.filename_template.clone();
                                self.downloader.embed_thumbnail = new_cfg.embed_thumbnail;
                                self.downloader.embed_metadata = new_cfg.embed_metadata;
                                self.downloader.embed_chapters = new_cfg.embed_chapters;
                                self.downloader.embed_subtitles = new_cfg.embed_subtitles;
                                if let Err(e) = self.storage.save_config(&self.config) {
                                    self.settings.notice = format!("Failed to save config: {e}");
                                    self.logs
                                        .push("ERROR", format!("Failed to save config: {e}"));
                                } else {
                                    self.logs.push("SUCCESS", "Settings saved.");
                                    self.spawn_local_engine_probe();
                                }
                            }
                            SettingsAction::ThemeChanged(accent) => {
                                self.palette = apply_theme(ctx, accent);
                                self.config.theme = accent.as_str().to_string();
                                let _ = self.storage.save_config(&self.config);
                            }
                            SettingsAction::OpenUpdater => {
                                self.active_tab = ActiveTab::Updates;
                            }
                        }
                    }
                }
                ActiveTab::Logs => {
                    render_logs_tab(ui, &mut self.logs, &p);
                }
                ActiveTab::Updates => {
                    if let Some(act) = render_updater_tab(ui, &mut self.updater, &p) {
                        match act {
                            UpdaterAction::CheckAll => {
                                self.trigger_update_check();
                            }
                            UpdaterAction::UpdateSingle(comp) => {
                                self.start_updater(vec![comp]);
                            }
                            UpdaterAction::UpdateAllOutdated => {
                                let comps = self.updater.snapshot.outdated_components();
                                self.start_updater(comps);
                            }
                            UpdaterAction::CancelUpdates => {
                                self.updater_cancel
                                    .store(true, std::sync::atomic::Ordering::SeqCst);
                            }
                            UpdaterAction::ToggleStartupCheck(val) => {
                                self.config.check_updates_startup = val;
                                self.settings.draft.check_updates_startup = val;
                                let _ = self.storage.save_config(&self.config);
                            }
                        }
                    }
                }
            });
    }
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
struct SidebarLayoutMetrics {
    panel_rect: egui::Rect,
    nav_rects: [egui::Rect; 6],
    status_card_rect: egui::Rect,
}

impl Default for SidebarLayoutMetrics {
    fn default() -> Self {
        Self {
            panel_rect: egui::Rect::NOTHING,
            nav_rects: [egui::Rect::NOTHING; 6],
            status_card_rect: egui::Rect::NOTHING,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_left_sidebar(
    ctx: &egui::Context,
    sidebar_w: f32,
    compact_rail: bool,
    logo_texture: Option<&TextureHandle>,
    queue_len: usize,
    yt_lbl: &str,
    yt_dot: Color32,
    ff_lbl: &str,
    ff_dot: Color32,
    app_lbl: &str,
    app_dot: Color32,
    active_tab: &mut ActiveTab,
    open_downloads: &mut bool,
    p: &ThemePalette,
) -> SidebarLayoutMetrics {
    let mut metrics = SidebarLayoutMetrics::default();
    let bottom_h_id = egui::Id::new(if compact_rail {
        "sidebar_bottom_h_compact"
    } else {
        "sidebar_bottom_h_full"
    });
    let prev_bottom_h = ctx
        .data(|d| d.get_temp::<f32>(bottom_h_id))
        .unwrap_or(if compact_rail { 126.0 } else { 222.0 });

    egui::SidePanel::left("left_nav_sidebar")
        .resizable(false)
        .exact_width(sidebar_w)
        .frame(
            egui::Frame::new()
                .fill(p.bg_sidebar)
                .stroke(egui::Stroke::new(1.0_f32, p.border))
                .inner_margin(egui::Margin::symmetric(
                    if compact_rail { 8 } else { 10 },
                    12,
                )),
        )
        .show(ctx, |ui| {
            metrics.panel_rect = ui.max_rect();

            // Top Brand Header
            if compact_rail {
                ui.vertical_centered(|ui| {
                    if let Some(logo) = logo_texture {
                        ui.image((logo.id(), Vec2::splat(30.0)));
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    if let Some(logo) = logo_texture {
                        ui.image((logo.id(), Vec2::splat(30.0)));
                        ui.add_space(4.0);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new("YT-DLP & FFmpeg")
                                .size(13.5)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(RichText::new("yt-mpeg-gui").size(10.5).color(p.text_muted));
                            egui::Frame::new()
                                .fill(p.bg_card)
                                .stroke(egui::Stroke::new(1.0_f32, p.border))
                                .corner_radius(egui::CornerRadius::same(4))
                                .inner_margin(egui::Margin::symmetric(5, 1))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!("v{APP_VERSION}"))
                                            .size(9.5)
                                            .strong()
                                            .color(p.accent),
                                    );
                                });
                        });
                    });
                });
            }

            ui.add_space(14.0);

            // Primary Navigation (Indices 0..4)
            for (idx, &tab) in [
                ActiveTab::Downloader,
                ActiveTab::Queue,
                ActiveTab::History,
                ActiveTab::Settings,
            ]
            .iter()
            .enumerate()
            {
                let selected = *active_tab == tab;
                let count_badge = if tab == ActiveTab::Queue && queue_len > 0 {
                    Some(queue_len)
                } else {
                    None
                };
                let resp = sidebar_nav_button(
                    ui,
                    tab.icon(),
                    tab.label(),
                    selected,
                    count_badge,
                    compact_rail,
                    p,
                );
                metrics.nav_rects[idx] = resp.rect;
                if resp.clicked() {
                    *active_tab = tab;
                }
                ui.add_space(3.0);
            }

            // Explicit Spacer pushing utility nav & status card to the bottom without overlap
            let spacer_h = (ui.available_height() - prev_bottom_h).max(10.0);
            ui.add_space(spacer_h);

            let bottom_start_y = ui.cursor().top();
            ui.add(egui::Separator::default().spacing(6.0));

            for (offset, &tab) in [ActiveTab::Logs, ActiveTab::Updates].iter().enumerate() {
                let selected = *active_tab == tab;
                let resp = sidebar_nav_button(
                    ui,
                    tab.icon(),
                    tab.label(),
                    selected,
                    None,
                    compact_rail,
                    p,
                );
                metrics.nav_rects[4 + offset] = resp.rect;
                if resp.clicked() {
                    *active_tab = tab;
                }
                ui.add_space(3.0);
            }

            ui.add_space(5.0);

            if compact_rail {
                let resp = icon_button(ui, VectorIcon::Folder, "", p, None)
                    .on_hover_text("Open download folder");
                metrics.status_card_rect = resp.rect;
                if resp.clicked() {
                    *open_downloads = true;
                }
            } else {
                metrics.status_card_rect = egui::Frame::new()
                    .fill(p.bg_card)
                    .stroke(egui::Stroke::new(1.0_f32, p.border))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 5.0;

                        if sidebar_status_row(ui, yt_dot, yt_lbl, p)
                            .on_hover_text("Click to manage yt-dlp updates")
                            .clicked()
                        {
                            *active_tab = ActiveTab::Updates;
                        }
                        if sidebar_status_row(ui, ff_dot, ff_lbl, p)
                            .on_hover_text("Click to manage FFmpeg updates")
                            .clicked()
                        {
                            *active_tab = ActiveTab::Updates;
                        }
                        if sidebar_status_row(ui, app_dot, app_lbl, p)
                            .on_hover_text("Open Updates / About")
                            .clicked()
                        {
                            *active_tab = ActiveTab::Updates;
                        }

                        ui.add_space(2.0);
                        let full_w = ui.available_width();
                        if icon_button_sized(
                            ui,
                            VectorIcon::Folder,
                            "Open Downloads",
                            p,
                            None,
                            None,
                            Some(full_w),
                        )
                        .on_hover_text("Open download folder")
                        .clicked()
                        {
                            *open_downloads = true;
                        }
                    })
                    .response
                    .rect;
            }

            let measured_bottom_h = (ui.cursor().top() - bottom_start_y).max(80.0);
            if (measured_bottom_h - prev_bottom_h).abs() > 1.0 {
                ctx.request_repaint();
            }
            ctx.data_mut(|d| d.insert_temp(bottom_h_id, measured_bottom_h));
        });

    metrics
}

fn sidebar_nav_button(
    ui: &mut egui::Ui,
    icon: VectorIcon,
    label: &str,
    selected: bool,
    count_badge: Option<usize>,
    compact: bool,
    p: &ThemePalette,
) -> egui::Response {
    let w = ui.available_width();
    let h = 34.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if selected {
            p.bg_card_alt
        } else if resp.hovered() {
            p.bg_card
        } else {
            Color32::TRANSPARENT
        };
        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(8), bg);
        }
        if selected {
            let pill = egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.top() + 6.0),
                egui::pos2(rect.left() + 3.0, rect.bottom() - 6.0),
            );
            ui.painter().rect_filled(
                pill,
                egui::CornerRadius {
                    nw: 0,
                    sw: 0,
                    ne: 3,
                    se: 3,
                },
                p.accent,
            );
        }

        let fg = if selected {
            p.accent
        } else if resp.hovered() {
            p.text_primary
        } else {
            p.text_muted
        };
        let icon_sz = 16.0;
        if compact {
            let icon_rect = egui::Rect::from_center_size(rect.center(), Vec2::splat(icon_sz));
            paint_icon(ui, icon_rect, icon, fg);
        } else {
            let pad_x = 12.0;
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(rect.left() + pad_x + icon_sz * 0.5, rect.center().y),
                Vec2::splat(icon_sz),
            );
            paint_icon(ui, icon_rect, icon, fg);
            let font_id = egui::FontId::proportional(12.5);
            let text_col = if selected { p.text_primary } else { fg };
            let galley = ui
                .painter()
                .layout_no_wrap(label.to_string(), font_id, text_col);
            let text_pos = egui::pos2(
                icon_rect.right() + 10.0,
                rect.center().y - galley.size().y * 0.5,
            );
            ui.painter().galley(text_pos, galley, text_col);

            if let Some(cnt) = count_badge {
                let badge_txt = cnt.to_string();
                let b_galley = ui.painter().layout_no_wrap(
                    badge_txt,
                    egui::FontId::proportional(10.5),
                    p.text_primary,
                );
                let bw = (b_galley.size().x + 12.0).max(20.0);
                let bh = 18.0;
                let b_rect = egui::Rect::from_center_size(
                    egui::pos2(rect.right() - 10.0 - bw * 0.5, rect.center().y),
                    Vec2::new(bw, bh),
                );
                ui.painter()
                    .rect_filled(b_rect, egui::CornerRadius::same(9), p.bg_hover);
                let b_pos = b_rect.center() - b_galley.size() * 0.5;
                ui.painter().galley(b_pos, b_galley, p.text_primary);
            }
        }
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if compact {
        resp.on_hover_text(label)
    } else {
        resp
    }
}

fn sidebar_status_row(
    ui: &mut egui::Ui,
    dot_color: Color32,
    text: &str,
    p: &ThemePalette,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 18.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), p.bg_hover);
        }
        let dot_pos = egui::pos2(rect.left() + 6.0, rect.center().y);
        ui.painter().circle_filled(dot_pos, 3.0, dot_color);
        let fg = if resp.hovered() {
            p.text_primary
        } else {
            p.text_muted
        };
        let galley = ui.painter().layout(
            text.to_string(),
            egui::FontId::proportional(11.0),
            fg,
            (w - 18.0).max(40.0),
        );
        let pos = egui::pos2(rect.left() + 14.0, rect.center().y - galley.size().y * 0.5);
        ui.painter().with_clip_rect(rect).galley(pos, galley, fg);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn render_bottom_status_bar(
    ctx: &egui::Context,
    status_text: &str,
    progress: f32,
    p: &ThemePalette,
) -> egui::Rect {
    let mut bar_rect = egui::Rect::NOTHING;
    egui::TopBottomPanel::bottom("bottom_status_panel")
        .frame(
            egui::Frame::new()
                .fill(p.bg_header)
                .stroke(egui::Stroke::new(1.0_f32, p.border))
                .inner_margin(egui::Margin::symmetric(14, 6)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let left_max_w = (ui.available_width() - 270.0).max(120.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(left_max_w, 0.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let (dot_resp, dot_painter) =
                            ui.allocate_painter(Vec2::splat(8.0), egui::Sense::hover());
                        let dot_col = if progress >= 1.0 {
                            p.success
                        } else if progress > 0.0 {
                            p.accent
                        } else {
                            p.text_dim
                        };
                        dot_painter.circle_filled(dot_resp.rect.center(), 3.0, dot_col);
                        ui.add(
                            egui::Label::new(
                                RichText::new(status_text).size(11.5).color(p.text_muted),
                            )
                            .truncate(),
                        );
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.1}%", progress * 100.0))
                            .size(11.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    bar_rect = themed_progress_bar(ui, progress, 136.0, 8.0, None, p).rect;
                    ui.label(
                        RichText::new("Total Progress")
                            .size(11.5)
                            .color(p.text_muted),
                    );
                });
            });
        });
    bar_rect
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ThemeAccent;

    #[test]
    fn bottom_status_bar_truncates_long_text_and_keeps_progress_bar_visible() {
        let ctx = egui::Context::default();
        let palette = apply_theme(&ctx, ThemeAccent::DarkPurple);
        let long_status = format!("Downloading: {}", "LongTitleSegment_".repeat(16));
        let mut bar_rect = egui::Rect::NOTHING;

        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(920.0, 640.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            bar_rect = render_bottom_status_bar(ctx, &long_status, 0.35, &palette);
        });

        assert!((bar_rect.width() - 136.0).abs() < 0.5);
        assert!((bar_rect.height() - 8.0).abs() < 0.5);
        assert!(
            bar_rect.right() < 920.0,
            "progress bar pushed off-screen: {:?}",
            bar_rect
        );
    }

    #[test]
    fn left_sidebar_has_no_overlapping_nav_items_across_heights() {
        for &(w, h) in &[(1220.0, 800.0), (1366.0, 700.0), (920.0, 640.0)] {
            let ctx = egui::Context::default();
            let palette = apply_theme(&ctx, ThemeAccent::DarkPurple);
            let compact = w < 960.0;
            let sidebar_w = if compact { 62.0 } else { 200.0 };
            let mut active = ActiveTab::Downloader;
            let mut open_dl = false;
            let mut metrics = SidebarLayoutMetrics::default();

            for _ in 0..3 {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(w, h),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    metrics = render_left_sidebar(
                        ctx,
                        sidebar_w,
                        compact,
                        None,
                        3,
                        "yt-dlp v2026.12.12",
                        palette.success,
                        "FFmpeg: Ready",
                        palette.success,
                        "App Up to Date",
                        palette.accent,
                        &mut active,
                        &mut open_dl,
                        &palette,
                    );
                    render_bottom_status_bar(ctx, "Ready.", 0.0, &palette);
                    egui::CentralPanel::default().show(ctx, |_| {});
                });
            }

            for pair in metrics.nav_rects.windows(2) {
                assert!(
                    pair[0].bottom() <= pair[1].top(),
                    "sidebar nav items overlapped at {w}x{h}: {:?} vs {:?}",
                    pair[0],
                    pair[1]
                );
            }
            assert!(
                metrics.nav_rects[5].bottom() <= metrics.status_card_rect.top(),
                "Updates nav overlapped status card at {w}x{h}: {:?} vs {:?}",
                metrics.nav_rects[5],
                metrics.status_card_rect
            );
            assert!(
                metrics.status_card_rect.bottom() <= metrics.panel_rect.bottom() + 1.0,
                "status card overflowed sidebar bottom at {w}x{h}: {:?} vs {:?}",
                metrics.status_card_rect,
                metrics.panel_rect
            );
        }
    }
}
