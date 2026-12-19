//! Locating `yt-dlp` and `ffmpeg` (next to the app, in PATH, or via env vars)
//! and a few OS integration helpers.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug)]
pub struct ToolInfo {
    /// Display name, e.g. `yt-dlp` or `FFmpeg`.
    pub name: &'static str,
    pub path: PathBuf,
    pub version: Option<String>,
    /// Human readable description of where the binary was found.
    pub origin: String,
}

pub const ENV_YTDLP: &str = "YTDLP_GUI_YTDLP";
pub const ENV_FFMPEG: &str = "YTDLP_GUI_FFMPEG";

/// Directory containing the running executable (falls back to the cwd).
pub fn exe_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// Run a command without flashing a console window on Windows.
pub fn hidden_command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn locate_ytdlp() -> Option<ToolInfo> {
    locate("yt-dlp", "yt-dlp", ENV_YTDLP)
}

pub fn locate_ffmpeg() -> Option<ToolInfo> {
    locate("ffmpeg", "FFmpeg", ENV_FFMPEG)
}

fn locate(stem: &str, display: &'static str, env_var: &str) -> Option<ToolInfo> {
    let exe_name = if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    };

    // 1. Explicit override through environment variable.
    if let Some(raw) = env::var_os(env_var) {
        let path = PathBuf::from(raw);
        if path.is_file() {
            if let Some(info) = probe(display, path, &format!("env {env_var}")) {
                return Some(info);
            }
        }
    }

    // 2. Next to the application: same folder, common sub-folders, and one
    //    level of nested folders (covers extracted ffmpeg builds like
    //    `ffmpeg-*-essentials_build/bin/ffmpeg.exe`).
    let dir = exe_dir();
    let mut candidates: Vec<PathBuf> = vec![
        dir.join(&exe_name),
        dir.join("bin").join(&exe_name),
        dir.join("tools").join(&exe_name),
        dir.join("tools").join("bin").join(&exe_name),
    ];
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let mut subdirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort();
        for sub in subdirs {
            candidates.push(sub.join(&exe_name));
            candidates.push(sub.join("bin").join(&exe_name));
            candidates.push(sub.join("tools").join(&exe_name));
        }
    }
    for candidate in candidates {
        if candidate.is_file() {
            if let Some(info) = probe(display, candidate, "app folder") {
                return Some(info);
            }
        }
    }

    // 3. System PATH.
    if let Some(path) = which(&exe_name) {
        if let Some(info) = probe(display, path, "PATH") {
            return Some(info);
        }
    }

    None
}

fn probe(display: &'static str, path: PathBuf, origin: &str) -> Option<ToolInfo> {
    let version = if display == "FFmpeg" {
        ffmpeg_version(&path)
    } else {
        ytdlp_version(&path)
    }?;
    Some(ToolInfo {
        name: display,
        path,
        version: Some(version),
        origin: origin.to_string(),
    })
}

fn ytdlp_version(path: &Path) -> Option<String> {
    let output = hidden_command(path)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .next()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
}

fn ffmpeg_version(path: &Path) -> Option<String> {
    let output = hidden_command(path)
        .arg("-version")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let first = text.lines().next()?.trim();
    let token = first
        .strip_prefix("ffmpeg version ")
        .or_else(|| first.strip_prefix("avconv version "))
        .unwrap_or(first)
        .split_whitespace()
        .next()
        .unwrap_or("unknown");
    Some(token.to_string())
}

fn which(program: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    for dir in env::split_paths(&paths) {
        let dir = dir.to_string_lossy();
        let dir = dir.trim().trim_matches('"');
        if dir.is_empty() {
            continue;
        }
        let candidate = Path::new(dir).join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Folder that should be passed to yt-dlp's `--ffmpeg-location`.
pub fn ffmpeg_dir(info: &ToolInfo) -> Option<PathBuf> {
    info.path.parent().map(|p| p.to_path_buf())
}

/// Default destination: the user's Downloads folder when available.
pub fn default_download_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(profile) = env::var_os("USERPROFILE") {
        let p = PathBuf::from(profile).join("Downloads");
        if p.is_dir() {
            return p;
        }
    }
    if let Some(home) = env::var_os("HOME") {
        let home = PathBuf::from(home);
        let downloads = home.join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
        return home;
    }
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn fallback_dir(path: &Path) -> PathBuf {
    if path.is_dir() {
        path.to_path_buf()
    } else if let Some(parent) = path.parent() {
        if parent.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            parent.to_path_buf()
        }
    } else {
        PathBuf::from(".")
    }
}

/// Open a folder in the system file manager.
pub fn open_folder(path: &Path) {
    let dir = fallback_dir(path);
    #[cfg(windows)]
    {
        let _ = Command::new("explorer").arg(&dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&dir).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(&dir).spawn();
    }
}

/// Reveal a file in the system file manager (selecting it when possible).
pub fn reveal_in_folder(path: &Path) {
    if !path.exists() {
        open_folder(path);
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("explorer");
        cmd.raw_arg(format!("/select,\"{}\"", path.display()));
        if cmd.spawn().is_err() {
            open_folder(path);
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg("-R").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        open_folder(path);
    }
}
