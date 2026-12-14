use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_HISTORY_ITEMS: usize = 200;

pub const SPONSORBLOCK_ALL_CATEGORIES: &[(&str, &str)] = &[
    ("sponsor", "Sponsor"),
    ("selfpromo", "Self-Promotion"),
    ("interaction", "Interaction Reminder"),
    ("intro", "Intro / Intermission"),
    ("outro", "Outro / Endcards"),
    ("preview", "Preview / Recap"),
    ("music_offtopic", "Non-Music Section"),
    ("filler", "Filler / Tangent"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum ThemeAccent {
    DarkCyan,
    DarkPurple,
    DarkEmerald,
    DarkRose,
    DarkAmber,
    DarkIndigo,
    DarkTeal,
    LightSlate,
}

impl ThemeAccent {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemeAccent::DarkCyan => "dark_cyan",
            ThemeAccent::DarkPurple => "dark_purple",
            ThemeAccent::DarkEmerald => "dark_emerald",
            ThemeAccent::DarkRose => "dark_rose",
            ThemeAccent::DarkAmber => "dark_amber",
            ThemeAccent::DarkIndigo => "dark_indigo",
            ThemeAccent::DarkTeal => "dark_teal",
            ThemeAccent::LightSlate => "light_slate",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ThemeAccent::DarkCyan => "Midnight Cyan",
            ThemeAccent::DarkPurple => "Royal Violet",
            ThemeAccent::DarkEmerald => "Emerald Studio",
            ThemeAccent::DarkRose => "Crimson Rose",
            ThemeAccent::DarkAmber => "Sunset Amber",
            ThemeAccent::DarkIndigo => "Ocean Indigo",
            ThemeAccent::DarkTeal => "Cyber Teal",
            ThemeAccent::LightSlate => "Clean Light",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark_purple" | "purple" | "royal_violet" => ThemeAccent::DarkPurple,
            "dark_emerald" | "emerald" | "emerald_studio" => ThemeAccent::DarkEmerald,
            "dark_rose" | "rose" | "crimson_rose" => ThemeAccent::DarkRose,
            "dark_amber" | "amber" | "sunset_amber" => ThemeAccent::DarkAmber,
            "dark_indigo" | "indigo" | "ocean_indigo" => ThemeAccent::DarkIndigo,
            "dark_teal" | "teal" | "cyber_teal" => ThemeAccent::DarkTeal,
            "light_slate" | "light" | "clean_light" => ThemeAccent::LightSlate,
            _ => ThemeAccent::DarkCyan,
        }
    }

    pub fn all() -> &'static [ThemeAccent] {
        &[
            ThemeAccent::DarkCyan,
            ThemeAccent::DarkPurple,
            ThemeAccent::DarkEmerald,
            ThemeAccent::DarkRose,
            ThemeAccent::DarkAmber,
            ThemeAccent::DarkIndigo,
            ThemeAccent::DarkTeal,
            ThemeAccent::LightSlate,
        ]
    }
}

fn default_download_dir() -> String {
    crate::paths::default_downloads_dir()
        .to_string_lossy()
        .into_owned()
}
fn default_mode() -> String {
    "video".to_string()
}
fn default_video_quality() -> String {
    "best".to_string()
}
fn default_video_format() -> String {
    "mp4".to_string()
}
fn default_audio_format() -> String {
    "mp3".to_string()
}
fn default_audio_bitrate() -> String {
    "320k".to_string()
}
fn default_true() -> bool {
    true
}
fn default_sub_langs() -> String {
    "en".to_string()
}
fn default_sponsorblock_categories() -> Vec<String> {
    vec![
        "sponsor".to_string(),
        "selfpromo".to_string(),
        "interaction".to_string(),
    ]
}
fn default_browser_cookies() -> String {
    "none".to_string()
}
fn default_concurrent_fragments() -> u32 {
    4
}
fn default_filename_template() -> String {
    "%(title)s [%(resolution)s].%(ext)s".to_string()
}
fn default_theme() -> String {
    "dark_cyan".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub download_dir: String,
    pub default_mode: String,
    pub video_quality: String,
    pub video_format: String,
    pub audio_format: String,
    pub audio_bitrate: String,
    pub embed_thumbnail: bool,
    pub embed_metadata: bool,
    pub embed_chapters: bool,
    pub embed_subtitles: bool,
    pub write_subtitles: bool,
    pub subtitles_languages: String,
    pub auto_subtitles: bool,
    pub sponsorblock_enabled: bool,
    pub sponsorblock_categories: Vec<String>,
    pub browser_cookies: String,
    pub custom_cookies_file: String,
    pub rate_limit: String,
    pub concurrent_fragments: u32,
    pub proxy: String,
    pub filename_template: String,
    pub custom_args: String,
    pub custom_ffmpeg_path: String,
    pub theme: String,
    pub check_updates_startup: bool,
    pub continue_queue_on_error: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            default_mode: default_mode(),
            video_quality: default_video_quality(),
            video_format: default_video_format(),
            audio_format: default_audio_format(),
            audio_bitrate: default_audio_bitrate(),
            embed_thumbnail: default_true(),
            embed_metadata: default_true(),
            embed_chapters: default_true(),
            embed_subtitles: false,
            write_subtitles: false,
            subtitles_languages: default_sub_langs(),
            auto_subtitles: false,
            sponsorblock_enabled: false,
            sponsorblock_categories: default_sponsorblock_categories(),
            browser_cookies: default_browser_cookies(),
            custom_cookies_file: String::new(),
            rate_limit: String::new(),
            concurrent_fragments: default_concurrent_fragments(),
            proxy: String::new(),
            filename_template: default_filename_template(),
            custom_args: String::new(),
            custom_ffmpeg_path: String::new(),
            theme: default_theme(),
            check_updates_startup: default_true(),
            continue_queue_on_error: default_true(),
            extra: BTreeMap::new(),
        }
    }
}

impl AppConfig {
    pub fn theme_accent(&self) -> ThemeAccent {
        ThemeAccent::from_str_lossy(&self.theme)
    }
}

fn deserialize_lenient_u64<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    let val = Option::<serde_json::Value>::deserialize(deserializer)?;
    match val {
        Some(serde_json::Value::Number(n)) => {
            if let Some(u) = n.as_u64() {
                Ok(u)
            } else if let Some(f) = n.as_f64() {
                Ok(f.max(0.0).round() as u64)
            } else {
                Ok(0)
            }
        }
        Some(serde_json::Value::String(s)) => Ok(s.trim().parse::<u64>().unwrap_or(0)),
        _ => Ok(0),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HistoryEntry {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    #[serde(deserialize_with = "deserialize_lenient_u64")]
    pub duration: u64,
    pub format: String,
    pub file_path: String,
    #[serde(deserialize_with = "deserialize_lenient_u64")]
    pub file_size: u64,
    pub thumbnail_url: String,
    #[serde(deserialize_with = "deserialize_lenient_u64")]
    pub timestamp: u64,
    pub status: String,
}

impl Default for HistoryEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            url: String::new(),
            title: String::new(),
            channel: "Unknown".to_string(),
            duration: 0,
            format: "video (mp4)".to_string(),
            file_path: String::new(),
            file_size: 0,
            thumbnail_url: String::new(),
            timestamp: 0,
            status: "Completed".to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EngineManifest {
    pub ytdlp_tag: String,
    pub ytdlp_sha256: String,
    pub ffmpeg_tag: String,
    pub ffmpeg_published_at: String,
    pub ffmpeg_asset_name: String,
    pub ffmpeg_sha256: String,
}

#[derive(Debug, Clone)]
pub struct StorageManager {
    pub config_dir: PathBuf,
    pub config_file: PathBuf,
    pub history_file: PathBuf,
    pub manifest_file: PathBuf,
}

impl StorageManager {
    pub fn new(config_dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&config_dir)
            .map_err(|e| format!("Failed to create config dir {}: {e}", config_dir.display()))?;
        let bin_dir = config_dir.join("bin");
        fs::create_dir_all(&bin_dir)
            .map_err(|e| format!("Failed to create bin dir {}: {e}", bin_dir.display()))?;

        let config_file = config_dir.join("config.json");
        let history_file = config_dir.join("history.json");
        let manifest_file = bin_dir.join("engine_manifest.json");

        Ok(Self {
            config_dir,
            config_file,
            history_file,
            manifest_file,
        })
    }

    pub fn default_location() -> Result<Self, String> {
        Self::new(crate::paths::app_data_dir())
    }

    pub fn bin_dir(&self) -> PathBuf {
        self.config_dir.join("bin")
    }

    pub fn load_config(&self) -> AppConfig {
        if !self.config_file.is_file() {
            return AppConfig::default();
        }
        match fs::read_to_string(&self.config_file) {
            Ok(raw) => serde_json::from_str::<AppConfig>(&raw).unwrap_or_default(),
            Err(_) => AppConfig::default(),
        }
    }

    pub fn save_config(&self, cfg: &AppConfig) -> Result<(), String> {
        fs::create_dir_all(&self.config_dir)
            .map_err(|e| format!("Failed to create config dir: {e}"))?;
        let data = serde_json::to_string_pretty(cfg)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        atomic_write_string(&self.config_file, &data)
    }

    pub fn load_history(&self) -> Vec<HistoryEntry> {
        if !self.history_file.is_file() {
            return Vec::new();
        }
        match fs::read_to_string(&self.history_file) {
            Ok(raw) => serde_json::from_str::<Vec<HistoryEntry>>(&raw).unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    pub fn save_history(&self, entries: &[HistoryEntry]) -> Result<(), String> {
        fs::create_dir_all(&self.config_dir)
            .map_err(|e| format!("Failed to create config dir: {e}"))?;
        let capped = if entries.len() > MAX_HISTORY_ITEMS {
            &entries[..MAX_HISTORY_ITEMS]
        } else {
            entries
        };
        let data = serde_json::to_string_pretty(capped)
            .map_err(|e| format!("Failed to serialize history: {e}"))?;
        atomic_write_string(&self.history_file, &data)
    }

    pub fn add_history_entry(&self, mut entry: HistoryEntry) -> Result<Vec<HistoryEntry>, String> {
        if entry.timestamp == 0 {
            entry.timestamp = now_unix_secs();
        }
        if entry.id.is_empty() {
            entry.id = format!("item-{}", entry.timestamp);
        }
        let mut history = self.load_history();
        history.insert(0, entry);
        history.truncate(MAX_HISTORY_ITEMS);
        self.save_history(&history)?;
        Ok(history)
    }

    pub fn remove_history_entry(
        &self,
        id: &str,
        timestamp: u64,
    ) -> Result<Vec<HistoryEntry>, String> {
        let mut history = self.load_history();
        let before = history.len();
        history.retain(|item| !(item.id == id && (timestamp == 0 || item.timestamp == timestamp)));
        if history.len() == before && !id.is_empty() {
            history.retain(|item| item.id != id);
        }
        self.save_history(&history)?;
        Ok(history)
    }

    pub fn clear_history(&self) -> Result<(), String> {
        self.save_history(&[])
    }

    pub fn load_manifest(&self) -> EngineManifest {
        if !self.manifest_file.is_file() {
            return EngineManifest::default();
        }
        match fs::read_to_string(&self.manifest_file) {
            Ok(raw) => serde_json::from_str::<EngineManifest>(&raw).unwrap_or_default(),
            Err(_) => EngineManifest::default(),
        }
    }

    pub fn save_manifest(&self, manifest: &EngineManifest) -> Result<(), String> {
        if let Some(parent) = self.manifest_file.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create bin dir: {e}"))?;
        }
        let data = serde_json::to_string_pretty(manifest)
            .map_err(|e| format!("Failed to serialize engine manifest: {e}"))?;
        atomic_write_string(&self.manifest_file, &data)
    }
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn atomic_write_string(path: &Path, content: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content.as_bytes())
        .map_err(|e| format!("Failed to write {}: {e}", tmp.display()))?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| format!("Failed to save {}: {e}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "yt_mpeg_gui_test_{}_{}_{}",
            name,
            std::process::id(),
            now_unix_secs()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn config_backwards_compatible_partial_json() {
        let dir = temp_dir("cfg_partial");
        let mgr = StorageManager::new(dir.clone()).unwrap();
        let raw = r#"{
            "download_dir": "D:\\Media",
            "theme": "dark_purple",
            "sponsorblock_enabled": true,
            "unknown_future_key": 42
        }"#;
        fs::write(&mgr.config_file, raw).unwrap();

        let loaded = mgr.load_config();
        assert_eq!(loaded.download_dir, "D:\\Media");
        assert_eq!(loaded.theme, "dark_purple");
        assert_eq!(loaded.theme_accent(), ThemeAccent::DarkPurple);
        assert!(loaded.sponsorblock_enabled);
        assert_eq!(loaded.concurrent_fragments, 4);
        assert!(loaded.check_updates_startup);
        assert_eq!(
            loaded.filename_template,
            "%(title)s [%(resolution)s].%(ext)s"
        );
        assert_eq!(
            loaded
                .extra
                .get("unknown_future_key")
                .and_then(|v| v.as_i64()),
            Some(42)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_handles_corrupt_json_gracefully() {
        let dir = temp_dir("cfg_corrupt");
        let mgr = StorageManager::new(dir.clone()).unwrap();
        fs::write(&mgr.config_file, "{not valid json").unwrap();
        let loaded = mgr.load_config();
        assert_eq!(loaded.video_format, "mp4");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_caps_at_200_and_removes_entry() {
        let dir = temp_dir("hist_cap");
        let mgr = StorageManager::new(dir.clone()).unwrap();

        let mut initial = Vec::new();
        for i in 0..205 {
            initial.push(HistoryEntry {
                id: format!("id-{i}"),
                title: format!("Title {i}"),
                timestamp: 1000 + i as u64,
                ..Default::default()
            });
        }
        mgr.save_history(&initial).unwrap();
        let loaded = mgr.load_history();
        assert_eq!(loaded.len(), MAX_HISTORY_ITEMS);

        let after_add = mgr
            .add_history_entry(HistoryEntry {
                id: "newest".to_string(),
                title: "Newest".to_string(),
                timestamp: 9999,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(after_add.len(), MAX_HISTORY_ITEMS);
        assert_eq!(after_add[0].id, "newest");

        let after_rm = mgr.remove_history_entry("newest", 9999).unwrap();
        assert_eq!(after_rm.len(), MAX_HISTORY_ITEMS - 1);
        assert!(!after_rm.iter().any(|x| x.id == "newest"));

        mgr.clear_history().unwrap();
        assert!(mgr.load_history().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_deserializes_legacy_numeric_variants() {
        let raw = r#"[
            {
                "channel": "Test Channel",
                "duration": 125.7,
                "file_path": "/tmp/v.mp4",
                "file_size": 1024,
                "format": "video (mp4)",
                "id": "abc",
                "status": "Completed",
                "thumbnail_url": "",
                "timestamp": 1700000000,
                "title": "Demo",
                "url": "https://example.com/v"
            },
            {
                "title": "Minimal Entry",
                "url": "https://example.com/v2"
            }
        ]"#;
        let parsed: Vec<HistoryEntry> = serde_json::from_str(raw).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].duration, 126);
        assert_eq!(parsed[1].duration, 0);
        assert_eq!(parsed[1].status, "Completed");
    }
}
