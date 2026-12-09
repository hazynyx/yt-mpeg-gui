use crate::config::{EngineManifest, StorageManager};
use crate::paths::{
    ensure_executable, ffmpeg_exe_name, ffprobe_exe_name, find_ffmpeg_binary_in,
    find_ytdlp_binary_in, parse_ffmpeg_short_version, query_ffmpeg_version, query_ytdlp_version,
    ytdlp_exe_name,
};
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const YTDLP_LATEST_API: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
pub const FFMPEG_LATEST_API: &str =
    "https://api.github.com/repos/yt-dlp/FFmpeg-Builds/releases/latest";
pub const APP_LATEST_API: &str = "https://api.github.com/repos/hazynyx/yt-mpeg-gui/releases/latest";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
static SELF_UPDATE_TARGET_EXE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateComponent {
    Ytdlp,
    Ffmpeg,
    App,
}

impl UpdateComponent {
    pub fn label(&self) -> &'static str {
        match self {
            UpdateComponent::Ytdlp => "yt-dlp",
            UpdateComponent::Ffmpeg => "FFmpeg",
            UpdateComponent::App => "yt-mpeg-gui",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ComponentStatus {
    pub installed_version: String,
    pub latest_version: String,
    pub published_at: String,
    pub download_url: String,
    pub asset_name: String,
    pub checksum_url: Option<String>,
    pub update_available: bool,
    pub is_missing: bool,
    pub check_error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct FullUpdateSnapshot {
    pub ytdlp: ComponentStatus,
    pub ffmpeg: ComponentStatus,
    pub app: ComponentStatus,
    pub checked_at: String,
}

impl FullUpdateSnapshot {
    pub fn outdated_components(&self) -> Vec<UpdateComponent> {
        let mut list = Vec::new();
        if (self.ytdlp.is_missing || self.ytdlp.update_available)
            && !self.ytdlp.download_url.is_empty()
        {
            list.push(UpdateComponent::Ytdlp);
        }
        if (self.ffmpeg.is_missing || self.ffmpeg.update_available)
            && !self.ffmpeg.download_url.is_empty()
        {
            list.push(UpdateComponent::Ffmpeg);
        }
        if self.app.update_available && !self.app.download_url.is_empty() {
            list.push(UpdateComponent::App);
        }
        list
    }
}

#[derive(Debug, Clone)]
pub enum UpdaterEvent {
    CheckStarted,
    CheckFinished(Box<FullUpdateSnapshot>),
    Progress {
        component: UpdateComponent,
        percent: f32,
        status: String,
        speed_info: String,
    },
    ComponentFinished {
        component: UpdateComponent,
        success: bool,
        message: String,
        restart_required: bool,
    },
    AllUpdatesFinished {
        success: bool,
        summary: String,
        restart_required: bool,
    },
    Log {
        level: String,
        message: String,
    },
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    #[serde(default)]
    name: String,
    #[serde(default)]
    browser_download_url: String,
    #[serde(default)]
    updated_at: String,
}

fn build_http_client(timeout_secs: u64) -> Result<Client, String> {
    Client::builder()
        .user_agent(format!("yt-mpeg-gui/{APP_VERSION}"))
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
}

pub fn normalize_version_tag(tag: &str) -> String {
    tag.trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string()
}

/// Compare dotted version numbers (supports SemVer like 2.0.1 and CalVer like 2026.08.19).
/// Returns true strictly when `latest` is newer than `current`.
pub fn is_version_newer(current: &str, latest: &str) -> bool {
    let cur_clean = normalize_version_tag(current);
    let lat_clean = normalize_version_tag(latest);
    if cur_clean.is_empty()
        || lat_clean.is_empty()
        || cur_clean.eq_ignore_ascii_case("not found")
        || cur_clean.eq_ignore_ascii_case("unknown")
    {
        return !lat_clean.is_empty();
    }

    let parse_parts = |s: &str| -> (Vec<u64>, bool) {
        let (main_part, has_pre) = match s.split_once('-') {
            Some((a, _)) => (a, true),
            None => (s, false),
        };
        let nums = main_part
            .split('.')
            .map(|seg| {
                let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
                digits.parse::<u64>().unwrap_or(0)
            })
            .collect::<Vec<_>>();
        (nums, has_pre)
    };

    let (c_nums, c_pre) = parse_parts(&cur_clean);
    let (l_nums, l_pre) = parse_parts(&lat_clean);
    let max_len = c_nums.len().max(l_nums.len());
    for i in 0..max_len {
        let cv = *c_nums.get(i).unwrap_or(&0);
        let lv = *l_nums.get(i).unwrap_or(&0);
        if lv > cv {
            return true;
        }
        if lv < cv {
            return false;
        }
    }
    // Same numeric tuple: stable (no prerelease) is newer than prerelease
    c_pre && !l_pre
}

pub fn parse_sha256_sums(content: &str, target_filename: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = match parts.next() {
            Some(h) if h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()) => h,
            _ => continue,
        };
        if let Some(fname) = parts.next() {
            let clean_name = fname.trim_start_matches('*').trim_start_matches("./");
            if clean_name == target_filename
                || Path::new(clean_name).file_name().and_then(|n| n.to_str())
                    == Some(target_filename)
            {
                return Some(hash.to_ascii_lowercase());
            }
        }
    }
    None
}

pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|e| format!("Failed to open {} for hashing: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Failed to read {} for hashing: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn target_ytdlp_asset_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp_linux"
    }
}

fn target_ffmpeg_asset_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "ffmpeg-master-latest-win64-gpl.zip"
    } else {
        "ffmpeg-master-latest-linux64-gpl.tar.xz"
    }
}

fn is_matching_app_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if cfg!(target_os = "windows") {
        (lower.contains("windows") || lower.contains("win64")) && lower.ends_with(".zip")
    } else {
        lower.contains("linux") && (lower.ends_with(".tar.gz") || lower.ends_with(".tgz"))
    }
}

fn extract_date_yyyymmdd_from_ffmpeg_version(ver_line: &str) -> Option<String> {
    // First check for YYYY-MM-DD tokens (e.g. 2026-08-20)
    for token in ver_line.split(|c: char| !c.is_ascii_alphanumeric() && c != '-') {
        if let Some(idx) = token.find("20") {
            let sub = &token[idx..];
            if sub.len() >= 10 {
                let b = sub.as_bytes();
                if b[4] == b'-'
                    && b[7] == b'-'
                    && b[0..4].iter().all(|c| c.is_ascii_digit())
                    && b[5..7].iter().all(|c| c.is_ascii_digit())
                    && b[8..10].iter().all(|c| c.is_ascii_digit())
                {
                    return Some(sub[0..10].replace('-', ""));
                }
            }
        }
    }
    // Then check for compact 8-digit YYYYMMDD tokens separated by '-', '_', spaces, etc.
    for token in ver_line.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.len() == 8 && token.starts_with("20") && token.chars().all(|c| c.is_ascii_digit())
        {
            return Some(token.to_string());
        }
    }
    None
}

fn extract_date_yyyymmdd_from_iso(iso: &str) -> Option<String> {
    let date_part = iso.split('T').next()?;
    if date_part.len() == 10 {
        let compact = date_part.replace('-', "");
        if compact.len() == 8 && compact.chars().all(|c| c.is_ascii_digit()) {
            return Some(compact);
        }
    }
    None
}

pub fn check_ffmpeg_update_needed(
    binary_exists: bool,
    installed_ver_line: &str,
    manifest: &EngineManifest,
    release_published_at: &str,
    expected_asset_name: &str,
) -> bool {
    if !binary_exists {
        return true;
    }
    if !manifest.ffmpeg_published_at.is_empty() && manifest.ffmpeg_asset_name == expected_asset_name
    {
        return manifest.ffmpeg_published_at != release_published_at;
    }
    // Fallback for binaries installed before manifest tracking existed:
    if let (Some(inst_date), Some(rel_date)) = (
        extract_date_yyyymmdd_from_ffmpeg_version(installed_ver_line),
        extract_date_yyyymmdd_from_iso(release_published_at),
    ) {
        return rel_date > inst_date;
    }
    false
}

pub fn check_all_updates(storage: &StorageManager, custom_ffmpeg_path: &str) -> FullUpdateSnapshot {
    let user_bin = storage.bin_dir();
    let manifest = storage.load_manifest();
    let client = build_http_client(12);

    let mut snap = FullUpdateSnapshot {
        checked_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        ..Default::default()
    };

    // 1. yt-dlp status
    if let Some(yt_path) = find_ytdlp_binary_in(&user_bin) {
        match query_ytdlp_version(&yt_path) {
            Ok(v) => snap.ytdlp.installed_version = v,
            Err(_) => snap.ytdlp.installed_version = "Installed (Unknown)".to_string(),
        }
    } else {
        snap.ytdlp.installed_version = "Not Found".to_string();
        snap.ytdlp.is_missing = true;
    }

    // 2. FFmpeg status
    let ff_path_opt = find_ffmpeg_binary_in(Some(custom_ffmpeg_path), &user_bin);
    let mut ff_full_ver = String::new();
    if let Some(ref ff_path) = ff_path_opt {
        match query_ffmpeg_version(ff_path) {
            Ok(line) => {
                snap.ffmpeg.installed_version = parse_ffmpeg_short_version(&line);
                ff_full_ver = line;
            }
            Err(_) => snap.ffmpeg.installed_version = "Installed".to_string(),
        }
    } else {
        snap.ffmpeg.installed_version = "Not Found".to_string();
        snap.ffmpeg.is_missing = true;
    }

    // 3. App status
    snap.app.installed_version = APP_VERSION.to_string();
    snap.app.latest_version = APP_VERSION.to_string();

    let Ok(client) = client else {
        let msg = "HTTP client initialization failed".to_string();
        snap.ytdlp.check_error = Some(msg.clone());
        snap.ffmpeg.check_error = Some(msg.clone());
        snap.app.check_error = Some(msg);
        return snap;
    };

    // Query yt-dlp release
    match fetch_release(&client, YTDLP_LATEST_API) {
        Ok(rel) => {
            let latest = normalize_version_tag(&rel.tag_name);
            snap.ytdlp.latest_version = latest.clone();
            snap.ytdlp.published_at = rel.published_at.clone();
            let target_asset = target_ytdlp_asset_name();
            if let Some(asset) = rel.assets.iter().find(|a| a.name == target_asset) {
                snap.ytdlp.download_url = asset.browser_download_url.clone();
                snap.ytdlp.asset_name = asset.name.clone();
            }
            snap.ytdlp.checksum_url = rel
                .assets
                .iter()
                .find(|a| a.name == "SHA2-256SUMS")
                .map(|a| a.browser_download_url.clone());
            snap.ytdlp.update_available =
                snap.ytdlp.is_missing || is_version_newer(&snap.ytdlp.installed_version, &latest);
        }
        Err(e) => {
            snap.ytdlp.check_error = Some(e);
        }
    }

    // Query FFmpeg release
    match fetch_release(&client, FFMPEG_LATEST_API) {
        Ok(rel) => {
            let target_asset = target_ffmpeg_asset_name();
            let asset_opt = rel.assets.iter().find(|a| a.name == target_asset);
            let pub_ts = asset_opt
                .map(|a| {
                    if !a.updated_at.is_empty() {
                        a.updated_at.clone()
                    } else {
                        rel.published_at.clone()
                    }
                })
                .unwrap_or_else(|| rel.published_at.clone());
            let date_label = extract_date_yyyymmdd_from_iso(&pub_ts)
                .map(|d| format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8]))
                .unwrap_or_else(|| {
                    if rel.tag_name.is_empty() {
                        "latest".to_string()
                    } else {
                        rel.tag_name.clone()
                    }
                });
            snap.ffmpeg.latest_version = date_label;
            snap.ffmpeg.published_at = pub_ts.clone();
            if let Some(asset) = asset_opt {
                snap.ffmpeg.download_url = asset.browser_download_url.clone();
                snap.ffmpeg.asset_name = asset.name.clone();
            }
            snap.ffmpeg.checksum_url = rel
                .assets
                .iter()
                .find(|a| a.name == "checksums.sha256")
                .map(|a| a.browser_download_url.clone());

            let managed_exists = user_bin.join(ffmpeg_exe_name()).is_file();
            let binary_exists = ff_path_opt.is_some();
            snap.ffmpeg.update_available =
                check_ffmpeg_update_needed(
                    binary_exists,
                    &ff_full_ver,
                    &manifest,
                    &pub_ts,
                    target_asset,
                ) && (managed_exists || !binary_exists || custom_ffmpeg_path.trim().is_empty());
        }
        Err(e) => {
            snap.ffmpeg.check_error = Some(e);
        }
    }

    // Query App release
    match fetch_release(&client, APP_LATEST_API) {
        Ok(rel) => {
            let latest = normalize_version_tag(&rel.tag_name);
            snap.app.published_at = rel.published_at.clone();
            if !latest.is_empty() {
                snap.app.latest_version = latest.clone();
            }
            if let Some(asset) = rel.assets.iter().find(|a| is_matching_app_asset(&a.name)) {
                snap.app.download_url = asset.browser_download_url.clone();
                snap.app.asset_name = asset.name.clone();
                snap.app.checksum_url = rel
                    .assets
                    .iter()
                    .find(|a| {
                        let l = a.name.to_ascii_lowercase();
                        l == "checksums.txt" || l.ends_with(".sha256")
                    })
                    .map(|a| a.browser_download_url.clone());
                snap.app.update_available = is_version_newer(APP_VERSION, &latest);
            }
        }
        Err(e) => {
            // 404 when no releases exist yet shouldn't look alarming if app is current
            if !e.contains("404") {
                snap.app.check_error = Some(e);
            }
        }
    }

    snap
}

fn fetch_release(client: &Client, url: &str) -> Result<GitHubRelease, String> {
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("Network request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub API returned HTTP {}", resp.status()));
    }
    resp.json::<GitHubRelease>()
        .map_err(|e| format!("Failed to parse GitHub release JSON: {e}"))
}

pub fn spawn_check_updates(
    storage: StorageManager,
    custom_ffmpeg_path: String,
    tx: Sender<UpdaterEvent>,
) {
    std::thread::spawn(move || {
        let _ = tx.send(UpdaterEvent::CheckStarted);
        let snap = check_all_updates(&storage, &custom_ffmpeg_path);
        let _ = tx.send(UpdaterEvent::CheckFinished(Box::new(snap)));
    });
}

pub fn spawn_update_components(
    storage: StorageManager,
    snapshot: FullUpdateSnapshot,
    components: Vec<UpdateComponent>,
    cancel_flag: Arc<AtomicBool>,
    tx: Sender<UpdaterEvent>,
) {
    std::thread::spawn(move || {
        if components.is_empty() {
            let _ = tx.send(UpdaterEvent::AllUpdatesFinished {
                success: true,
                summary: "All selected components are already up to date.".to_string(),
                restart_required: false,
            });
            return;
        }

        let client = match build_http_client(120) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(UpdaterEvent::AllUpdatesFinished {
                    success: false,
                    summary: e,
                    restart_required: false,
                });
                return;
            }
        };

        let mut any_failed = false;
        let mut restart_required = false;
        let mut messages = Vec::new();

        for comp in components {
            if cancel_flag.load(Ordering::SeqCst) {
                let _ = tx.send(UpdaterEvent::AllUpdatesFinished {
                    success: false,
                    summary: "Update cancelled by user.".to_string(),
                    restart_required,
                });
                return;
            }

            let res = match comp {
                UpdateComponent::Ytdlp => {
                    update_ytdlp(&client, &storage, &snapshot.ytdlp, &cancel_flag, &tx)
                }
                UpdateComponent::Ffmpeg => {
                    update_ffmpeg(&client, &storage, &snapshot.ffmpeg, &cancel_flag, &tx)
                }
                UpdateComponent::App => {
                    update_app_binary(&client, &storage, &snapshot.app, &cancel_flag, &tx)
                }
            };

            match res {
                Ok((msg, needs_restart)) => {
                    if needs_restart {
                        restart_required = true;
                    }
                    messages.push(format!("{}: {}", comp.label(), msg));
                    let _ = tx.send(UpdaterEvent::ComponentFinished {
                        component: comp,
                        success: true,
                        message: msg,
                        restart_required: needs_restart,
                    });
                }
                Err(err) => {
                    any_failed = true;
                    messages.push(format!("{}: {}", comp.label(), err));
                    let _ = tx.send(UpdaterEvent::Log {
                        level: "ERROR".to_string(),
                        message: format!("Update failed for {}: {}", comp.label(), err),
                    });
                    let _ = tx.send(UpdaterEvent::ComponentFinished {
                        component: comp,
                        success: false,
                        message: err,
                        restart_required: false,
                    });
                }
            }
        }

        let _ = tx.send(UpdaterEvent::AllUpdatesFinished {
            success: !any_failed,
            summary: messages.join(" | "),
            restart_required,
        });
    });
}

fn fetch_expected_sha256(
    client: &Client,
    checksum_url: Option<&str>,
    asset_name: &str,
) -> Result<Option<String>, String> {
    let Some(url) = checksum_url else {
        return Ok(None);
    };
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("Failed to fetch checksum file: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Checksum download returned HTTP {}", resp.status()));
    }
    let body = resp
        .text()
        .map_err(|e| format!("Failed to read checksum text: {e}"))?;
    match parse_sha256_sums(&body, asset_name) {
        Some(hash) => Ok(Some(hash)),
        None => Err(format!(
            "Checksum manifest did not contain an entry for {asset_name}"
        )),
    }
}

#[allow(clippy::too_many_arguments)]
fn download_with_progress(
    client: &Client,
    url: &str,
    dest: &Path,
    component: UpdateComponent,
    start_pct: f32,
    end_pct: f32,
    label: &str,
    cancel_flag: &AtomicBool,
    tx: &Sender<UpdaterEvent>,
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create staging directory: {e}"))?;
    }

    let mut resp = client
        .get(url)
        .send()
        .map_err(|e| format!("Download request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download returned HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut file =
        File::create(dest).map_err(|e| format!("Failed to create {}: {e}", dest.display()))?;
    let mut buf = [0u8; 65536];
    let mut downloaded: u64 = 0;
    let started = Instant::now();
    let mut last_emit = Instant::now();

    loop {
        if cancel_flag.load(Ordering::SeqCst) {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err("Update cancelled by user.".to_string());
        }
        let n = resp
            .read(&mut buf)
            .map_err(|e| format!("Download stream error: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Disk write error: {e}"))?;
        downloaded += n as u64;

        if last_emit.elapsed() >= Duration::from_millis(80) {
            last_emit = Instant::now();
            let frac = if total > 0 {
                (downloaded as f32 / total as f32).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let pct = start_pct + frac * (end_pct - start_pct);
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            let mbps = (downloaded as f64 / (1024.0 * 1024.0)) / elapsed;
            let down_mb = downloaded as f64 / (1024.0 * 1024.0);
            let speed_info = if total > 0 {
                let tot_mb = total as f64 / (1024.0 * 1024.0);
                format!("{down_mb:.1} MB / {tot_mb:.1} MB ({mbps:.1} MB/s)")
            } else {
                format!("{down_mb:.1} MB ({mbps:.1} MB/s)")
            };
            let _ = tx.send(UpdaterEvent::Progress {
                component,
                percent: pct,
                status: label.to_string(),
                speed_info,
            });
        }
    }
    file.flush().map_err(|e| format!("Flush error: {e}"))?;
    Ok(())
}

fn verify_sha256_if_available(
    path: &Path,
    expected_opt: Option<&str>,
    label: &str,
) -> Result<String, String> {
    let actual = compute_file_sha256(path)?;
    if let Some(expected) = expected_opt {
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!(
                "SHA-256 verification failed for {label}: expected {expected}, got {actual}"
            ));
        }
    }
    Ok(actual)
}

fn replace_file_safely(staged: &Path, target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create target dir {}: {e}", parent.display()))?;
    }
    if target.exists() {
        let backup = target.with_extension("bak");
        let _ = fs::remove_file(&backup);
        fs::rename(target, &backup)
            .map_err(|e| format!("Failed to move existing {} aside: {e}", target.display()))?;
        if let Err(e) = fs::rename(staged, target) {
            // Try copy fallback if across filesystems, else restore backup
            if fs::copy(staged, target).is_err() {
                let _ = fs::rename(&backup, target);
                return Err(format!("Failed to install {}: {e}", target.display()));
            }
            let _ = fs::remove_file(staged);
        }
        let _ = fs::remove_file(&backup);
    } else if let Err(e) = fs::rename(staged, target) {
        fs::copy(staged, target)
            .map_err(|e2| format!("Failed to install {}: {e} / {e2}", target.display()))?;
        let _ = fs::remove_file(staged);
    }
    Ok(())
}

fn update_ytdlp(
    client: &Client,
    storage: &StorageManager,
    status: &ComponentStatus,
    cancel_flag: &AtomicBool,
    tx: &Sender<UpdaterEvent>,
) -> Result<(String, bool), String> {
    if status.download_url.is_empty() {
        return Err("No compatible yt-dlp release asset URL found.".to_string());
    }
    let bin_dir = storage.bin_dir();
    let staging_dir = bin_dir.join("staging");
    let _ = fs::remove_dir_all(&staging_dir);
    fs::create_dir_all(&staging_dir).map_err(|e| format!("Failed to create staging dir: {e}"))?;

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::Ytdlp,
        percent: 5.0,
        status: "Fetching yt-dlp checksums...".to_string(),
        speed_info: String::new(),
    });
    let expected_sha =
        fetch_expected_sha256(client, status.checksum_url.as_deref(), &status.asset_name)?;

    let staged_file = staging_dir.join(ytdlp_exe_name());
    download_with_progress(
        client,
        &status.download_url,
        &staged_file,
        UpdateComponent::Ytdlp,
        10.0,
        88.0,
        "Downloading yt-dlp binary...",
        cancel_flag,
        tx,
    )?;

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::Ytdlp,
        percent: 92.0,
        status: "Verifying yt-dlp SHA-256...".to_string(),
        speed_info: String::new(),
    });
    let actual_sha = verify_sha256_if_available(&staged_file, expected_sha.as_deref(), "yt-dlp")?;
    ensure_executable(&staged_file)?;

    let target_file = bin_dir.join(ytdlp_exe_name());
    replace_file_safely(&staged_file, &target_file)?;
    let _ = fs::remove_dir_all(&staging_dir);

    let mut manifest = storage.load_manifest();
    manifest.ytdlp_tag = status.latest_version.clone();
    manifest.ytdlp_sha256 = actual_sha;
    let _ = storage.save_manifest(&manifest);

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::Ytdlp,
        percent: 100.0,
        status: "yt-dlp updated.".to_string(),
        speed_info: String::new(),
    });
    let _ = tx.send(UpdaterEvent::Log {
        level: "SUCCESS".to_string(),
        message: format!("Updated yt-dlp to v{}", status.latest_version),
    });

    Ok((format!("Updated to v{}", status.latest_version), false))
}

fn update_ffmpeg(
    client: &Client,
    storage: &StorageManager,
    status: &ComponentStatus,
    cancel_flag: &AtomicBool,
    tx: &Sender<UpdaterEvent>,
) -> Result<(String, bool), String> {
    let url = if status.download_url.is_empty() {
        if cfg!(target_os = "windows") {
            "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip"
        } else {
            "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz"
        }
    } else {
        status.download_url.as_str()
    };
    let asset_name = if status.asset_name.is_empty() {
        target_ffmpeg_asset_name()
    } else {
        status.asset_name.as_str()
    };

    let bin_dir = storage.bin_dir();
    let staging_dir = bin_dir.join("staging_ffmpeg");
    let _ = fs::remove_dir_all(&staging_dir);
    fs::create_dir_all(&staging_dir).map_err(|e| format!("Failed to create staging dir: {e}"))?;

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::Ffmpeg,
        percent: 5.0,
        status: "Fetching FFmpeg checksums...".to_string(),
        speed_info: String::new(),
    });
    let expected_sha = fetch_expected_sha256(client, status.checksum_url.as_deref(), asset_name)?;

    let archive_path = staging_dir.join(asset_name);
    download_with_progress(
        client,
        url,
        &archive_path,
        UpdateComponent::Ffmpeg,
        10.0,
        80.0,
        "Downloading FFmpeg archive...",
        cancel_flag,
        tx,
    )?;

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::Ffmpeg,
        percent: 84.0,
        status: "Verifying FFmpeg archive checksum...".to_string(),
        speed_info: String::new(),
    });
    let actual_sha = verify_sha256_if_available(&archive_path, expected_sha.as_deref(), "FFmpeg")?;

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::Ffmpeg,
        percent: 90.0,
        status: "Extracting ffmpeg and ffprobe...".to_string(),
        speed_info: String::new(),
    });

    let staged_ff = staging_dir.join(ffmpeg_exe_name());
    let staged_fp = staging_dir.join(ffprobe_exe_name());
    extract_ffmpeg_archive(&archive_path, &staged_ff, &staged_fp)?;

    if !staged_ff.is_file() {
        return Err("Extracted archive did not contain ffmpeg binary.".to_string());
    }
    ensure_executable(&staged_ff)?;
    replace_file_safely(&staged_ff, &bin_dir.join(ffmpeg_exe_name()))?;
    if staged_fp.is_file() {
        ensure_executable(&staged_fp)?;
        replace_file_safely(&staged_fp, &bin_dir.join(ffprobe_exe_name()))?;
    }

    let _ = fs::remove_dir_all(&staging_dir);

    let mut manifest = storage.load_manifest();
    manifest.ffmpeg_tag = status.latest_version.clone();
    manifest.ffmpeg_published_at = status.published_at.clone();
    manifest.ffmpeg_asset_name = asset_name.to_string();
    manifest.ffmpeg_sha256 = actual_sha;
    let _ = storage.save_manifest(&manifest);

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::Ffmpeg,
        percent: 100.0,
        status: "FFmpeg updated.".to_string(),
        speed_info: String::new(),
    });
    let _ = tx.send(UpdaterEvent::Log {
        level: "SUCCESS".to_string(),
        message: format!("Updated FFmpeg ({})", status.latest_version),
    });

    Ok((format!("Updated ({})", status.latest_version), false))
}

fn extract_ffmpeg_archive(
    archive_path: &Path,
    dest_ffmpeg: &Path,
    dest_ffprobe: &Path,
) -> Result<(), String> {
    let lower = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let ff_name = ffmpeg_exe_name();
    let fp_name = ffprobe_exe_name();

    if lower.ends_with(".zip") {
        let f = File::open(archive_path).map_err(|e| format!("Failed to open zip archive: {e}"))?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("Invalid zip archive: {e}"))?;
        for i in 0..zip.len() {
            let mut entry = zip
                .by_index(i)
                .map_err(|e| format!("Zip read error: {e}"))?;
            if entry.is_dir() {
                continue;
            }
            let base = Path::new(entry.name())
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            let target = if base == ff_name {
                Some(dest_ffmpeg)
            } else if base == fp_name {
                Some(dest_ffprobe)
            } else {
                None
            };
            if let Some(t) = target {
                let mut out = File::create(t)
                    .map_err(|e| format!("Failed to create {}: {e}", t.display()))?;
                std::io::copy(&mut entry, &mut out)
                    .map_err(|e| format!("Failed to extract {base}: {e}"))?;
            }
        }
        return Ok(());
    }

    if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        let f =
            File::open(archive_path).map_err(|e| format!("Failed to open tar.xz archive: {e}"))?;
        let decompressor = xz2::read::XzDecoder::new(f);
        let mut archive = tar::Archive::new(decompressor);
        let entries = archive
            .entries()
            .map_err(|e| format!("Invalid tar archive: {e}"))?;
        for entry_res in entries {
            let mut entry = entry_res.map_err(|e| format!("Tar entry error: {e}"))?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = entry
                .path()
                .map_err(|e| format!("Tar path error: {e}"))?
                .into_owned();
            let base = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let target = if base == ff_name {
                Some(dest_ffmpeg)
            } else if base == fp_name {
                Some(dest_ffprobe)
            } else {
                None
            };
            if let Some(t) = target {
                let mut out = File::create(t)
                    .map_err(|e| format!("Failed to create {}: {e}", t.display()))?;
                std::io::copy(&mut entry, &mut out)
                    .map_err(|e| format!("Failed to extract {base}: {e}"))?;
            }
        }
        return Ok(());
    }

    Err(format!(
        "Unsupported archive format: {}",
        archive_path.display()
    ))
}

fn update_app_binary(
    client: &Client,
    storage: &StorageManager,
    status: &ComponentStatus,
    cancel_flag: &AtomicBool,
    tx: &Sender<UpdaterEvent>,
) -> Result<(String, bool), String> {
    if status.download_url.is_empty() {
        return Err("No compatible application release asset found for this OS.".to_string());
    }

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Could not determine current executable path: {e}"))?;
    let staging_dir = storage.bin_dir().join("staging_app");
    let _ = fs::remove_dir_all(&staging_dir);
    fs::create_dir_all(&staging_dir).map_err(|e| format!("Failed to create staging dir: {e}"))?;

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::App,
        percent: 5.0,
        status: "Checking release checksums...".to_string(),
        speed_info: String::new(),
    });
    let expected_sha =
        fetch_expected_sha256(client, status.checksum_url.as_deref(), &status.asset_name)?;

    let archive_path = staging_dir.join(&status.asset_name);
    download_with_progress(
        client,
        &status.download_url,
        &archive_path,
        UpdateComponent::App,
        10.0,
        82.0,
        &format!("Downloading yt-mpeg-gui v{}...", status.latest_version),
        cancel_flag,
        tx,
    )?;

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::App,
        percent: 88.0,
        status: "Verifying package integrity...".to_string(),
        speed_info: String::new(),
    });
    let _ = verify_sha256_if_available(
        &archive_path,
        expected_sha.as_deref(),
        "yt-mpeg-gui release",
    )?;

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::App,
        percent: 94.0,
        status: "Staging executable replacement...".to_string(),
        speed_info: String::new(),
    });

    let exe_name = if cfg!(target_os = "windows") {
        "yt-mpeg-gui.exe"
    } else {
        "yt-mpeg-gui"
    };
    let staged_exe = staging_dir.join(exe_name);
    extract_single_binary_from_archive(&archive_path, exe_name, &staged_exe)?;
    ensure_executable(&staged_exe)?;

    // Self-replace the running binary safely
    let old_exe = current_exe.with_extension("old");
    let _ = fs::remove_file(&old_exe);
    fs::rename(&current_exe, &old_exe).map_err(|e| {
        format!(
            "Failed to stage running executable {} (try running from a writable folder): {e}",
            current_exe.display()
        )
    })?;

    if let Err(e) = fs::rename(&staged_exe, &current_exe) {
        if let Err(e2) = fs::copy(&staged_exe, &current_exe) {
            let _ = fs::rename(&old_exe, &current_exe);
            return Err(format!("Failed to write new executable: {e} / {e2}"));
        }
        let _ = fs::remove_file(&staged_exe);
    }
    let _ = ensure_executable(&current_exe);
    if let Ok(mut guard) = SELF_UPDATE_TARGET_EXE.lock() {
        *guard = Some(current_exe.clone());
    }
    #[cfg(unix)]
    {
        let _ = fs::remove_file(&old_exe);
    }
    let _ = fs::remove_dir_all(&staging_dir);

    let _ = tx.send(UpdaterEvent::Progress {
        component: UpdateComponent::App,
        percent: 100.0,
        status: format!("v{} ready! Restart to apply.", status.latest_version),
        speed_info: String::new(),
    });
    let _ = tx.send(UpdaterEvent::Log {
        level: "SUCCESS".to_string(),
        message: format!(
            "Application updated to v{}. Restart required.",
            status.latest_version
        ),
    });

    Ok((
        format!("Updated to v{} (Restart required)", status.latest_version),
        true,
    ))
}

fn extract_single_binary_from_archive(
    archive_path: &Path,
    target_bin_name: &str,
    dest_path: &Path,
) -> Result<(), String> {
    let lower = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if lower.ends_with(".zip") {
        let f = File::open(archive_path).map_err(|e| format!("Failed to open release zip: {e}"))?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("Invalid release zip: {e}"))?;
        for i in 0..zip.len() {
            let mut entry = zip
                .by_index(i)
                .map_err(|e| format!("Zip read error: {e}"))?;
            if entry.is_dir() {
                continue;
            }
            let base = Path::new(entry.name())
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            if base == target_bin_name {
                let mut out = File::create(dest_path)
                    .map_err(|e| format!("Failed to create {}: {e}", dest_path.display()))?;
                std::io::copy(&mut entry, &mut out)
                    .map_err(|e| format!("Failed to extract {base}: {e}"))?;
                return Ok(());
            }
        }
        return Err(format!(
            "Binary {target_bin_name} not found inside zip archive"
        ));
    }

    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        // Use flate2 via zip? Wait: we didn't add flate2 yet, let's check if tar.gz needs flate2 or xz2!
        // Let's make sure Cargo.toml includes flate2 for .tar.gz Linux app self-update!
        let f =
            File::open(archive_path).map_err(|e| format!("Failed to open release tar.gz: {e}"))?;
        let gz = flate2::read::GzDecoder::new(f);
        let mut archive = tar::Archive::new(gz);
        let entries = archive
            .entries()
            .map_err(|e| format!("Invalid tar.gz archive: {e}"))?;
        for entry_res in entries {
            let mut entry = entry_res.map_err(|e| format!("Tar entry error: {e}"))?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = entry
                .path()
                .map_err(|e| format!("Tar path error: {e}"))?
                .into_owned();
            let base = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if base == target_bin_name {
                let mut out = File::create(dest_path)
                    .map_err(|e| format!("Failed to create {}: {e}", dest_path.display()))?;
                std::io::copy(&mut entry, &mut out)
                    .map_err(|e| format!("Failed to extract {base}: {e}"))?;
                return Ok(());
            }
        }
        return Err(format!(
            "Binary {target_bin_name} not found inside tar.gz archive"
        ));
    }

    Err(format!(
        "Unsupported release package format: {}",
        archive_path.display()
    ))
}

pub fn cleanup_old_self_update_file() {
    if let Ok(exe) = std::env::current_exe() {
        let old = exe.with_extension("old");
        if old.is_file() {
            let _ = fs::remove_file(&old);
        }
    }
}

pub fn resolve_relaunch_exe_path(raw_exe: &Path) -> PathBuf {
    let s = raw_exe.to_string_lossy();
    let stripped = s.strip_suffix(" (deleted)").unwrap_or(&s);
    let p = PathBuf::from(stripped);
    if p.extension().and_then(|e| e.to_str()) == Some("old") {
        if cfg!(target_os = "windows") {
            let candidate = p.with_extension("exe");
            if candidate.is_file() {
                return candidate;
            }
        } else {
            let candidate = p.with_extension("");
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    p
}

pub fn relaunch_self_and_exit() -> Result<(), String> {
    let remembered = SELF_UPDATE_TARGET_EXE.lock().ok().and_then(|g| g.clone());
    let exe = match remembered {
        Some(p) if p.is_file() => p,
        _ => {
            let raw = std::env::current_exe()
                .map_err(|e| format!("Failed to locate executable for relaunch: {e}"))?;
            resolve_relaunch_exe_path(&raw)
        }
    };
    std::process::Command::new(&exe)
        .spawn()
        .map_err(|e| format!("Failed to relaunch {}: {e}", exe.display()))?;
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_semver_and_calver() {
        assert!(is_version_newer("2.0.0", "2.0.1"));
        assert!(is_version_newer("2.0.0", "v2.1.0"));
        assert!(!is_version_newer("2.0.1", "2.0.0"));
        assert!(!is_version_newer("2.0.0", "v2.0.0"));
        assert!(is_version_newer("2.0.0-rc.1", "2.0.0"));

        assert!(is_version_newer("2026.08.19", "2026.12.01"));
        assert!(!is_version_newer("2026.12.01", "2026.08.19"));
        assert!(!is_version_newer("2026.12.01", "2026.12.01"));
        assert!(is_version_newer("Not Found", "2026.12.01"));
    }

    #[test]
    fn parse_sha256_sums_matches_exact_asset() {
        let sums = "\
# comment
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  yt-dlp
fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210 *yt-dlp.exe
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  ./ffmpeg-master-latest-linux64-gpl.tar.xz
";
        assert_eq!(
            parse_sha256_sums(sums, "yt-dlp.exe").as_deref(),
            Some("fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210")
        );
        assert_eq!(
            parse_sha256_sums(sums, "ffmpeg-master-latest-linux64-gpl.tar.xz").as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(parse_sha256_sums(sums, "missing.zip"), None);
    }

    #[test]
    fn ffmpeg_update_detection_uses_manifest_and_date_fallback() {
        let manifest = EngineManifest {
            ffmpeg_published_at: "2026-12-01T00:00:00Z".to_string(),
            ffmpeg_asset_name: "ffmpeg-master-latest-win64-gpl.zip".to_string(),
            ..Default::default()
        };

        assert!(!check_ffmpeg_update_needed(
            true,
            "ffmpeg version N-118200-20261201",
            &manifest,
            "2026-12-01T00:00:00Z",
            "ffmpeg-master-latest-win64-gpl.zip",
        ));
        assert!(check_ffmpeg_update_needed(
            true,
            "ffmpeg version N-118200-20261201",
            &manifest,
            "2026-12-08T00:00:00Z",
            "ffmpeg-master-latest-win64-gpl.zip",
        ));

        // Legacy binary with no manifest: compare build date in ffmpeg -version vs published_at
        let empty_manifest = EngineManifest::default();
        assert!(check_ffmpeg_update_needed(
            true,
            "ffmpeg version N-118000-gabcdef-20260820 Copyright",
            &empty_manifest,
            "2026-12-08T00:00:00Z",
            "ffmpeg-master-latest-win64-gpl.zip",
        ));
        assert!(!check_ffmpeg_update_needed(
            true,
            "ffmpeg version N-118500-gabcdef-20261208 Copyright",
            &empty_manifest,
            "2026-12-08T00:00:00Z",
            "ffmpeg-master-latest-win64-gpl.zip",
        ));
    }

    #[test]
    fn outdated_components_only_selects_components_needing_update() {
        let mut snap = FullUpdateSnapshot::default();
        snap.ytdlp.update_available = false;
        snap.ytdlp.is_missing = false;
        snap.ytdlp.download_url = "https://example.com/yt-dlp".to_string();

        snap.ffmpeg.is_missing = true;
        snap.ffmpeg.download_url = "https://example.com/ffmpeg.zip".to_string();

        snap.app.update_available = true;
        snap.app.download_url = "https://example.com/app.zip".to_string();

        assert_eq!(
            snap.outdated_components(),
            vec![UpdateComponent::Ffmpeg, UpdateComponent::App]
        );
    }

    #[test]
    fn resolve_relaunch_exe_path_handles_linux_deleted_old_suffix() {
        let base = std::env::temp_dir().join(format!("yt_mpeg_relaunch_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let real_bin = if cfg!(target_os = "windows") {
            base.join("yt-mpeg-gui.exe")
        } else {
            base.join("yt-mpeg-gui")
        };
        fs::write(&real_bin, b"bin").unwrap();

        let deleted_old = base.join("yt-mpeg-gui.old (deleted)");
        assert_eq!(resolve_relaunch_exe_path(&deleted_old), real_bin);

        let just_old = base.join("yt-mpeg-gui.old");
        assert_eq!(resolve_relaunch_exe_path(&just_old), real_bin);

        let _ = fs::remove_dir_all(&base);
    }
}
