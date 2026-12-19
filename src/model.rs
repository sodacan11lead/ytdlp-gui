//! Domain model: user choices, time parsing and yt-dlp argument construction.
//! This module is UI-independent so it can be unit-tested without a display.

use std::path::PathBuf;

/// Marker emitted by yt-dlp through `--progress-template`.
pub const PROGRESS_PREFIX: &str = "__YTDLP_GUI_PROGRESS__";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Audio,
    Video,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AudioFormat {
    Mp3,
    M4a,
    Opus,
    Flac,
    Wav,
}

impl AudioFormat {
    pub const ALL: [AudioFormat; 5] = [
        AudioFormat::Mp3,
        AudioFormat::M4a,
        AudioFormat::Opus,
        AudioFormat::Flac,
        AudioFormat::Wav,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "MP3",
            AudioFormat::M4a => "M4A",
            AudioFormat::Opus => "OPUS",
            AudioFormat::Flac => "FLAC",
            AudioFormat::Wav => "WAV",
        }
    }

    /// Name understood by `yt-dlp --audio-format`.
    pub fn ytdlp_name(self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "mp3",
            AudioFormat::M4a => "m4a",
            AudioFormat::Opus => "opus",
            AudioFormat::Flac => "flac",
            AudioFormat::Wav => "wav",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VideoContainer {
    Mp4,
    Mkv,
}

impl VideoContainer {
    pub const ALL: [VideoContainer; 2] = [VideoContainer::Mp4, VideoContainer::Mkv];

    pub fn label(self) -> &'static str {
        match self {
            VideoContainer::Mp4 => "MP4",
            VideoContainer::Mkv => "MKV",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            VideoContainer::Mp4 => "mp4",
            VideoContainer::Mkv => "mkv",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolution {
    Best,
    P2160,
    P1440,
    P1080,
    P720,
    P480,
    P360,
}

impl Resolution {
    pub const ALL: [Resolution; 7] = [
        Resolution::Best,
        Resolution::P2160,
        Resolution::P1440,
        Resolution::P1080,
        Resolution::P720,
        Resolution::P480,
        Resolution::P360,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Resolution::Best => "Best available",
            Resolution::P2160 => "2160p (4K)",
            Resolution::P1440 => "1440p (2K)",
            Resolution::P1080 => "1080p (Full HD)",
            Resolution::P720 => "720p (HD)",
            Resolution::P480 => "480p",
            Resolution::P360 => "360p",
        }
    }

    pub fn max_height(self) -> Option<u32> {
        match self {
            Resolution::Best => None,
            Resolution::P2160 => Some(2160),
            Resolution::P1440 => Some(1440),
            Resolution::P1080 => Some(1080),
            Resolution::P720 => Some(720),
            Resolution::P480 => Some(480),
            Resolution::P360 => Some(360),
        }
    }
}

/// Parsed progress update for one download step.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub percent: f32,
    pub speed: Option<String>,
    pub eta: Option<String>,
    pub downloaded: Option<String>,
    pub total: Option<String>,
}

/// Everything needed to build a yt-dlp invocation.
#[derive(Clone, Debug)]
pub struct DownloadRequest {
    pub url: String,
    pub mode: Mode,
    pub audio_format: AudioFormat,
    pub audio_quality_kbps: u16,
    pub video_container: VideoContainer,
    pub resolution: Resolution,
    pub embed_metadata: bool,
    pub embed_thumbnail: bool,
    pub write_subs: bool,
    pub allow_playlist: bool,
    /// Optional clip range in seconds `(start, end)`.
    pub clip: Option<(f64, f64)>,
    pub output_dir: PathBuf,
    pub output_template: String,
    /// Folder that contains `ffmpeg`, passed to yt-dlp as `--ffmpeg-location`.
    pub ffmpeg_dir: Option<PathBuf>,
}

impl DownloadRequest {
    /// yt-dlp format selector for the chosen container/resolution.
    pub fn video_selector(&self) -> String {
        let cap = match self.resolution.max_height() {
            Some(h) => format!("[height<=?{h}]"),
            None => String::new(),
        };
        match self.video_container {
            VideoContainer::Mp4 => format!(
                "bv*[ext=mp4][vcodec^=avc1]{cap}+ba[ext=m4a]/bv*[ext=mp4]{cap}+ba[ext=m4a]/bv*{cap}+ba/b{cap}/b"
            ),
            VideoContainer::Mkv => format!("bv*{cap}+ba/b{cap}/b"),
        }
    }

    /// Build the full argument list (without the program name).
    pub fn to_args(&self) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();

        for flag in ["--newline", "--no-color", "--progress", "--ignore-config"] {
            args.push(flag.to_string());
        }

        if let Some(dir) = &self.ffmpeg_dir {
            args.push("--ffmpeg-location".to_string());
            args.push(dir.to_string_lossy().into_owned());
        }

        if !self.allow_playlist {
            args.push("--no-playlist".to_string());
        }

        args.push("--progress-template".to_string());
        args.push(format!(
            "download:{PROGRESS_PREFIX}%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(progress._downloaded_bytes_str)s|%(progress._total_bytes_str)s|%(progress._total_bytes_estimate_str)s"
        ));

        args.push("--paths".to_string());
        args.push(self.output_dir.to_string_lossy().into_owned());
        args.push("--output".to_string());
        args.push(self.output_template.clone());

        if let Some((start, end)) = self.clip {
            args.push("--download-sections".to_string());
            args.push(format!("*{start:.3}-{end:.3}"));
            args.push("--force-keyframes-at-cuts".to_string());
        }

        match self.mode {
            Mode::Audio => {
                args.push("-f".to_string());
                args.push("ba/b".to_string());
                args.push("-x".to_string());
                args.push("--audio-format".to_string());
                args.push(self.audio_format.ytdlp_name().to_string());
                if self.audio_format == AudioFormat::Mp3 {
                    args.push("--audio-quality".to_string());
                    args.push(format!("{}K", self.audio_quality_kbps));
                }
                if self.embed_metadata {
                    args.push("--embed-metadata".to_string());
                }
                if self.embed_thumbnail && self.audio_format != AudioFormat::Wav {
                    args.push("--embed-thumbnail".to_string());
                }
            }
            Mode::Video => {
                args.push("-f".to_string());
                args.push(self.video_selector());
                args.push("--merge-output-format".to_string());
                args.push(self.video_container.ext().to_string());
                if self.embed_metadata {
                    args.push("--embed-metadata".to_string());
                }
                if self.embed_thumbnail {
                    args.push("--embed-thumbnail".to_string());
                }
                if self.write_subs {
                    args.push("--write-subs".to_string());
                    args.push("--embed-subs".to_string());
                    args.push("--sub-langs".to_string());
                    args.push("en.*,es.*".to_string());
                }
            }
        }

        args.push(self.url.clone());
        args
    }
}

/// Parse a timestamp into seconds.
///
/// Accepted forms: `SS`, `MM:SS`, `HH:MM:SS` (decimals allowed in seconds,
/// and also in the last component). Examples: `95`, `16:30`, `1:02:03.5`.
pub fn parse_time(input: &str) -> Result<f64, String> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err("empty value".to_string());
    }
    let normalized = raw.replace(',', ".");
    let parts: Vec<&str> = normalized.split(':').collect();
    if parts.len() > 3 {
        return Err("too many ':' separators".to_string());
    }
    let mut total = 0.0_f64;
    let count = parts.len();
    for (i, part) in parts.iter().enumerate() {
        let token = part.trim();
        if token.is_empty() {
            return Err("missing number".to_string());
        }
        let value: f64 = token
            .parse()
            .map_err(|_| format!("'{token}' is not a valid number"))?;
        if !value.is_finite() || value < 0.0 {
            return Err("values must be positive".to_string());
        }
        let is_last = i + 1 == count;
        if !is_last {
            if value.fract() != 0.0 {
                return Err("hours and minutes must be whole numbers".to_string());
            }
            if i > 0 && value >= 60.0 {
                return Err("minutes must be below 60".to_string());
            }
        } else if count > 1 && value >= 60.0 {
            return Err("seconds must be below 60".to_string());
        }
        let multiplier = 60_f64.powi((count - 1 - i) as i32);
        total += value * multiplier;
    }
    if total > 359_999.0 {
        return Err("timestamp is too large".to_string());
    }
    Ok(total)
}

/// Validate the two clip fields. Returns the range in seconds when valid.
pub fn validate_clip(start: &str, end: &str) -> Result<(f64, f64), String> {
    if start.trim().is_empty() || end.trim().is_empty() {
        return Err("Enter start and end times".to_string());
    }
    let s = parse_time(start).map_err(|e| format!("Start: {e}"))?;
    let e = parse_time(end).map_err(|e| format!("End: {e}"))?;
    if e <= s {
        return Err("End must be after start".to_string());
    }
    Ok((s, e))
}

/// `1:02:03` style formatting (hours omitted when zero).
pub fn format_timestamp(total_secs: f64) -> String {
    let total = total_secs.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Parse a progress-template line. Returns `None` for any other line.
pub fn parse_progress(line: &str) -> Option<Progress> {
    let rest = line.strip_prefix(PROGRESS_PREFIX)?;
    let parts: Vec<&str> = rest.split('|').collect();
    if parts.len() < 6 {
        return None;
    }
    let clean = |v: &str| -> Option<String> {
        let t = v.trim();
        let lower = t.to_ascii_lowercase();
        if t.is_empty()
            || t == "NA"
            || t == "N/A"
            || t == "None"
            || lower.starts_with("unknown")
        {
            None
        } else {
            Some(t.to_string())
        }
    };
    let percent = parts[0].trim().trim_end_matches('%').trim().parse::<f32>().ok()?;
    let speed = clean(parts[1]);
    let eta = clean(parts[2]);
    let downloaded = clean(parts[3]);
    let total = clean(parts[4]).or_else(|| clean(parts[5]));
    Some(Progress {
        percent: percent.clamp(0.0, 100.0),
        speed,
        eta,
        downloaded,
        total,
    })
}

/// Estimate of a duration string like `1.2M` or plain numbers, for UI only.
pub fn format_duration_short(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    if total >= 3600 {
        format!("{}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
    } else {
        format!("{}:{:02}", total / 60, total % 60)
    }
}

/// Compact view/like counts: 1234 -> `1.2K`, 1500000 -> `1.5M`.
pub fn format_count(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_request() -> DownloadRequest {
        DownloadRequest {
            url: "https://www.youtube.com/watch?v=example".to_string(),
            mode: Mode::Audio,
            audio_format: AudioFormat::Mp3,
            audio_quality_kbps: 320,
            video_container: VideoContainer::Mp4,
            resolution: Resolution::P1080,
            embed_metadata: true,
            embed_thumbnail: false,
            write_subs: false,
            allow_playlist: false,
            clip: Some((990.0, 1086.0)),
            output_dir: PathBuf::from("out"),
            output_template: "%(title)s [%(id)s].%(ext)s".to_string(),
            ffmpeg_dir: Some(PathBuf::from("bin")),
        }
    }

    #[test]
    fn parses_timestamps() {
        assert_eq!(parse_time("95").unwrap(), 95.0);
        assert_eq!(parse_time("16:30").unwrap(), 990.0);
        assert_eq!(parse_time("1:02:03").unwrap(), 3723.0);
        assert_eq!(parse_time(" 0:01:36.5 ").unwrap(), 96.5);
        assert_eq!(parse_time("0,5").unwrap(), 0.5);
        assert_eq!(parse_time("90:00").unwrap(), 5400.0);
    }

    #[test]
    fn rejects_bad_timestamps() {
        assert!(parse_time("").is_err());
        assert!(parse_time("abc").is_err());
        assert!(parse_time("1:75").is_err());
        assert!(parse_time("1:2:75").is_err());
        assert!(parse_time("1:2:3:4").is_err());
        assert!(parse_time("-5").is_err());
        assert!(parse_time("1.5:00").is_err());
    }

    #[test]
    fn validates_clip_ranges() {
        assert_eq!(validate_clip("16:30", "18:06").unwrap(), (990.0, 1086.0));
        assert!(validate_clip("18:06", "18:06").is_err());
        assert!(validate_clip("20:00", "10:00").is_err());
        assert!(validate_clip("", "10:00").is_err());
    }

    #[test]
    fn formats_timestamps() {
        assert_eq!(format_timestamp(96.0), "1:36");
        assert_eq!(format_timestamp(3723.0), "1:02:03");
        assert_eq!(format_timestamp(0.0), "0:00");
    }

    #[test]
    fn audio_args_include_expected_flags() {
        let args = sample_request().to_args();
        let joined = args.join(" ");
        assert!(args.contains(&"--ffmpeg-location".to_string()));
        assert!(joined.contains("-x --audio-format mp3 --audio-quality 320K"));
        assert!(joined.contains("--download-sections *990.000-1086.000"));
        assert!(joined.contains("--force-keyframes-at-cuts"));
        assert!(joined.contains("--embed-metadata"));
        assert!(joined.contains("--no-playlist"));
        assert_eq!(args.last().unwrap(), "https://www.youtube.com/watch?v=example");
    }

    #[test]
    fn video_args_use_selector_and_container() {
        let mut req = sample_request();
        req.mode = Mode::Video;
        req.clip = None;
        req.write_subs = true;
        req.resolution = Resolution::P1080;
        let args = req.to_args();
        let joined = args.join(" ");
        assert!(joined.contains("--merge-output-format mp4"));
        assert!(joined.contains("height<=?1080"));
        assert!(joined.contains("--write-subs --embed-subs"));
        assert!(!joined.contains("--download-sections"));
        assert!(!joined.contains("-x"));
    }

    #[test]
    fn parses_progress_lines() {
        let line = format!("{PROGRESS_PREFIX} 42.5%|1.20MiB/s|00:05|1.20MiB|2.83MiB|NA");
        let p = parse_progress(&line).unwrap();
        assert!((p.percent - 42.5).abs() < 0.01);
        assert_eq!(p.speed.as_deref(), Some("1.20MiB/s"));
        assert_eq!(p.total.as_deref(), Some("2.83MiB"));
        assert!(parse_progress("[download] something").is_none());
        let line = format!("{PROGRESS_PREFIX}  0.0%|Unknown B/s|Unknown|0.00B|NA|1.50MiB");
        let p = parse_progress(&line).unwrap();
        assert!(p.speed.is_none());
        assert_eq!(p.total.as_deref(), Some("1.50MiB"));
    }
}
