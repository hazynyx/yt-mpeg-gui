use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn home_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(profile) = env::var_os("USERPROFILE") {
            return PathBuf::from(profile);
        }
        if let (Some(drive), Some(path)) = (env::var_os("HOMEDRIVE"), env::var_os("HOMEPATH")) {
            let mut p = PathBuf::from(drive);
            p.push(path);
            return p;
        }
    }
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home);
    }
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn app_data_dir() -> PathBuf {
    home_dir().join(".yt-mpeg-gui")
}

pub fn user_bin_dir() -> PathBuf {
    app_data_dir().join("bin")
}

pub fn default_downloads_dir() -> PathBuf {
    home_dir().join("Downloads")
}

pub fn ytdlp_exe_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

pub fn ffmpeg_exe_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

pub fn ffprobe_exe_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "ffprobe.exe"
    } else {
        "ffprobe"
    }
}

pub fn is_executable_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        if !path.is_file() {
            return false;
        }
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            return (meta.permissions().mode() & 0o111) != 0;
        }
        false
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

#[cfg(unix)]
pub fn ensure_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("Failed to read permissions for {}: {e}", path.display()))?;
    let mut perms = meta.permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms)
        .map_err(|e| format!("Failed to set executable bit on {}: {e}", path.display()))?;
    Ok(())
}

#[cfg(not(unix))]
pub fn ensure_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

pub fn find_in_path(binary_name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    find_in_path_var(binary_name, &path_var)
}

fn find_in_path_var(binary_name: &str, path_var: &std::ffi::OsStr) -> Option<PathBuf> {
    for dir in env::split_paths(path_var) {
        let candidate = dir.join(binary_name);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn find_js_runtimes_in_dirs(
    user_bin: &Path,
    search_dirs: &[PathBuf],
) -> Vec<(String, PathBuf)> {
    let candidates: &[(&str, &str)] = if cfg!(target_os = "windows") {
        &[
            ("deno", "deno.exe"),
            ("node", "node.exe"),
            ("bun", "bun.exe"),
            ("quickjs", "qjs.exe"),
        ]
    } else {
        &[
            ("deno", "deno"),
            ("node", "node"),
            ("bun", "bun"),
            ("quickjs", "qjs"),
        ]
    };

    let mut found = Vec::new();
    for &(runtime, exe_name) in candidates {
        let managed = user_bin.join(exe_name);
        if is_executable_file(&managed) {
            found.push((runtime.to_string(), managed));
            continue;
        }
        for dir in search_dirs {
            let candidate = dir.join(exe_name);
            if is_executable_file(&candidate) {
                found.push((runtime.to_string(), candidate));
                break;
            }
        }
    }
    found
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn find_js_runtimes_in(
    user_bin: &Path,
    path_var: Option<&std::ffi::OsStr>,
) -> Vec<(String, PathBuf)> {
    let dirs: Vec<PathBuf> = path_var
        .map(env::split_paths)
        .into_iter()
        .flatten()
        .collect();
    find_js_runtimes_in_dirs(user_bin, &dirs)
}

pub fn find_js_runtimes_with_dirs(
    user_bin: &Path,
    exe_dir: Option<&Path>,
    cwd: Option<&Path>,
    path_var: Option<&std::ffi::OsStr>,
    extra_dirs: &[PathBuf],
) -> Vec<(String, PathBuf)> {
    let mut search_dirs: Vec<PathBuf> = Vec::new();
    let mut push_unique = |dir: PathBuf| {
        if !search_dirs.iter().any(|p| p == &dir) {
            search_dirs.push(dir);
        }
    };

    if let Some(d) = exe_dir {
        push_unique(d.to_path_buf());
    }
    if let Some(d) = cwd {
        push_unique(d.to_path_buf());
    }
    if let Some(pv) = path_var {
        for d in env::split_paths(pv) {
            push_unique(d);
        }
    }
    for d in extra_dirs {
        push_unique(d.clone());
    }

    find_js_runtimes_in_dirs(user_bin, &search_dirs)
}

pub fn find_js_runtimes() -> Vec<(String, PathBuf)> {
    let mut extra_dirs = Vec::new();
    let home = home_dir();
    extra_dirs.push(home.join(".deno").join("bin"));
    extra_dirs.push(home.join(".bun").join("bin"));
    extra_dirs.push(home.join(".cargo").join("bin"));
    #[cfg(target_os = "windows")]
    {
        extra_dirs.push(home.join("scoop").join("shims"));
        if let Some(pf) = env::var_os("ProgramFiles") {
            extra_dirs.push(PathBuf::from(pf).join("nodejs"));
        }
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            let local_pb = PathBuf::from(local);
            extra_dirs.push(local_pb.join("Programs").join("nodejs"));
            extra_dirs.push(local_pb.join("Microsoft").join("WinGet").join("Links"));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        extra_dirs.push(home.join(".local").join("bin"));
        extra_dirs.push(PathBuf::from("/usr/local/bin"));
        extra_dirs.push(PathBuf::from("/opt/homebrew/bin"));
    }

    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let cwd = env::current_dir().ok();
    let path_var = env::var_os("PATH");
    find_js_runtimes_with_dirs(
        &user_bin_dir(),
        exe_dir.as_deref(),
        cwd.as_deref(),
        path_var.as_deref(),
        &extra_dirs,
    )
}

fn find_binary_with_custom(
    custom_path: Option<&str>,
    bin_name: &str,
    user_bin: &Path,
    allow_custom_file_direct: bool,
) -> Option<PathBuf> {
    // 1. Custom path (file or directory)
    if let Some(custom) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if allow_custom_file_direct && is_executable_file(&p) {
            return Some(p);
        }
        if p.is_dir() {
            let candidate = p.join(bin_name);
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        } else if let Some(parent) = p.parent() {
            // If user pointed custom_ffmpeg_path to ffmpeg.exe, find ffprobe.exe beside it
            let sibling = parent.join(bin_name);
            if is_executable_file(&sibling) {
                return Some(sibling);
            }
        }
    }

    // 2. Managed user bin dir (~/.yt-mpeg-gui/bin/)
    let managed = user_bin.join(bin_name);
    if is_executable_file(&managed) {
        return Some(managed);
    }

    // 3. Alongside current executable
    if let Ok(exe) = env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let beside_exe = exe_dir.join(bin_name);
            if is_executable_file(&beside_exe) {
                return Some(beside_exe);
            }
        }
    }

    // 4. Current working directory
    if let Ok(cwd) = env::current_dir() {
        let in_cwd = cwd.join(bin_name);
        if is_executable_file(&in_cwd) {
            return Some(in_cwd);
        }
    }

    // 5. System PATH
    find_in_path(bin_name)
}

pub fn find_ffmpeg_binary_in(custom_path: Option<&str>, user_bin: &Path) -> Option<PathBuf> {
    find_binary_with_custom(custom_path, ffmpeg_exe_name(), user_bin, true)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn find_ffprobe_binary_in(custom_path: Option<&str>, user_bin: &Path) -> Option<PathBuf> {
    find_binary_with_custom(custom_path, ffprobe_exe_name(), user_bin, false)
}

pub fn find_ytdlp_binary_in(user_bin: &Path) -> Option<PathBuf> {
    find_binary_with_custom(None, ytdlp_exe_name(), user_bin, false)
}

pub fn find_ffmpeg_binary(custom_path: Option<&str>) -> Option<PathBuf> {
    find_ffmpeg_binary_in(custom_path, &user_bin_dir())
}

#[allow(dead_code)]
pub fn find_ffprobe_binary(custom_path: Option<&str>) -> Option<PathBuf> {
    find_ffprobe_binary_in(custom_path, &user_bin_dir())
}

pub fn find_ytdlp_binary() -> Option<PathBuf> {
    find_ytdlp_binary_in(&user_bin_dir())
}

pub fn hide_console_window(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cmd;
    }
}

pub fn query_ytdlp_version(path: &Path) -> Result<String, String> {
    let mut cmd = Command::new(path);
    cmd.arg("--version");
    hide_console_window(&mut cmd);
    let output = cmd
        .output()
        .map_err(|e| format!("Failed to run {}: {e}", path.display()))?;
    if !output.status.success() {
        return Err(format!("yt-dlp --version exited with {}", output.status));
    }
    let ver = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if ver.is_empty() {
        Err("Empty version output from yt-dlp".to_string())
    } else {
        Ok(ver)
    }
}

pub fn query_ffmpeg_version(path: &Path) -> Result<String, String> {
    let mut cmd = Command::new(path);
    cmd.arg("-version");
    hide_console_window(&mut cmd);
    let output = cmd
        .output()
        .map_err(|e| format!("Failed to run {}: {e}", path.display()))?;
    if !output.status.success() {
        return Err(format!("ffmpeg -version exited with {}", output.status));
    }
    let first_line = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if first_line.is_empty() {
        Err("Empty version output from ffmpeg".to_string())
    } else {
        Ok(first_line)
    }
}

pub fn parse_ffmpeg_short_version(first_line: &str) -> String {
    // e.g., "ffmpeg version N-118200-g... Copyright ..." or "ffmpeg version 7.1 ..."
    let parts: Vec<&str> = first_line.split_whitespace().collect();
    if parts.len() >= 3 && parts[0].eq_ignore_ascii_case("ffmpeg") && parts[1] == "version" {
        parts[2].to_string()
    } else if !first_line.is_empty() {
        first_line.to_string()
    } else {
        "Installed".to_string()
    }
}

pub fn open_path_in_os(path: &Path) -> Result<(), String> {
    open::that(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))
}

pub fn show_in_file_manager(path: &Path) -> Result<(), String> {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            if parent.is_dir() {
                return open_path_in_os(parent);
            }
        }
        return Err(format!("Path does not exist: {}", path.display()));
    }

    #[cfg(target_os = "windows")]
    {
        if path.is_file() {
            let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let arg = format!(
                "/select,{}",
                abs.to_string_lossy().trim_start_matches(r"\\?\")
            );
            Command::new("explorer")
                .arg(arg)
                .spawn()
                .map_err(|e| format!("Failed to launch explorer: {e}"))?;
            return Ok(());
        }
    }

    let target = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent().unwrap_or(path).to_path_buf()
    };
    open_path_in_os(&target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ffmpeg_version_extracts_build_token() {
        let line = "ffmpeg version N-118456-g1234567890-20260820 Copyright (c) 2000-2026";
        assert_eq!(
            parse_ffmpeg_short_version(line),
            "N-118456-g1234567890-20260820"
        );
        assert_eq!(
            parse_ffmpeg_short_version("ffmpeg version 7.1.1-essentials"),
            "7.1.1-essentials"
        );
    }

    #[test]
    fn custom_ffmpeg_path_takes_precedence_over_managed_bin() {
        let base = std::env::temp_dir().join(format!("yt_mpeg_paths_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let custom_dir = base.join("custom");
        let bin_dir = base.join("bin");
        std::fs::create_dir_all(&custom_dir).unwrap();
        std::fs::create_dir_all(&bin_dir).unwrap();

        let custom_ff = custom_dir.join(ffmpeg_exe_name());
        let custom_fp = custom_dir.join(ffprobe_exe_name());
        let managed_ff = bin_dir.join(ffmpeg_exe_name());
        std::fs::write(&custom_ff, b"dummy").unwrap();
        std::fs::write(&custom_fp, b"dummy").unwrap();
        std::fs::write(&managed_ff, b"dummy").unwrap();
        let _ = ensure_executable(&custom_ff);
        let _ = ensure_executable(&custom_fp);
        let _ = ensure_executable(&managed_ff);

        let found = find_ffmpeg_binary_in(Some(custom_ff.to_str().unwrap()), &bin_dir);
        assert_eq!(found, Some(custom_ff.clone()));

        let found_probe = find_ffprobe_binary_in(Some(custom_ff.to_str().unwrap()), &bin_dir);
        assert_eq!(found_probe, Some(custom_fp));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn find_js_runtimes_detects_node_and_deno_from_bin_and_path() {
        let base = std::env::temp_dir().join(format!("yt_mpeg_jsrt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let bin_dir = base.join("bin");
        let path_dir = base.join("path");
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::create_dir_all(&path_dir).unwrap();

        let deno_name = if cfg!(target_os = "windows") {
            "deno.exe"
        } else {
            "deno"
        };
        let node_name = if cfg!(target_os = "windows") {
            "node.exe"
        } else {
            "node"
        };
        let deno_path = bin_dir.join(deno_name);
        let node_path = path_dir.join(node_name);
        std::fs::write(&deno_path, b"dummy").unwrap();
        std::fs::write(&node_path, b"dummy").unwrap();
        let _ = ensure_executable(&deno_path);
        let _ = ensure_executable(&node_path);

        let path_os = std::env::join_paths([&path_dir]).unwrap();
        let detected = find_js_runtimes_in(&bin_dir, Some(path_os.as_os_str()));
        assert_eq!(detected.len(), 2);
        assert_eq!(detected[0], ("deno".to_string(), deno_path));
        assert_eq!(detected[1], ("node".to_string(), node_path));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn find_js_runtimes_prefers_exe_dir_and_cwd_over_path_and_fallback() {
        let base = std::env::temp_dir().join(format!("yt_mpeg_jsrt_dirs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let bin_dir = base.join("bin");
        let exe_dir = base.join("exe");
        let cwd_dir = base.join("cwd");
        let path_dir = base.join("path");
        let extra_dir = base.join("extra");
        for d in [&bin_dir, &exe_dir, &cwd_dir, &path_dir, &extra_dir] {
            std::fs::create_dir_all(d).unwrap();
        }

        let deno_name = if cfg!(target_os = "windows") {
            "deno.exe"
        } else {
            "deno"
        };
        let node_name = if cfg!(target_os = "windows") {
            "node.exe"
        } else {
            "node"
        };
        let bun_name = if cfg!(target_os = "windows") {
            "bun.exe"
        } else {
            "bun"
        };

        let exe_deno = exe_dir.join(deno_name);
        let path_deno = path_dir.join(deno_name);
        let cwd_node = cwd_dir.join(node_name);
        let extra_bun = extra_dir.join(bun_name);
        for p in [&exe_deno, &path_deno, &cwd_node, &extra_bun] {
            std::fs::write(p, b"dummy").unwrap();
            let _ = ensure_executable(p);
        }

        let path_os = std::env::join_paths([&path_dir]).unwrap();
        let detected = find_js_runtimes_with_dirs(
            &bin_dir,
            Some(&exe_dir),
            Some(&cwd_dir),
            Some(path_os.as_os_str()),
            &[extra_dir],
        );
        assert_eq!(
            detected,
            vec![
                ("deno".to_string(), exe_deno),
                ("node".to_string(), cwd_node),
                ("bun".to_string(), extra_bun),
            ]
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn find_js_runtimes_handles_path_separator_inside_directory_name() {
        let sep_char = if cfg!(target_os = "windows") {
            ";"
        } else {
            ":"
        };
        let base = std::env::temp_dir().join(format!("yt_mpeg_jsrt_sep_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let bin_dir = base.join("bin");
        let exe_dir = base.join(format!("portable{sep_char}tools"));
        let extra_dir = base.join("extra");
        for d in [&bin_dir, &exe_dir, &extra_dir] {
            std::fs::create_dir_all(d).unwrap();
        }

        let deno_name = if cfg!(target_os = "windows") {
            "deno.exe"
        } else {
            "deno"
        };
        let node_name = if cfg!(target_os = "windows") {
            "node.exe"
        } else {
            "node"
        };
        let exe_deno = exe_dir.join(deno_name);
        let extra_node = extra_dir.join(node_name);
        for p in [&exe_deno, &extra_node] {
            std::fs::write(p, b"dummy").unwrap();
            let _ = ensure_executable(p);
        }

        let detected =
            find_js_runtimes_with_dirs(&bin_dir, Some(&exe_dir), None, None, &[extra_dir]);
        assert_eq!(
            detected,
            vec![
                ("deno".to_string(), exe_deno),
                ("node".to_string(), extra_node),
            ]
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
