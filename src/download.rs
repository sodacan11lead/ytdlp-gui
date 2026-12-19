//! Background workers: download process streaming and metadata fetching.

use crate::model::{parse_progress, Progress};
use crate::tools::hidden_command;
use eframe::egui;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub enum WorkerEvent {
    /// A non-progress output line (stdout or stderr).
    Line(String),
    /// Parsed progress update.
    Progress(Progress),
    /// Process terminated.
    Finished { success: bool, code: Option<i32> },
}

/// Handle to a running yt-dlp job. Dropping it does not kill the process.
pub struct DownloadHandle {
    pub rx: Receiver<WorkerEvent>,
    pid: u32,
    child: Arc<Mutex<Child>>,
}

impl DownloadHandle {
    /// Stop the job and any child processes (ffmpeg).
    pub fn cancel(&self) {
        #[cfg(windows)]
        {
            let _ = hidden_command(Path::new("taskkill"))
                .args(["/PID", &self.pid.to_string(), "/T", "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }
}

/// Spawn yt-dlp with the given arguments and stream its output as events.
pub fn spawn_download(
    program: &Path,
    args: Vec<String>,
    ctx: egui::Context,
) -> Result<DownloadHandle, String> {
    let mut cmd = hidden_command(program);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start yt-dlp: {e}"))?;

    let pid = child.id();
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Could not capture yt-dlp output".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Could not capture yt-dlp errors".to_string())?;

    let (tx, rx) = channel();
    let child = Arc::new(Mutex::new(child));

    let tx_out = tx.clone();
    let ctx_out = ctx.clone();
    let t_out = thread::spawn(move || pump(stdout, tx_out, ctx_out, true));

    let tx_err = tx.clone();
    let ctx_err = ctx.clone();
    let t_err = thread::spawn(move || pump(stderr, tx_err, ctx_err, false));

    let tx_done = tx.clone();
    let ctx_done = ctx;
    let child_wait = child.clone();
    thread::spawn(move || {
        let _ = t_out.join();
        let _ = t_err.join();
        let status = child_wait
            .lock()
            .ok()
            .and_then(|mut c| c.wait().ok());
        let (success, code) = match status {
            Some(s) => (s.success(), s.code()),
            None => (false, None),
        };
        let _ = tx_done.send(WorkerEvent::Finished { success, code });
        ctx_done.request_repaint();
    });

    Ok(DownloadHandle { rx, pid, child })
}

fn pump<R: Read>(reader: R, tx: Sender<WorkerEvent>, ctx: egui::Context, parse_progress_lines: bool) {
    let mut reader = BufReader::new(reader);
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) => break,
            Ok(_) => {
                while matches!(buf.last(), Some(b'\n') | Some(b'\r')) {
                    buf.pop();
                }
                let line = String::from_utf8_lossy(&buf).into_owned();
                if parse_progress_lines {
                    if let Some(progress) = parse_progress(&line) {
                        if tx.send(WorkerEvent::Progress(progress)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                        continue;
                    }
                }
                if tx.send(WorkerEvent::Line(line)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
            Err(_) => break,
        }
    }
}

// ------------------------------------------------------------------ metadata

#[derive(Debug, Clone, Default)]
pub struct MediaInfo {
    pub title: String,
    pub channel: Option<String>,
    pub duration: Option<f64>,
    pub view_count: Option<u64>,
}

#[derive(serde::Deserialize)]
struct RawInfo {
    title: Option<String>,
    uploader: Option<String>,
    channel: Option<String>,
    duration: Option<f64>,
    view_count: Option<u64>,
}

fn parse_info(json: &str) -> Option<MediaInfo> {
    let raw: RawInfo = serde_json::from_str(json).ok()?;
    Some(MediaInfo {
        title: raw.title.unwrap_or_else(|| "Untitled".to_string()),
        channel: raw.channel.or(raw.uploader),
        duration: raw.duration,
        view_count: raw.view_count,
    })
}

fn clean_error(line: &str) -> String {
    let trimmed = line.trim();
    trimmed
        .strip_prefix("ERROR:")
        .map(str::trim)
        .unwrap_or(trimmed)
        .to_string()
}

/// Fetch metadata with `yt-dlp -J` on a background thread.
pub fn spawn_info(
    program: &Path,
    url: &str,
    ctx: egui::Context,
) -> Receiver<Result<MediaInfo, String>> {
    let (tx, rx) = channel();
    let program = program.to_path_buf();
    let url = url.to_string();
    thread::spawn(move || {
        let output = hidden_command(&program)
            .arg("-J")
            .arg("--no-playlist")
            .arg("--no-warnings")
            .arg("--ignore-config")
            .arg(&url)
            .stdin(Stdio::null())
            .output();
        let result = match output {
            Ok(o) if o.status.success() => {
                let stdout = String::from_utf8_lossy(&o.stdout);
                parse_info(&stdout).ok_or_else(|| "Unexpected response from yt-dlp".to_string())
            }
            Ok(o) => {
                let stderr = String::from_utf8_lossy(&o.stderr);
                let msg = stderr
                    .lines()
                    .rev()
                    .find(|l| l.contains("ERROR"))
                    .or_else(|| stderr.lines().last())
                    .unwrap_or("yt-dlp could not read that URL");
                Err(clean_error(msg))
            }
            Err(e) => Err(format!("Could not start yt-dlp: {e}")),
        };
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_metadata_json() {
        let json = r#"{"title":"My Video","channel":"Chan","duration":120.5,"view_count":1500000}"#;
        let info = parse_info(json).unwrap();
        assert_eq!(info.title, "My Video");
        assert_eq!(info.channel.as_deref(), Some("Chan"));
        assert_eq!(info.duration, Some(120.5));
        assert_eq!(info.view_count, Some(1_500_000));
        assert!(parse_info("not json").is_none());
    }

    #[test]
    fn cleans_error_prefix() {
        assert_eq!(clean_error("ERROR: [youtube] nope"), "[youtube] nope");
        assert_eq!(clean_error("  plain  "), "plain");
    }
}
