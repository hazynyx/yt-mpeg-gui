use crate::config::{now_unix_secs, AppConfig, HistoryEntry};
use crate::paths::{find_ffmpeg_binary, find_js_runtimes, find_ytdlp_binary};
use crate::process_ctrl::{
    configure_child_process, resume_process_tree, suspend_process_tree, terminate_pid_tree,
    terminate_process_tree,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

static NEXT_TASK_ID: AtomicU64 = AtomicU64::new(1);

pub fn allocate_task_id() -> u64 {
    NEXT_TASK_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FormatOption {
    pub format_id: String,
    pub resolution: String,
    pub height: u32,
    pub fps: u32,
    pub ext: String,
    pub filesize: u64,
    pub vcodec: String,
    pub acodec: String,
}

#[derive(Debug, Clone, Default)]
pub struct MediaInfo {
    pub url: String,
    #[allow(dead_code)]
    pub id: String,
    pub title: String,
    pub uploader: String,
    pub duration: u64,
    pub duration_string: String,
    pub thumbnail: String,
    pub view_count: u64,
    pub is_playlist: bool,
    pub entry_count: usize,
    pub formats: Vec<FormatOption>,
    #[allow(dead_code)]
    pub webpage_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadMode {
    Video,
    Audio,
}

impl DownloadMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            DownloadMode::Video => "video",
            DownloadMode::Audio => "audio",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub task_id: u64,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub thumbnail_url: String,
    pub mode: DownloadMode,
    pub video_quality: String,
    pub video_format: String,
    pub audio_format: String,
    pub audio_bitrate: String,
    pub embed_thumbnail: bool,
    pub embed_metadata: bool,
    pub embed_chapters: bool,
    pub embed_subtitles: bool,
    pub download_playlist: bool,
    pub download_dir: String,
    pub filename_template: String,
}

impl DownloadTask {
    pub fn format_summary(&self) -> String {
        match self.mode {
            DownloadMode::Video => format!(
                "{} ({} / {})",
                self.mode.as_str().to_ascii_uppercase(),
                self.video_quality,
                self.video_format.to_uppercase()
            ),
            DownloadMode::Audio => format!(
                "{} ({} / {})",
                self.mode.as_str().to_ascii_uppercase(),
                self.audio_format.to_uppercase(),
                self.audio_bitrate
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgressUpdate {
    pub task_id: u64,
    pub status: String,
    pub filename: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f32,
    pub speed_bytes_per_sec: f64,
    pub eta_secs: u64,
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    Log {
        level: String,
        message: String,
    },
    AnalyzeSucceeded(MediaInfo),
    AnalyzeFailed(String),
    TaskStarted {
        task_id: u64,
        title: String,
    },
    Progress(ProgressUpdate),
    TaskFinished {
        task_id: u64,
        entry: HistoryEntry,
    },
    TaskFailed {
        task_id: u64,
        url: String,
        error: String,
    },
    BatchFinished {
        cancelled: bool,
    },
}

#[derive(Clone)]
pub struct WorkerControl {
    cancelled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    active_pid: Arc<Mutex<Option<u32>>>,
}

impl Default for WorkerControl {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkerControl {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            active_pid: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn toggle_pause(&self) -> Result<bool, String> {
        let currently_paused = self.paused.load(Ordering::SeqCst);
        let pid_opt = *self.active_pid.lock().unwrap();
        if currently_paused {
            if let Some(pid) = pid_opt {
                resume_process_tree(pid)?;
            }
            self.paused.store(false, Ordering::SeqCst);
            Ok(false)
        } else {
            if let Some(pid) = pid_opt {
                suspend_process_tree(pid)?;
            }
            self.paused.store(true, Ordering::SeqCst);
            Ok(true)
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
        if let Ok(guard) = self.active_pid.lock() {
            if let Some(pid) = *guard {
                terminate_pid_tree(pid);
            }
        }
    }

    fn set_active_pid(&self, pid: Option<u32>) {
        *self.active_pid.lock().unwrap() = pid;
    }
}

pub fn build_analyze_args(
    url: &str,
    cfg: &AppConfig,
    ffmpeg_path: Option<&PathBuf>,
) -> Vec<String> {
    let mut args = vec![
        "--dump-single-json".to_string(),
        "--flat-playlist".to_string(),
        "--skip-download".to_string(),
        "--no-warnings".to_string(),
    ];

    if let Some(ff) = ffmpeg_path {
        args.push("--ffmpeg-location".to_string());
        args.push(ff.to_string_lossy().into_owned());
    }

    let proxy = cfg.proxy.trim();
    if !proxy.is_empty() {
        args.push("--proxy".to_string());
        args.push(proxy.to_string());
    }

    append_js_runtime_args(&mut args, &cfg.custom_args);
    append_cookie_args(&mut args, cfg);

    args.push("--".to_string());
    args.push(url.trim().to_string());
    args
}

pub fn supports_thumbnail_embedding(task: &DownloadTask) -> bool {
    let target = match task.mode {
        DownloadMode::Video => task.video_format.trim().to_ascii_lowercase(),
        DownloadMode::Audio => task.audio_format.trim().to_ascii_lowercase(),
    };
    matches!(
        target.as_str(),
        "" | "auto"
            | "mp4"
            | "mkv"
            | "mka"
            | "mov"
            | "m4v"
            | "m4a"
            | "mp3"
            | "flac"
            | "opus"
            | "ogg"
    )
}

pub fn build_download_args(
    task: &DownloadTask,
    cfg: &AppConfig,
    ffmpeg_path: Option<&PathBuf>,
) -> Vec<String> {
    let mut args = vec![
        "--newline".to_string(),
        "--progress".to_string(),
        "--no-quiet".to_string(),
        "--no-simulate".to_string(),
        "--continue".to_string(),
        "--no-color".to_string(),
    ];

    if task.download_playlist {
        args.push("--yes-playlist".to_string());
        args.push("--ignore-errors".to_string());
    } else {
        args.push("--no-playlist".to_string());
    }

    if let Some(ff) = ffmpeg_path {
        args.push("--ffmpeg-location".to_string());
        args.push(ff.to_string_lossy().into_owned());
    }

    let out_dir_buf = if !task.download_dir.trim().is_empty() {
        PathBuf::from(task.download_dir.trim())
    } else if !cfg.download_dir.trim().is_empty() {
        PathBuf::from(cfg.download_dir.trim())
    } else {
        crate::paths::default_downloads_dir()
    };
    let template = if task.filename_template.trim().is_empty() {
        if cfg.filename_template.trim().is_empty() {
            "%(title)s.%(ext)s"
        } else {
            cfg.filename_template.trim()
        }
    } else {
        task.filename_template.trim()
    };
    let outtmpl = out_dir_buf.join(template);
    args.push("-o".to_string());
    args.push(outtmpl.to_string_lossy().into_owned());

    match task.mode {
        DownloadMode::Audio => {
            let codec = if task.audio_format.trim().is_empty() {
                "mp3"
            } else {
                task.audio_format.trim()
            };
            let bitrate_num = task
                .audio_bitrate
                .trim()
                .trim_end_matches(|c: char| !c.is_ascii_digit());
            args.push("-f".to_string());
            args.push("bestaudio/best".to_string());
            args.push("-x".to_string());
            args.push("--audio-format".to_string());
            args.push(codec.to_string());
            if !bitrate_num.is_empty() {
                args.push("--audio-quality".to_string());
                args.push(format!("{bitrate_num}K"));
            }
        }
        DownloadMode::Video => {
            let q = task.video_quality.trim().to_ascii_lowercase();
            let format_expr = if q.is_empty() || q == "best" {
                "bestvideo+bestaudio/best".to_string()
            } else {
                let digits: String = q.chars().filter(|c| c.is_ascii_digit()).collect();
                if digits.is_empty() {
                    "bestvideo+bestaudio/best".to_string()
                } else {
                    format!("bestvideo[height<={digits}]+bestaudio/best[height<={digits}]/best")
                }
            };
            args.push("-f".to_string());
            args.push(format_expr);

            let vfmt = task.video_format.trim().to_ascii_lowercase();
            if !vfmt.is_empty() && vfmt != "auto" {
                args.push("--merge-output-format".to_string());
                args.push(vfmt);
            }
        }
    }

    if task.embed_thumbnail && supports_thumbnail_embedding(task) {
        args.push("--embed-thumbnail".to_string());
        args.push("--convert-thumbnails".to_string());
        args.push("jpg".to_string());
    }

    if task.embed_metadata {
        args.push("--embed-metadata".to_string());
    }

    if task.embed_chapters {
        args.push("--embed-chapters".to_string());
    }

    let wants_subs = task.embed_subtitles || cfg.write_subtitles;
    if wants_subs {
        args.push("--write-subs".to_string());
        if cfg.auto_subtitles {
            args.push("--write-auto-subs".to_string());
        }
        let langs = cfg
            .subtitles_languages
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        if !langs.is_empty() {
            args.push("--sub-langs".to_string());
            args.push(langs);
        }
        if task.embed_subtitles {
            args.push("--embed-subs".to_string());
        }
    }

    if cfg.sponsorblock_enabled && !cfg.sponsorblock_categories.is_empty() {
        let cats: Vec<&str> = cfg
            .sponsorblock_categories
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if !cats.is_empty() {
            args.push("--sponsorblock-remove".to_string());
            args.push(cats.join(","));
        }
    }

    let rate = cfg.rate_limit.trim();
    if !rate.is_empty() {
        args.push("--limit-rate".to_string());
        args.push(rate.to_string());
    }

    if cfg.concurrent_fragments > 1 {
        args.push("--concurrent-fragments".to_string());
        args.push(cfg.concurrent_fragments.to_string());
    }

    let proxy = cfg.proxy.trim();
    if !proxy.is_empty() {
        args.push("--proxy".to_string());
        args.push(proxy.to_string());
    }

    append_js_runtime_args(&mut args, &cfg.custom_args);
    append_cookie_args(&mut args, cfg);

    // Structured progress & output resolution hooks
    args.push("--progress-template".to_string());
    args.push("download:YTMPEG_PROG|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(progress.filename)s".to_string());
    args.push("--progress-template".to_string());
    args.push("postprocess:YTMPEG_PP|%(progress.status)s|%(progress.postprocessor)s".to_string());
    args.push("--print".to_string());
    args.push(
        r#"before_dl:YTMPEG_META_JSON|{"id":%(id)j,"title":%(title)j,"channel":%(uploader,channel)j,"duration":%(duration)j,"thumbnail":%(thumbnail)j}"#
            .to_string(),
    );
    args.push("--print".to_string());
    args.push("after_move:YTMPEG_FILE|%(filepath)s".to_string());

    // Custom yt-dlp arguments (properly tokenized with shlex)
    let custom = cfg.custom_args.trim();
    if !custom.is_empty() {
        if let Some(tokens) = shlex::split(custom) {
            args.extend(tokens);
        } else {
            args.extend(custom.split_whitespace().map(str::to_string));
        }
    }

    args.push("--".to_string());
    args.push(task.url.trim().to_string());
    args
}

fn append_js_runtime_args_from(
    args: &mut Vec<String>,
    custom_args: &str,
    runtimes: &[(String, PathBuf)],
) {
    let custom = custom_args.trim();
    if !custom.is_empty() {
        let tokens = shlex::split(custom)
            .unwrap_or_else(|| custom.split_whitespace().map(str::to_string).collect());
        if tokens.iter().any(|t| {
            t == "--js-runtimes" || t.starts_with("--js-runtimes=") || t == "--no-js-runtimes"
        }) {
            return;
        }
    }
    for (runtime, path) in runtimes {
        args.push("--js-runtimes".to_string());
        args.push(format!("{runtime}:{}", path.display()));
    }
}

fn append_js_runtime_args(args: &mut Vec<String>, custom_args: &str) {
    let runtimes = find_js_runtimes();
    append_js_runtime_args_from(args, custom_args, &runtimes);
}

pub fn extract_ytdlp_error_summary(lines: &[String]) -> Option<String> {
    lines
        .iter()
        .rev()
        .find(|line| {
            let trimmed = line.trim_start();
            trimmed.starts_with("ERROR:") || trimmed.contains(" ERROR:")
        })
        .cloned()
        .or_else(|| lines.last().cloned())
}

pub fn classify_ytdlp_failure_hint(err_text: &str) -> Option<&'static str> {
    let lower = err_text.to_ascii_lowercase();
    if lower.contains("could not copy chrome cookie database")
        || lower.contains("failed to decrypt with dpapi")
    {
        return Some(
            "Browser cookie extraction failed because Windows locks/encrypts open Chromium cookies. Export a Netscape cookies.txt file and select 'custom_file' in Settings -> Network, Authentication & Performance.",
        );
    }
    if lower.contains("sign in to confirm")
        || lower.contains("not a bot")
        || lower.contains("login_required")
    {
        return Some(
            "YouTube requested authentication (bot check) for this network/IP. Export cookies.txt from a logged-in browser session and configure 'custom_file' in Settings -> Network, Authentication & Performance.",
        );
    }
    if lower.contains("no supported javascript runtime") {
        return Some(
            "No supported JavaScript runtime (Deno or Node.js) was found by yt-dlp. Install Node.js or Deno, or place deno.exe/node.exe on PATH.",
        );
    }
    None
}

fn decode_process_bytes(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::{
            MultiByteToWideChar, CP_ACP, MB_ERR_INVALID_CHARS,
        };
        if !bytes.is_empty() && bytes.len() <= i32::MAX as usize {
            let len = bytes.len() as i32;
            let mut flags = MB_ERR_INVALID_CHARS;
            let mut wide_len = unsafe {
                MultiByteToWideChar(CP_ACP, flags, bytes.as_ptr(), len, std::ptr::null_mut(), 0)
            };
            if wide_len <= 0 {
                flags = 0;
                wide_len = unsafe {
                    MultiByteToWideChar(CP_ACP, flags, bytes.as_ptr(), len, std::ptr::null_mut(), 0)
                };
            }
            if wide_len > 0 {
                let mut wide = vec![0u16; wide_len as usize];
                let written = unsafe {
                    MultiByteToWideChar(
                        CP_ACP,
                        flags,
                        bytes.as_ptr(),
                        len,
                        wide.as_mut_ptr(),
                        wide_len,
                    )
                };
                if written > 0 {
                    return String::from_utf16_lossy(&wide[..written as usize]);
                }
            }
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn read_byte_lines<R: Read>(reader: R, mut on_line: impl FnMut(String) -> bool) {
    let mut buf_reader = BufReader::new(reader);
    let mut buf = Vec::with_capacity(512);
    loop {
        buf.clear();
        match buf_reader.read_until(b'\n', &mut buf) {
            Ok(0) => break,
            Ok(_) => {
                while matches!(buf.last(), Some(b'\n' | b'\r')) {
                    buf.pop();
                }
                if !on_line(decode_process_bytes(&buf)) {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

fn check_cookie_config_warning(cfg: &AppConfig) -> Option<String> {
    if cfg.browser_cookies.trim() == "custom_file" {
        let file = cfg.custom_cookies_file.trim();
        if file.is_empty() {
            return Some(
                "Cookie mode is set to 'custom_file', but no cookies.txt path is configured."
                    .to_string(),
            );
        }
        if !PathBuf::from(file).is_file() {
            return Some(format!(
                "Cookie mode is set to 'custom_file', but file was not found: {file}"
            ));
        }
    }
    None
}

fn append_cookie_args(args: &mut Vec<String>, cfg: &AppConfig) {
    let browser = cfg.browser_cookies.trim();
    if browser.is_empty() || browser == "none" {
        return;
    }
    if browser == "custom_file" {
        let file = cfg.custom_cookies_file.trim();
        if !file.is_empty() && PathBuf::from(file).is_file() {
            args.push("--cookies".to_string());
            args.push(file.to_string());
        }
    } else {
        args.push("--cookies-from-browser".to_string());
        args.push(browser.to_string());
    }
}

pub fn parse_media_info_json(url: &str, json_str: &str) -> Result<MediaInfo, String> {
    let v: Value =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid yt-dlp JSON output: {e}"))?;

    let is_playlist = v.get("_type").and_then(|x| x.as_str()) == Some("playlist")
        || v.get("entries").and_then(|x| x.as_array()).is_some();

    let entry_count = if is_playlist {
        v.get("entries")
            .and_then(|x| x.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    } else {
        1
    };

    let mut formats = Vec::new();
    let mut seen_res = HashSet::new();
    if let Some(arr) = v.get("formats").and_then(|x| x.as_array()) {
        for f in arr {
            let height = f.get("height").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
            let vcodec = f
                .get("vcodec")
                .and_then(|x| x.as_str())
                .unwrap_or("none")
                .to_string();
            if height == 0 || vcodec == "none" {
                continue;
            }
            let fps = f
                .get("fps")
                .and_then(|x| x.as_f64())
                .map(|x| x.round() as u32)
                .unwrap_or(0);
            let res_str = if fps > 30 {
                format!("{height}p{fps}")
            } else {
                format!("{height}p")
            };
            if seen_res.insert(res_str.clone()) {
                let filesize = f
                    .get("filesize")
                    .and_then(|x| x.as_u64())
                    .or_else(|| f.get("filesize_approx").and_then(|x| x.as_u64()))
                    .unwrap_or(0);
                formats.push(FormatOption {
                    format_id: f
                        .get("format_id")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    resolution: res_str,
                    height,
                    fps,
                    ext: f
                        .get("ext")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    filesize,
                    vcodec,
                    acodec: f
                        .get("acodec")
                        .and_then(|x| x.as_str())
                        .unwrap_or("none")
                        .to_string(),
                });
            }
        }
    }
    formats.sort_by(|a, b| b.height.cmp(&a.height).then(b.fps.cmp(&a.fps)));

    let title = v
        .get("title")
        .and_then(|x| x.as_str())
        .unwrap_or("Unknown Title")
        .to_string();
    let uploader = v
        .get("uploader")
        .and_then(|x| x.as_str())
        .or_else(|| v.get("channel").and_then(|x| x.as_str()))
        .or_else(|| v.get("uploader_id").and_then(|x| x.as_str()))
        .unwrap_or("Unknown Channel")
        .to_string();
    let duration = v
        .get("duration")
        .and_then(|x| x.as_f64())
        .map(|x| x.max(0.0).round() as u64)
        .unwrap_or(0);
    let duration_string = v
        .get("duration_string")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let thumbnail = v
        .get("thumbnail")
        .and_then(|x| x.as_str())
        .map(str::to_string)
        .or_else(|| {
            v.get("thumbnails")
                .and_then(|x| x.as_array())
                .and_then(|a| a.last())
                .and_then(|t| t.get("url"))
                .and_then(|u| u.as_str())
                .map(str::to_string)
        })
        .or_else(|| {
            v.get("entries")
                .and_then(|x| x.as_array())
                .and_then(|a| a.first())
                .and_then(|e| {
                    e.get("thumbnail")
                        .and_then(|u| u.as_str())
                        .map(str::to_string)
                        .or_else(|| {
                            e.get("thumbnails")
                                .and_then(|t| t.as_array())
                                .and_then(|arr| arr.last())
                                .and_then(|t| t.get("url"))
                                .and_then(|u| u.as_str())
                                .map(str::to_string)
                        })
                })
        })
        .unwrap_or_default();
    let view_count = v.get("view_count").and_then(|x| x.as_u64()).unwrap_or(0);
    let id = v
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let webpage_url = v
        .get("webpage_url")
        .and_then(|x| x.as_str())
        .unwrap_or(url)
        .to_string();

    Ok(MediaInfo {
        url: url.trim().to_string(),
        id,
        title,
        uploader,
        duration,
        duration_string,
        thumbnail,
        view_count,
        is_playlist,
        entry_count,
        formats,
        webpage_url,
    })
}

fn parse_na_u64(s: &str) -> u64 {
    let t = s.trim();
    if t.is_empty() || t == "NA" || t == "None" {
        return 0;
    }
    t.parse::<f64>().map(|v| v.max(0.0) as u64).unwrap_or(0)
}

fn parse_na_f64(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() || t == "NA" || t == "None" {
        return 0.0;
    }
    t.parse::<f64>().unwrap_or(0.0)
}

pub enum ParsedOutputLine {
    Progress(ProgressUpdate),
    PostProcess {
        status: String,
        processor: String,
    },
    Meta {
        id: String,
        title: String,
        channel: String,
        duration: u64,
        thumbnail: String,
    },
    FinalFile(String),
    PlainLog(String),
}

pub fn parse_ytdlp_output_line(task_id: u64, line: &str) -> ParsedOutputLine {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    if let Some(rest) = trimmed.strip_prefix("YTMPEG_PROG|") {
        let parts: Vec<&str> = rest.splitn(7, '|').collect();
        if parts.len() == 7 {
            let status = parts[0].trim().to_string();
            let downloaded = parse_na_u64(parts[1]);
            let total_exact = parse_na_u64(parts[2]);
            let total_est = parse_na_u64(parts[3]);
            let total = if total_exact > 0 {
                total_exact
            } else {
                total_est
            };
            let speed = parse_na_f64(parts[4]);
            let eta = parse_na_u64(parts[5]);
            let filename_raw = parts[6].trim();
            let filename = PathBuf::from(filename_raw)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| filename_raw.to_string());
            let percent = if total > 0 {
                ((downloaded as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
            } else if status == "finished" {
                100.0
            } else {
                0.0
            };
            return ParsedOutputLine::Progress(ProgressUpdate {
                task_id,
                status,
                filename,
                downloaded_bytes: downloaded,
                total_bytes: total,
                percent,
                speed_bytes_per_sec: speed,
                eta_secs: eta,
            });
        }
    }

    if let Some(rest) = trimmed.strip_prefix("YTMPEG_PP|") {
        let parts: Vec<&str> = rest.splitn(2, '|').collect();
        if parts.len() == 2 {
            return ParsedOutputLine::PostProcess {
                status: parts[0].trim().to_string(),
                processor: parts[1].trim().to_string(),
            };
        }
    }

    if let Some(rest) = trimmed.strip_prefix("YTMPEG_META_JSON|") {
        if let Ok(v) = serde_json::from_str::<Value>(rest) {
            let get_str = |key: &str| -> String {
                v.get(key)
                    .and_then(|x| x.as_str())
                    .map(clean_na)
                    .unwrap_or_default()
            };
            let duration = v
                .get("duration")
                .and_then(|x| x.as_f64())
                .map(|x| x.max(0.0).round() as u64)
                .unwrap_or(0);
            return ParsedOutputLine::Meta {
                id: get_str("id"),
                title: get_str("title"),
                channel: get_str("channel"),
                duration,
                thumbnail: get_str("thumbnail"),
            };
        }
    }

    if let Some(rest) = trimmed.strip_prefix("YTMPEG_META|") {
        let parts: Vec<&str> = rest.splitn(5, '|').collect();
        if parts.len() == 5 {
            return ParsedOutputLine::Meta {
                id: clean_na(parts[0]),
                title: clean_na(parts[1]),
                channel: clean_na(parts[2]),
                duration: parse_na_u64(parts[3]),
                thumbnail: clean_na(parts[4]),
            };
        }
    }

    if let Some(rest) = trimmed.strip_prefix("YTMPEG_FILE|") {
        let p = rest.trim();
        if !p.is_empty() && p != "NA" {
            return ParsedOutputLine::FinalFile(p.to_string());
        }
    }

    ParsedOutputLine::PlainLog(trimmed.to_string())
}

fn clean_na(s: &str) -> String {
    let t = s.trim();
    if t == "NA" || t == "None" {
        String::new()
    } else {
        t.to_string()
    }
}

pub fn spawn_analyze_worker(url: String, cfg: AppConfig, tx: Sender<EngineEvent>) {
    std::thread::spawn(move || {
        let Some(ytdlp_bin) = find_ytdlp_binary() else {
            let _ = tx.send(EngineEvent::AnalyzeFailed(
                "yt-dlp binary not found. Open Updates / About to install yt-dlp.".to_string(),
            ));
            return;
        };

        let ffmpeg_path = find_ffmpeg_binary(Some(&cfg.custom_ffmpeg_path));
        if let Some(warn) = check_cookie_config_warning(&cfg) {
            let _ = tx.send(EngineEvent::Log {
                level: "WARNING".to_string(),
                message: warn,
            });
        }
        let args = build_analyze_args(&url, &cfg, ffmpeg_path.as_ref());
        let _ = tx.send(EngineEvent::Log {
            level: "INFO".to_string(),
            message: format!("Analyzing URL with {}: {}", ytdlp_bin.display(), url),
        });

        let mut cmd = Command::new(&ytdlp_bin);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        configure_child_process(&mut cmd);

        match cmd.output() {
            Ok(out) => {
                let stderr = decode_process_bytes(&out.stderr).trim().to_string();
                let stderr_vec: Vec<String> = stderr
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
                if !stderr.is_empty() {
                    for line in &stderr_vec {
                        let _ = tx.send(EngineEvent::Log {
                            level: if out.status.success() {
                                "WARNING"
                            } else {
                                "ERROR"
                            }
                            .to_string(),
                            message: line.clone(),
                        });
                    }
                }
                if !out.status.success() {
                    let msg = extract_ytdlp_error_summary(&stderr_vec).unwrap_or_else(|| {
                        if stderr.is_empty() {
                            format!("yt-dlp exited with status {}", out.status)
                        } else {
                            stderr.clone()
                        }
                    });
                    if let Some(hint) = classify_ytdlp_failure_hint(&stderr) {
                        let _ = tx.send(EngineEvent::Log {
                            level: "WARNING".to_string(),
                            message: hint.to_string(),
                        });
                    }
                    let _ = tx.send(EngineEvent::AnalyzeFailed(msg));
                    return;
                }
                let stdout = decode_process_bytes(&out.stdout);
                match parse_media_info_json(&url, &stdout) {
                    Ok(info) => {
                        let _ = tx.send(EngineEvent::Log {
                            level: "SUCCESS".to_string(),
                            message: format!(
                                "Analysis ready: {} (playlist: {})",
                                info.title, info.is_playlist
                            ),
                        });
                        let _ = tx.send(EngineEvent::AnalyzeSucceeded(info));
                    }
                    Err(e) => {
                        let _ = tx.send(EngineEvent::AnalyzeFailed(e));
                    }
                }
            }
            Err(e) => {
                let _ = tx.send(EngineEvent::AnalyzeFailed(format!(
                    "Failed to launch yt-dlp: {e}"
                )));
            }
        }
    });
}

pub fn spawn_download_worker(
    tasks: Vec<DownloadTask>,
    cfg: AppConfig,
    continue_on_error: bool,
    control: WorkerControl,
    tx: Sender<EngineEvent>,
) {
    std::thread::spawn(move || {
        let Some(ytdlp_bin) = find_ytdlp_binary() else {
            for t in &tasks {
                let _ = tx.send(EngineEvent::TaskFailed {
                    task_id: t.task_id,
                    url: t.url.clone(),
                    error: "yt-dlp binary not found. Please download yt-dlp in the Updates tab."
                        .to_string(),
                });
            }
            let _ = tx.send(EngineEvent::BatchFinished { cancelled: false });
            return;
        };

        let ffmpeg_path = find_ffmpeg_binary(Some(&cfg.custom_ffmpeg_path));
        if let Some(ref ff) = ffmpeg_path {
            let _ = tx.send(EngineEvent::Log {
                level: "INFO".to_string(),
                message: format!("Using FFmpeg at: {}", ff.display()),
            });
        } else {
            let _ = tx.send(EngineEvent::Log {
                level: "WARNING".to_string(),
                message: "FFmpeg binary not detected. Stream merging and conversion may fail."
                    .to_string(),
            });
        }

        let js_runtimes = find_js_runtimes();
        if js_runtimes.is_empty() {
            let _ = tx.send(EngineEvent::Log {
                level: "WARNING".to_string(),
                message: "No JavaScript runtime (Deno/Node.js/Bun/QuickJS) detected; YouTube extraction may fail."
                    .to_string(),
            });
        } else {
            let summary = js_runtimes
                .iter()
                .map(|(rt, p)| format!("{rt} ({})", p.display()))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = tx.send(EngineEvent::Log {
                level: "INFO".to_string(),
                message: format!("Using JS runtime(s): {summary}"),
            });
        }

        if let Some(warn) = check_cookie_config_warning(&cfg) {
            let _ = tx.send(EngineEvent::Log {
                level: "WARNING".to_string(),
                message: warn,
            });
        }

        for task in tasks {
            while control.is_paused() && !control.is_cancelled() {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            if control.is_cancelled() {
                break;
            }

            if task.embed_thumbnail && !supports_thumbnail_embedding(&task) {
                let _ = tx.send(EngineEvent::Log {
                    level: "WARNING".to_string(),
                    message: format!(
                        "Skipping thumbnail embedding for {} (unsupported by yt-dlp for this format).",
                        task.format_summary()
                    ),
                });
            }

            let out_dir = if task.download_dir.trim().is_empty() {
                cfg.download_dir.clone()
            } else {
                task.download_dir.clone()
            };
            if let Err(e) = std::fs::create_dir_all(&out_dir) {
                let msg = format!("Could not create output directory {out_dir}: {e}");
                let _ = tx.send(EngineEvent::Log {
                    level: "ERROR".to_string(),
                    message: msg.clone(),
                });
                let _ = tx.send(EngineEvent::TaskFailed {
                    task_id: task.task_id,
                    url: task.url.clone(),
                    error: msg,
                });
                if !continue_on_error {
                    break;
                }
                continue;
            }

            let _ = tx.send(EngineEvent::TaskStarted {
                task_id: task.task_id,
                title: task.title.clone(),
            });
            let _ = tx.send(EngineEvent::Log {
                level: "INFO".to_string(),
                message: format!("Starting download: {}", task.url),
            });

            let args = build_download_args(&task, &cfg, ffmpeg_path.as_ref());
            let mut cmd = Command::new(&ytdlp_bin);
            cmd.args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            configure_child_process(&mut cmd);

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let msg = format!("Failed to launch yt-dlp: {e}");
                    let _ = tx.send(EngineEvent::TaskFailed {
                        task_id: task.task_id,
                        url: task.url.clone(),
                        error: msg,
                    });
                    if !continue_on_error {
                        break;
                    }
                    continue;
                }
            };

            let pid = child.id();
            control.set_active_pid(Some(pid));
            if control.is_paused() && !control.is_cancelled() {
                let _ = suspend_process_tree(pid);
            }
            if control.is_cancelled() {
                terminate_pid_tree(pid);
            }

            let stderr_lines = Arc::new(Mutex::new(Vec::<String>::new()));
            let stderr_handle = child.stderr.take().map(|err_pipe| {
                let tx_err = tx.clone();
                let buf_clone = stderr_lines.clone();
                std::thread::spawn(move || {
                    read_byte_lines(err_pipe, |line| {
                        let trimmed = line.trim().to_string();
                        if trimmed.is_empty() {
                            return true;
                        }
                        let level = if trimmed.contains("ERROR:") {
                            "ERROR"
                        } else if trimmed.contains("WARNING:") {
                            "WARNING"
                        } else {
                            "INFO"
                        };
                        let _ = tx_err.send(EngineEvent::Log {
                            level: level.to_string(),
                            message: trimmed.clone(),
                        });
                        if let Ok(mut guard) = buf_clone.lock() {
                            guard.push(trimmed);
                            if guard.len() > 200 {
                                guard.remove(0);
                            }
                        }
                        true
                    });
                })
            });

            let mut meta_id = String::new();
            let mut meta_title = task.title.clone();
            let mut meta_channel = task.channel.clone();
            let mut meta_duration = 0u64;
            let mut meta_thumb = task.thumbnail_url.clone();
            let mut final_file = String::new();
            let mut last_download_filename = String::new();

            if let Some(stdout_pipe) = child.stdout.take() {
                read_byte_lines(stdout_pipe, |line| {
                    if control.is_cancelled() {
                        return false;
                    }
                    match parse_ytdlp_output_line(task.task_id, &line) {
                        ParsedOutputLine::Progress(mut p) => {
                            if !p.filename.is_empty() {
                                last_download_filename = p.filename.clone();
                            }
                            if control.is_paused() {
                                p.status = "paused".to_string();
                            }
                            let _ = tx.send(EngineEvent::Progress(p));
                        }
                        ParsedOutputLine::PostProcess { status, processor } => {
                            if status == "started" {
                                let _ = tx.send(EngineEvent::Log {
                                    level: "INFO".to_string(),
                                    message: format!("Post-processing with {processor}..."),
                                });
                                let _ = tx.send(EngineEvent::Progress(ProgressUpdate {
                                    task_id: task.task_id,
                                    status: "processing".to_string(),
                                    filename: format!("Processing: {processor}"),
                                    downloaded_bytes: 0,
                                    total_bytes: 0,
                                    percent: 99.0,
                                    speed_bytes_per_sec: 0.0,
                                    eta_secs: 0,
                                }));
                            }
                        }
                        ParsedOutputLine::Meta {
                            id,
                            title,
                            channel,
                            duration,
                            thumbnail,
                        } => {
                            if !id.is_empty() {
                                meta_id = id;
                            }
                            if !title.is_empty() {
                                meta_title = title;
                            }
                            if !channel.is_empty() {
                                meta_channel = channel;
                            }
                            if duration > 0 {
                                meta_duration = duration;
                            }
                            if !thumbnail.is_empty() {
                                meta_thumb = thumbnail;
                            }
                        }
                        ParsedOutputLine::FinalFile(path) => {
                            final_file = path;
                        }
                        ParsedOutputLine::PlainLog(msg) => {
                            if !msg.is_empty() {
                                let _ = tx.send(EngineEvent::Log {
                                    level: "INFO".to_string(),
                                    message: msg,
                                });
                            }
                        }
                    }
                    true
                });
                if control.is_cancelled() {
                    terminate_process_tree(&mut child);
                }
            }

            if control.is_cancelled() {
                terminate_process_tree(&mut child);
            }
            let status = child.wait();
            control.set_active_pid(None);

            if let Some(h) = stderr_handle {
                let _ = h.join();
            }

            if control.is_cancelled() {
                let _ = tx.send(EngineEvent::Log {
                    level: "WARNING".to_string(),
                    message: format!("Download cancelled: {}", task.url),
                });
                break;
            }

            let succeeded = status.as_ref().map(|s| s.success()).unwrap_or(false);
            if succeeded {
                let resolved_path = if !final_file.is_empty() {
                    final_file
                } else if !last_download_filename.is_empty() {
                    PathBuf::from(&out_dir)
                        .join(&last_download_filename)
                        .to_string_lossy()
                        .into_owned()
                } else {
                    out_dir.clone()
                };
                let file_size = std::fs::metadata(&resolved_path)
                    .map(|m| m.len())
                    .unwrap_or(0);
                let format_label = match task.mode {
                    DownloadMode::Video => format!("video ({})", task.video_format),
                    DownloadMode::Audio => format!("audio ({})", task.audio_format),
                };
                let entry = HistoryEntry {
                    id: if meta_id.is_empty() {
                        format!("task-{}", task.task_id)
                    } else {
                        meta_id
                    },
                    url: task.url.clone(),
                    title: meta_title.clone(),
                    channel: if meta_channel.is_empty() {
                        "Unknown".to_string()
                    } else {
                        meta_channel
                    },
                    duration: meta_duration,
                    format: format_label,
                    file_path: resolved_path,
                    file_size,
                    thumbnail_url: meta_thumb,
                    timestamp: now_unix_secs(),
                    status: "Completed".to_string(),
                };
                let _ = tx.send(EngineEvent::Log {
                    level: "SUCCESS".to_string(),
                    message: format!("Download completed: {meta_title}"),
                });
                let _ = tx.send(EngineEvent::TaskFinished {
                    task_id: task.task_id,
                    entry,
                });
            } else {
                let err_summary = stderr_lines
                    .lock()
                    .ok()
                    .and_then(|v| extract_ytdlp_error_summary(&v))
                    .unwrap_or_else(|| match status {
                        Ok(s) => format!("yt-dlp exited with code {s}"),
                        Err(e) => format!("Wait error: {e}"),
                    });
                let full_stderr = stderr_lines
                    .lock()
                    .ok()
                    .map(|v| v.join("\n"))
                    .unwrap_or_default();
                if let Some(hint) = classify_ytdlp_failure_hint(&full_stderr) {
                    let _ = tx.send(EngineEvent::Log {
                        level: "WARNING".to_string(),
                        message: hint.to_string(),
                    });
                }
                let _ = tx.send(EngineEvent::Log {
                    level: "ERROR".to_string(),
                    message: format!("Download failed for {}: {}", task.url, err_summary),
                });
                let _ = tx.send(EngineEvent::TaskFailed {
                    task_id: task.task_id,
                    url: task.url.clone(),
                    error: err_summary,
                });
                if !continue_on_error {
                    break;
                }
            }
        }

        let _ = tx.send(EngineEvent::BatchFinished {
            cancelled: control.is_cancelled(),
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_task(mode: DownloadMode) -> DownloadTask {
        DownloadTask {
            task_id: 7,
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            title: "Test Video".to_string(),
            channel: "Test Channel".to_string(),
            thumbnail_url: String::new(),
            mode,
            video_quality: "1080p".to_string(),
            video_format: "mkv".to_string(),
            audio_format: "flac".to_string(),
            audio_bitrate: "320k".to_string(),
            embed_thumbnail: true,
            embed_metadata: true,
            embed_chapters: true,
            embed_subtitles: true,
            download_playlist: false,
            download_dir: "/tmp/dl".to_string(),
            filename_template: "%(title)s.%(ext)s".to_string(),
        }
    }

    #[test]
    fn build_download_args_wires_sponsorblock_subs_custom_args_and_video_mode() {
        let cfg = AppConfig {
            write_subtitles: true,
            auto_subtitles: true,
            subtitles_languages: "en, es".to_string(),
            sponsorblock_enabled: true,
            sponsorblock_categories: vec!["sponsor".to_string(), "intro".to_string()],
            custom_args: "--geo-bypass --extractor-args \"youtube:player_client=web\"".to_string(),
            proxy: "socks5://127.0.0.1:1080".to_string(),
            rate_limit: "5M".to_string(),
            concurrent_fragments: 8,
            ..Default::default()
        };

        let ff = PathBuf::from("/usr/bin/ffmpeg");
        let task = sample_task(DownloadMode::Video);
        let args = build_download_args(&task, &cfg, Some(&ff));

        assert!(args.contains(&"--progress".to_string()));
        assert!(args.contains(&"--no-quiet".to_string()));
        assert!(args.contains(&"--no-simulate".to_string()));
        assert!(args.contains(&"--embed-thumbnail".to_string()));
        assert!(args.contains(&"--no-playlist".to_string()));
        assert!(args.contains(&"--merge-output-format".to_string()));
        assert!(args.contains(&"mkv".to_string()));
        assert!(
            args.contains(&"bestvideo[height<=1080]+bestaudio/best[height<=1080]/best".to_string())
        );
        assert!(args.contains(&"--sponsorblock-remove".to_string()));
        assert!(args.contains(&"sponsor,intro".to_string()));
        assert!(args.contains(&"--sub-langs".to_string()));
        assert!(args.contains(&"en,es".to_string()));
        assert!(args.contains(&"--embed-subs".to_string()));
        assert!(args.contains(&"--geo-bypass".to_string()));
        assert!(args.contains(&"youtube:player_client=web".to_string()));
        assert!(args.contains(&"--limit-rate".to_string()));
        assert!(args.contains(&"5M".to_string()));
        assert!(args.contains(&"--concurrent-fragments".to_string()));
        assert!(args.contains(&"8".to_string()));
        assert_eq!(args.last().unwrap(), &task.url);
    }

    #[test]
    fn build_download_args_skips_embed_thumbnail_on_incompatible_containers() {
        let cfg = AppConfig::default();
        let mut webm_task = sample_task(DownloadMode::Video);
        webm_task.video_format = "webm".to_string();
        let webm_args = build_download_args(&webm_task, &cfg, None);
        assert!(!webm_args.contains(&"--embed-thumbnail".to_string()));

        let mut wav_task = sample_task(DownloadMode::Audio);
        wav_task.audio_format = "wav".to_string();
        let wav_args = build_download_args(&wav_task, &cfg, None);
        assert!(!wav_args.contains(&"--embed-thumbnail".to_string()));

        let mut mp3_task = sample_task(DownloadMode::Audio);
        mp3_task.audio_format = "mp3".to_string();
        let mp3_args = build_download_args(&mp3_task, &cfg, None);
        assert!(mp3_args.contains(&"--embed-thumbnail".to_string()));
    }

    #[test]
    fn parse_ytdlp_meta_json_preserves_pipes_and_quotes() {
        let line = r#"YTMPEG_META_JSON|{"id":"xyz","title":"Artist | Song \"Live\"","channel":"Channel | Official","duration":195.6,"thumbnail":"https://example.com/t.jpg"}"#;
        match parse_ytdlp_output_line(1, line) {
            ParsedOutputLine::Meta {
                id,
                title,
                channel,
                duration,
                thumbnail,
            } => {
                assert_eq!(id, "xyz");
                assert_eq!(title, r#"Artist | Song "Live""#);
                assert_eq!(channel, "Channel | Official");
                assert_eq!(duration, 196);
                assert_eq!(thumbnail, "https://example.com/t.jpg");
            }
            _ => panic!("Expected Meta variant"),
        }
    }

    #[test]
    fn worker_control_can_pause_resume_and_cancel_real_child_immediately() {
        let mut cmd = if cfg!(target_os = "windows") {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-Command", "Start-Sleep -Seconds 30"]);
            c
        } else {
            let mut c = Command::new("sleep");
            c.arg("30");
            c
        };
        configure_child_process(&mut cmd);
        let mut child = cmd.spawn().expect("spawn sleep child");
        let pid = child.id();

        let ctrl = WorkerControl::new();
        ctrl.set_active_pid(Some(pid));

        // Pause
        assert!(ctrl.toggle_pause().unwrap());
        assert!(ctrl.is_paused());
        // Resume
        assert!(!ctrl.toggle_pause().unwrap());
        assert!(!ctrl.is_paused());
        // Cancel kills process immediately instead of waiting 30s
        let started = std::time::Instant::now();
        ctrl.cancel();
        let status = child.wait().expect("wait cancelled child");
        ctrl.set_active_pid(None);
        assert!(!status.success());
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "Child cancellation took too long: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn build_download_args_audio_mode_and_playlist() {
        let cfg = AppConfig::default();
        let mut task = sample_task(DownloadMode::Audio);
        task.download_playlist = true;
        let args = build_download_args(&task, &cfg, None);

        assert!(args.contains(&"--yes-playlist".to_string()));
        assert!(args.contains(&"--ignore-errors".to_string()));
        assert!(args.contains(&"-x".to_string()));
        assert!(args.contains(&"--audio-format".to_string()));
        assert!(args.contains(&"flac".to_string()));
        assert!(args.contains(&"--audio-quality".to_string()));
        assert!(args.contains(&"320K".to_string()));
    }

    #[test]
    fn parse_ytdlp_progress_and_final_file() {
        let line = "YTMPEG_PROG|downloading|5242880|10485760|NA|1048576.0|5|/tmp/video.mp4";
        match parse_ytdlp_output_line(42, line) {
            ParsedOutputLine::Progress(p) => {
                assert_eq!(p.task_id, 42);
                assert_eq!(p.status, "downloading");
                assert_eq!(p.downloaded_bytes, 5242880);
                assert_eq!(p.total_bytes, 10485760);
                assert!((p.percent - 50.0).abs() < 0.01);
                assert_eq!(p.eta_secs, 5);
                assert_eq!(p.filename, "video.mp4");
            }
            _ => panic!("Expected progress update"),
        }

        match parse_ytdlp_output_line(42, "YTMPEG_FILE|/tmp/final_merged.mkv") {
            ParsedOutputLine::FinalFile(f) => assert_eq!(f, "/tmp/final_merged.mkv"),
            _ => panic!("Expected final file path"),
        }
    }

    #[test]
    fn parse_media_info_deduplicates_and_sorts_formats() {
        let json = r#"{
            "id": "abc123",
            "title": "Sample Video",
            "uploader": "Channel X",
            "duration": 125.4,
            "view_count": 9001,
            "thumbnail": "https://example.com/thumb.jpg",
            "formats": [
                {"format_id": "18", "height": 360, "fps": 30, "ext": "mp4", "vcodec": "avc1", "acodec": "mp4a"},
                {"format_id": "137", "height": 1080, "fps": 30, "ext": "mp4", "vcodec": "avc1", "acodec": "none"},
                {"format_id": "248", "height": 1080, "fps": 30, "ext": "webm", "vcodec": "vp9", "acodec": "none"},
                {"format_id": "299", "height": 1080, "fps": 60, "ext": "mp4", "vcodec": "avc1", "acodec": "none"},
                {"format_id": "140", "height": null, "ext": "m4a", "vcodec": "none", "acodec": "mp4a"}
            ]
        }"#;

        let info = parse_media_info_json("https://example.com/v", json).unwrap();
        assert_eq!(info.title, "Sample Video");
        assert_eq!(info.duration, 125);
        assert!(!info.is_playlist);
        assert_eq!(info.formats.len(), 3);
        assert_eq!(info.formats[0].resolution, "1080p60");
        assert_eq!(info.formats[1].resolution, "1080p");
        assert_eq!(info.formats[2].resolution, "360p");
    }

    #[test]
    fn js_runtime_args_emits_detected_runtimes_unless_overridden() {
        let mut args = Vec::new();
        let runtimes = vec![
            (
                "node".to_string(),
                PathBuf::from(r"C:\Program Files\nodejs\node.exe"),
            ),
            ("deno".to_string(), PathBuf::from("/usr/local/bin/deno")),
        ];
        append_js_runtime_args_from(&mut args, "", &runtimes);
        assert_eq!(
            args,
            vec![
                "--js-runtimes",
                r"node:C:\Program Files\nodejs\node.exe",
                "--js-runtimes",
                "deno:/usr/local/bin/deno",
            ]
        );

        let mut skipped_args = Vec::new();
        append_js_runtime_args_from(&mut skipped_args, "--js-runtimes deno", &runtimes);
        assert!(skipped_args.is_empty());

        let mut disabled_args = Vec::new();
        append_js_runtime_args_from(&mut disabled_args, "--no-js-runtimes", &runtimes);
        assert!(disabled_args.is_empty());
    }

    #[test]
    fn extract_ytdlp_error_summary_prefers_error_line_over_traceback() {
        let lines = vec![
            "WARNING: [youtube] No title found".to_string(),
            "ERROR: [youtube] abc: Sign in to confirm you're not a bot.".to_string(),
            r#"  File "yt_dlp\extractor\common.py", line 760, in extract"#.to_string(),
        ];
        assert_eq!(
            extract_ytdlp_error_summary(&lines).as_deref(),
            Some("ERROR: [youtube] abc: Sign in to confirm you're not a bot.")
        );
    }

    #[test]
    fn classify_ytdlp_failure_hint_detects_bot_and_cookie_errors() {
        assert!(classify_ytdlp_failure_hint(
            "ERROR: [youtube] abc: Sign in to confirm you're not a bot."
        )
        .unwrap()
        .contains("cookies.txt"));
        assert!(
            classify_ytdlp_failure_hint("ERROR: Could not copy Chrome cookie database.")
                .unwrap()
                .contains("custom_file")
        );
        assert!(
            classify_ytdlp_failure_hint("ERROR: Failed to decrypt with DPAPI.")
                .unwrap()
                .contains("custom_file")
        );
        assert!(classify_ytdlp_failure_hint("HTTP Error 404: Not Found").is_none());
        assert!(classify_ytdlp_failure_hint(
            "WARNING: [youtube] No supported JavaScript runtime could be found"
        )
        .unwrap()
        .contains("Deno or Node.js"));
        assert_eq!(extract_ytdlp_error_summary(&[]), None);
    }

    #[test]
    fn read_byte_lines_continues_past_non_utf8_bytes_and_preserves_final_file() {
        let mut raw = Vec::new();
        raw.extend_from_slice(
            b"YTMPEG_PROG|downloading|1024|2048|NA|512.0|2|Video \x81\x62 Part.mp4\r\n",
        );
        raw.extend_from_slice(b"YTMPEG_FILE|C:\\Downloads\\Video \x81\x62 Part.mp4\n");

        let mut lines = Vec::new();
        read_byte_lines(std::io::Cursor::new(raw), |line| {
            lines.push(line);
            true
        });

        assert_eq!(lines.len(), 2);
        match parse_ytdlp_output_line(9, &lines[0]) {
            ParsedOutputLine::Progress(p) => {
                assert_eq!(p.downloaded_bytes, 1024);
                assert!(p.filename.starts_with("Video "));
            }
            _ => panic!("Expected Progress line"),
        }
        match parse_ytdlp_output_line(9, &lines[1]) {
            ParsedOutputLine::FinalFile(path) => {
                assert!(path.starts_with(r"C:\Downloads\Video "));
                assert!(path.ends_with(" Part.mp4"));
            }
            _ => panic!("Expected FinalFile line"),
        }
    }

    #[test]
    fn check_cookie_config_warning_reports_missing_custom_file() {
        let mut cfg = AppConfig {
            browser_cookies: "custom_file".to_string(),
            custom_cookies_file: String::new(),
            ..Default::default()
        };
        assert!(check_cookie_config_warning(&cfg)
            .unwrap()
            .contains("no cookies.txt path"));

        cfg.custom_cookies_file = "/nonexistent/path/cookies.txt".to_string();
        assert!(check_cookie_config_warning(&cfg)
            .unwrap()
            .contains("not found"));

        cfg.browser_cookies = "none".to_string();
        assert!(check_cookie_config_warning(&cfg).is_none());
    }

    #[test]
    #[ignore = "requires network access and yt-dlp/ffmpeg binaries"]
    fn live_spawn_download_worker_downloads_video() {
        let tmp = std::env::temp_dir().join(format!("yt_mpeg_live_dl_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut cfg = crate::config::StorageManager::default_location()
            .map(|s| s.load_config())
            .unwrap_or_default();
        cfg.download_dir = tmp.to_string_lossy().into_owned();

        let task = DownloadTask {
            task_id: allocate_task_id(),
            url: "https://www.youtube.com/watch?v=jNQXAC9IVRw".to_string(),
            title: "Me at the zoo".to_string(),
            channel: "jawed".to_string(),
            thumbnail_url: String::new(),
            mode: DownloadMode::Video,
            video_quality: cfg.video_quality.clone(),
            video_format: cfg.video_format.clone(),
            audio_format: cfg.audio_format.clone(),
            audio_bitrate: cfg.audio_bitrate.clone(),
            embed_thumbnail: cfg.embed_thumbnail,
            embed_metadata: cfg.embed_metadata,
            embed_chapters: cfg.embed_chapters,
            embed_subtitles: cfg.embed_subtitles,
            download_playlist: false,
            download_dir: cfg.download_dir.clone(),
            filename_template: cfg.filename_template.clone(),
        };

        let (tx, rx) = std::sync::mpsc::channel();
        let ctrl = WorkerControl::new();
        spawn_download_worker(vec![task], cfg, false, ctrl, tx);

        let mut finished_entry = None;
        let mut failures = Vec::new();
        let mut saw_progress = false;
        while let Ok(ev) = rx.recv_timeout(std::time::Duration::from_secs(120)) {
            match ev {
                EngineEvent::Progress(_) => saw_progress = true,
                EngineEvent::TaskFinished { entry, .. } => finished_entry = Some(entry),
                EngineEvent::TaskFailed { error, .. } => failures.push(error),
                EngineEvent::BatchFinished { cancelled } => {
                    assert!(!cancelled);
                    break;
                }
                _ => {}
            }
        }

        assert!(failures.is_empty(), "Download failed: {:?}", failures);
        let entry = finished_entry.expect("Expected TaskFinished event");
        assert_eq!(entry.id, "jNQXAC9IVRw");
        assert_eq!(entry.title, "Me at the zoo");
        assert!(entry.file_size > 0, "Expected non-empty downloaded file");
        assert!(
            PathBuf::from(&entry.file_path).is_file(),
            "Downloaded file missing at {}",
            entry.file_path
        );
        assert!(saw_progress, "Expected progress updates during download");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    #[ignore = "requires network access and yt-dlp/ffmpeg binaries"]
    fn live_spawn_download_worker_handles_non_ascii_cp932_title() {
        let tmp = std::env::temp_dir().join(format!("yt_mpeg_live_cp932_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut cfg = crate::config::StorageManager::default_location()
            .map(|s| s.load_config())
            .unwrap_or_default();
        cfg.download_dir = tmp.to_string_lossy().into_owned();

        let mut task = sample_task(DownloadMode::Video);
        task.task_id = allocate_task_id();
        task.url = "https://youtu.be/8p73KvHdcuE".to_string();
        task.video_quality = "360p".to_string();
        task.video_format = "mp4".to_string();
        task.download_dir = cfg.download_dir.clone();
        task.filename_template = cfg.filename_template.clone();

        let (tx, rx) = std::sync::mpsc::channel();
        let ctrl = WorkerControl::new();
        spawn_download_worker(vec![task], cfg, false, ctrl, tx);

        let mut finished_entry = None;
        let mut failures = Vec::new();
        let mut saw_progress = false;
        while let Ok(ev) = rx.recv_timeout(std::time::Duration::from_secs(120)) {
            match ev {
                EngineEvent::Progress(_) => saw_progress = true,
                EngineEvent::TaskFinished { entry, .. } => finished_entry = Some(entry),
                EngineEvent::TaskFailed { error, .. } => failures.push(error),
                EngineEvent::BatchFinished { cancelled } => {
                    assert!(!cancelled);
                    break;
                }
                _ => {}
            }
        }

        assert!(failures.is_empty(), "Download failed: {:?}", failures);
        let entry = finished_entry.expect("Expected TaskFinished event");
        assert!(
            entry.file_size > 0,
            "Expected non-empty downloaded file: {:?}",
            entry
        );
        assert!(
            PathBuf::from(&entry.file_path).is_file(),
            "Downloaded file missing at {}",
            entry.file_path
        );
        assert!(saw_progress, "Expected progress updates during download");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
