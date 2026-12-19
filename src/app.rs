//! Application state and UI.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, Context, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke,
    TextEdit, Ui,
};

use crate::download::{spawn_download, spawn_info, DownloadHandle, MediaInfo, WorkerEvent};
use crate::model::*;
use crate::theme::*;
use crate::tools::{self, ToolInfo};
use crate::widgets;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Running,
    Completed,
    Failed,
    Cancelled,
}

enum InfoState {
    Idle,
    Loading,
    Ready(MediaInfo),
    Error(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogKind {
    Normal,
    Warning,
    Error,
}

struct LogLine {
    text: String,
    kind: LogKind,
}

#[derive(Default)]
struct ProgressView {
    known: bool,
    percent: f32,
    speed: Option<String>,
    eta: Option<String>,
    downloaded: Option<String>,
    total: Option<String>,
}

pub struct App {
    ctx: Context,
    ytdlp: Option<ToolInfo>,
    ffmpeg: Option<ToolInfo>,

    url: String,
    mode: Mode,
    audio_format: AudioFormat,
    audio_quality: u16,
    video_container: VideoContainer,
    resolution: Resolution,
    embed_metadata: bool,
    embed_thumbnail: bool,
    write_subs: bool,
    clip_enabled: bool,
    clip_start: String,
    clip_end: String,
    output_dir: String,
    output_template: String,
    allow_playlist: bool,
    show_advanced: bool,
    show_log: bool,

    info_state: InfoState,
    info_rx: Option<Receiver<Result<MediaInfo, String>>>,

    phase: Phase,
    status_text: String,
    progress: ProgressView,
    log: Vec<LogLine>,
    last_error: Option<String>,
    error_message: Option<String>,
    destination: Option<PathBuf>,
    handle: Option<DownloadHandle>,
    cancel_requested: bool,
    started_at: Option<Instant>,
    finished_elapsed: Option<f32>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        crate::theme::install(&cc.egui_ctx);
        let output_dir = tools::default_download_dir()
            .to_string_lossy()
            .into_owned();
        Self {
            ctx: cc.egui_ctx.clone(),
            ytdlp: tools::locate_ytdlp(),
            ffmpeg: tools::locate_ffmpeg(),
            url: String::new(),
            mode: Mode::Audio,
            audio_format: AudioFormat::Mp3,
            audio_quality: 320,
            video_container: VideoContainer::Mp4,
            resolution: Resolution::P1080,
            embed_metadata: true,
            embed_thumbnail: false,
            write_subs: false,
            clip_enabled: false,
            clip_start: "00:00".to_string(),
            clip_end: "01:00".to_string(),
            output_dir,
            output_template: "%(title)s [%(id)s].%(ext)s".to_string(),
            allow_playlist: false,
            show_advanced: false,
            show_log: true,
            info_state: InfoState::Idle,
            info_rx: None,
            phase: Phase::Idle,
            status_text: "Downloading…".to_string(),
            progress: ProgressView::default(),
            log: Vec::new(),
            last_error: None,
            error_message: None,
            destination: None,
            handle: None,
            cancel_requested: false,
            started_at: None,
            finished_elapsed: None,
        }
    }

    // ------------------------------------------------------------ tools

    fn rescan(&mut self) {
        self.ytdlp = tools::locate_ytdlp();
        self.ffmpeg = tools::locate_ffmpeg();
    }

    // ------------------------------------------------------------ info

    fn start_info(&mut self) {
        if matches!(self.info_state, InfoState::Loading) {
            return;
        }
        let url = self.url.trim().to_string();
        if url.is_empty() {
            self.info_state = InfoState::Error("Paste a video URL first.".to_string());
            return;
        }
        let Some(yt) = self.ytdlp.clone() else {
            self.info_state = InfoState::Error("yt-dlp was not found.".to_string());
            return;
        };
        self.info_state = InfoState::Loading;
        self.info_rx = Some(spawn_info(&yt.path, &url, self.ctx.clone()));
    }

    fn poll_info(&mut self) {
        let Some(rx) = &self.info_rx else { return };
        match rx.try_recv() {
            Ok(result) => {
                self.info_rx = None;
                self.info_state = match result {
                    Ok(info) => InfoState::Ready(info),
                    Err(err) => InfoState::Error(err),
                };
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.info_rx = None;
                if matches!(self.info_state, InfoState::Loading) {
                    self.info_state = InfoState::Error("Info request failed.".to_string());
                }
            }
        }
    }

    // ------------------------------------------------------------ job

    fn start_download(&mut self) {
        if self.phase == Phase::Running {
            return;
        }
        let (Some(yt), Some(ff)) = (self.ytdlp.clone(), self.ffmpeg.clone()) else {
            self.fail_early(
                "yt-dlp and FFmpeg are required. Place them next to ytdlp-gui or in PATH, then press Rescan.",
            );
            return;
        };

        let mut url = self.url.trim().to_string();
        if url.is_empty() {
            self.fail_early("Paste a video URL first.");
            return;
        }
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            if url.starts_with("www.") {
                url = format!("https://{url}");
            } else {
                self.fail_early("Enter a valid URL starting with http:// or https://");
                return;
            }
        }

        let clip = if self.clip_enabled {
            match validate_clip(&self.clip_start, &self.clip_end) {
                Ok(range) => Some(range),
                Err(msg) => {
                    self.fail_early(format!("Clip range: {msg}"));
                    return;
                }
            }
        } else {
            None
        };

        let dir_text = self.output_dir.trim().to_string();
        if dir_text.is_empty() {
            self.fail_early("Choose an output folder.");
            return;
        }
        let dir = PathBuf::from(&dir_text);
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.fail_early(format!("Could not create the output folder: {err}"));
            return;
        }

        let template = if self.output_template.trim().is_empty() {
            "%(title)s [%(id)s].%(ext)s".to_string()
        } else {
            self.output_template.trim().to_string()
        };

        let request = DownloadRequest {
            url,
            mode: self.mode,
            audio_format: self.audio_format,
            audio_quality_kbps: self.audio_quality,
            video_container: self.video_container,
            resolution: self.resolution,
            embed_metadata: self.embed_metadata,
            embed_thumbnail: self.embed_thumbnail,
            write_subs: self.write_subs,
            allow_playlist: self.allow_playlist,
            clip,
            output_dir: dir,
            output_template: template,
            ffmpeg_dir: tools::ffmpeg_dir(&ff),
        };
        let args = request.to_args();

        self.log.clear();
        self.progress = ProgressView::default();
        self.last_error = None;
        self.error_message = None;
        self.destination = None;
        self.cancel_requested = false;
        self.show_log = true;
        self.finished_elapsed = None;
        self.started_at = Some(Instant::now());
        self.status_text = "Starting download…".to_string();

        match spawn_download(&yt.path, args, self.ctx.clone()) {
            Ok(handle) => {
                self.handle = Some(handle);
                self.phase = Phase::Running;
            }
            Err(err) => self.fail_early(err),
        }
    }

    fn fail_early(&mut self, message: impl Into<String>) {
        self.handle = None;
        self.log.clear();
        self.destination = None;
        self.progress = ProgressView::default();
        self.started_at = None;
        self.finished_elapsed = None;
        self.cancel_requested = false;
        self.phase = Phase::Failed;
        self.status_text = "Failed".to_string();
        self.error_message = Some(message.into());
    }

    fn cancel(&mut self) {
        if let Some(handle) = &self.handle {
            handle.cancel();
            self.cancel_requested = true;
            self.status_text = "Cancelling…".to_string();
        }
    }

    fn poll_worker(&mut self) {
        let mut events: Vec<WorkerEvent> = Vec::new();
        if let Some(handle) = &self.handle {
            loop {
                match handle.rx.try_recv() {
                    Ok(event) => events.push(event),
                    Err(_) => break,
                }
            }
        }
        for event in events {
            self.handle_event(event);
        }
    }

    fn handle_event(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::Line(line) => self.handle_line(line),
            WorkerEvent::Progress(p) => {
                self.progress.known = true;
                self.progress.percent = p.percent;
                self.progress.speed = p.speed;
                self.progress.eta = p.eta;
                self.progress.downloaded = p.downloaded;
                self.progress.total = p.total;
                if self.phase == Phase::Running && p.percent > 0.0 {
                    if self.status_text.starts_with("Starting") || self.status_text.starts_with("Extracting")
                        || self.status_text.starts_with("Fetching")
                    {
                        self.status_text = "Downloading…".to_string();
                    }
                }
            }
            WorkerEvent::Finished { success, code } => self.on_finished(success, code),
        }
    }

    fn handle_line(&mut self, line: String) {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("[download] Destination: ") {
            self.destination = Some(PathBuf::from(rest.trim()));
            self.status_text = "Downloading…".to_string();
        } else if let Some(rest) = trimmed.strip_prefix("[ExtractAudio] Destination: ") {
            self.destination = Some(PathBuf::from(rest.trim()));
            self.status_text = "Audio extracted".to_string();
        } else if let Some(rest) = trimmed.strip_prefix("[Merger] Merging formats into ") {
            self.destination = Some(PathBuf::from(rest.trim().trim_matches('"')));
            self.status_text = "Merging audio and video…".to_string();
        } else if let Some(idx) = trimmed.find(" has already been downloaded") {
            let rest = trimmed.strip_prefix("[download] ").unwrap_or(trimmed);
            let path = rest[..idx.min(rest.len())].trim();
            if !path.is_empty() {
                self.destination = Some(PathBuf::from(path));
            }
            self.status_text = "Already downloaded".to_string();
        } else if trimmed.starts_with("[ExtractAudio]") {
            self.status_text = "Converting audio…".to_string();
        } else if trimmed.starts_with("[Merger]") {
            self.status_text = "Merging audio and video…".to_string();
        } else if trimmed.starts_with("[EmbedThumbnail]")
            || trimmed.starts_with("[Metadata]")
            || trimmed.starts_with("[EmbedSubtitle]")
            || trimmed.starts_with("[ModifyChapters]")
        {
            self.status_text = "Embedding metadata…".to_string();
        } else if trimmed.starts_with("[VideoConvertor]") || trimmed.starts_with("[VideoRemuxer]") {
            self.status_text = "Converting video…".to_string();
        } else if trimmed.starts_with("[youtube]") && self.log.is_empty() {
            self.status_text = "Fetching video info…".to_string();
        }

        let kind = if trimmed.contains("ERROR:") {
            LogKind::Error
        } else if trimmed.starts_with("WARNING:") || trimmed.contains("WARNING:") {
            LogKind::Warning
        } else {
            LogKind::Normal
        };
        if kind == LogKind::Error {
            self.last_error = Some(trimmed.to_string());
        }

        self.log.push(LogLine {
            text: line,
            kind,
        });
        if self.log.len() > 1500 {
            let overflow = self.log.len() - 1500;
            self.log.drain(0..overflow);
        }
    }

    fn on_finished(&mut self, success: bool, code: Option<i32>) {
        self.handle = None;
        if let Some(start) = self.started_at {
            self.finished_elapsed = Some(start.elapsed().as_secs_f32());
        }
        if self.cancel_requested {
            self.cancel_requested = false;
            self.phase = Phase::Cancelled;
            self.status_text = "Cancelled".to_string();
            return;
        }
        if success {
            self.phase = Phase::Completed;
            self.status_text = "Completed".to_string();
            self.progress.known = true;
            self.progress.percent = 100.0;
        } else {
            self.phase = Phase::Failed;
            self.status_text = "Failed".to_string();
            self.error_message = Some(self.last_error.clone().unwrap_or_else(|| match code {
                Some(c) => format!("yt-dlp exited with code {c}"),
                None => "yt-dlp was terminated unexpectedly".to_string(),
            }));
        }
    }

    fn elapsed_secs(&self) -> f32 {
        if self.phase == Phase::Running {
            self.started_at
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(0.0)
        } else {
            self.finished_elapsed.unwrap_or(0.0)
        }
    }

    fn footer_caption(&self) -> String {
        match self.phase {
            Phase::Completed => match &self.destination {
                Some(path) => format!("Saved · {}", path.display()),
                None => "Download complete".to_string(),
            },
            Phase::Failed => "Last run failed".to_string(),
            _ => format!("Output · {}", self.output_dir),
        }
    }

    // ------------------------------------------------------------ chrome

    fn header(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("header")
            .frame(
                Frame::NONE
                    .fill(HEADER_BG)
                    .inner_margin(Margin::symmetric(24, 14)),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    widgets::logo(ui, 40.0);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new("ytdlp-gui")
                                .font(font_semibold(20.0))
                                .color(TEXT),
                        );
                        ui.label(
                            RichText::new("yt-dlp + FFmpeg desktop studio")
                                .font(font_medium(12.0))
                                .color(TEXT_MUTED),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::secondary_button(ui, "Rescan", true, 80.0, 30.0).clicked() {
                            self.rescan();
                        }
                        pill_for_tool(ui, &self.ffmpeg, "FFmpeg");
                        pill_for_tool(ui, &self.ytdlp, "yt-dlp");
                    });
                });
            });
    }

    fn footer(&mut self, ctx: &Context) {
        egui::TopBottomPanel::bottom("footer")
            .frame(
                Frame::NONE
                    .fill(HEADER_BG)
                    .inner_margin(Margin::symmetric(24, 12)),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let caption = self.footer_caption();
                    ui.add(
                        egui::Label::new(
                            RichText::new(caption).font(font_body(12.5)).color(TEXT_MUTED),
                        )
                        .truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.phase == Phase::Running {
                            if widgets::outline_button(ui, "Cancel", DANGER, 132.0, 44.0).clicked() {
                                self.cancel();
                            }
                        } else {
                            let enabled = self.ytdlp.is_some() && self.ffmpeg.is_some();
                            let resp = widgets::primary_button(ui, "Download", enabled, 170.0, 44.0);
                            if resp.clicked() {
                                self.start_download();
                            }
                            if !enabled {
                                resp.on_hover_text("yt-dlp and FFmpeg are required");
                            }
                        }
                    });
                });
            });
    }

    fn body(&mut self, ctx: &Context) {
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(Margin::symmetric(24, 16)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .id_salt("main_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        if self.ytdlp.is_none() || self.ffmpeg.is_none() {
                            self.tools_banner(ui);
                            ui.add_space(12.0);
                        }
                        self.source_card(ui);
                        ui.add_space(12.0);
                        self.format_card(ui);
                        ui.add_space(12.0);
                        self.trim_card(ui);
                        ui.add_space(12.0);
                        self.output_card(ui);
                        ui.add_space(12.0);
                        self.activity_card(ui);
                        ui.add_space(6.0);
                    });
            });
    }

    fn tools_banner(&mut self, ui: &mut Ui) {
        Frame::NONE
            .fill(WARNING_SOFT)
            .stroke(Stroke::new(1.0_f32, widgets::with_alpha(WARNING, 90)))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    widgets::badge(
                        ui,
                        26.0,
                        WARNING,
                        Color32::from_rgb(0x2A, 0x1F, 0x08),
                        widgets::BadgeKind::Alert,
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new("Missing dependencies")
                                .font(font_semibold(13.5))
                                .color(TEXT),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Place yt-dlp and ffmpeg in the same folder as ytdlp-gui (or in PATH), then press Rescan. Sub-folders like bin/ or tools/ are also searched.",
                                )
                                .font(font_body(12.5))
                                .color(TEXT_MUTED),
                            )
                            .wrap(),
                        );
                    });
                });
            });
    }

    // ------------------------------------------------------------ cards

    fn source_card(&mut self, ui: &mut Ui) {
        let running = self.phase == Phase::Running;
        let mut fetch_clicked = false;
        widgets::card(ui, |ui| {
            widgets::overline(ui, "VIDEO URL");
            let gap = 8.0_f32;
            let btn_w = 118.0_f32;
            let field_w = (ui.available_width() - btn_w - gap).max(140.0);
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let resp = ui.add_sized(
                        [field_w, 40.0],
                        TextEdit::singleline(&mut self.url)
                            .hint_text("https://www.youtube.com/watch?v=…")
                            .font(font_body(14.0))
                            .margin(Margin::symmetric(12, 10)),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        fetch_clicked = true;
                    }
                    let loading = matches!(self.info_state, InfoState::Loading);
                    let label = if loading { "Fetching…" } else { "Fetch info" };
                    if widgets::secondary_button(
                        ui,
                        label,
                        self.ytdlp.is_some() && !loading,
                        btn_w,
                        40.0,
                    )
                    .clicked()
                    {
                        fetch_clicked = true;
                    }
                });
            });
            if fetch_clicked {
                self.start_info();
            }

            match &self.info_state {
                InfoState::Idle => {}
                InfoState::Loading => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(14.0).color(ACCENT));
                        ui.label(
                            RichText::new("Fetching video info…")
                                .font(font_body(12.5))
                                .color(TEXT_MUTED),
                        );
                    });
                }
                InfoState::Ready(info) => {
                    Frame::NONE
                        .fill(FIELD_BG)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&info.title)
                                            .font(font_semibold(14.0))
                                            .color(TEXT),
                                    )
                                    .wrap(),
                                );
                                let mut meta: Vec<String> = Vec::new();
                                if let Some(channel) = &info.channel {
                                    meta.push(channel.clone());
                                }
                                if let Some(duration) = info.duration {
                                    meta.push(format_duration_short(duration));
                                }
                                if let Some(views) = info.view_count {
                                    meta.push(format!("{} views", format_count(views)));
                                }
                                if !meta.is_empty() {
                                    ui.label(
                                        RichText::new(meta.join("  ·  "))
                                            .font(font_body(12.5))
                                            .color(TEXT_MUTED),
                                    );
                                }
                            });
                        });
                }
                InfoState::Error(message) => {
                    ui.label(
                        RichText::new(format!("Could not fetch info: {message}"))
                            .font(font_body(12.5))
                            .color(DANGER),
                    );
                }
            }
        });
    }

    fn format_card(&mut self, ui: &mut Ui) {
        let running = self.phase == Phase::Running;
        widgets::card(ui, |ui| {
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Format")
                            .font(font_semibold(15.0))
                            .color(TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        widgets::segmented(
                            ui,
                            &mut self.mode,
                            &[(Mode::Audio, "Audio"), (Mode::Video, "Video")],
                            30.0,
                        );
                    });
                });

                match self.mode {
                    Mode::Audio => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                RichText::new("Audio format")
                                    .font(font_body(13.0))
                                    .color(TEXT_MUTED),
                            );
                            egui::ComboBox::from_id_salt("audio_format")
                                .width(110.0)
                                .selected_text(
                                    RichText::new(self.audio_format.label())
                                        .font(font_medium(13.0))
                                        .color(TEXT),
                                )
                                .show_ui(ui, |ui| {
                                    for format in AudioFormat::ALL {
                                        ui.selectable_value(
                                            &mut self.audio_format,
                                            format,
                                            format.label(),
                                        );
                                    }
                                });
                            if self.audio_format == AudioFormat::Mp3 {
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new("Bitrate")
                                        .font(font_body(13.0))
                                        .color(TEXT_MUTED),
                                );
                                egui::ComboBox::from_id_salt("audio_quality")
                                    .width(120.0)
                                    .selected_text(
                                        RichText::new(format!("{} kbps", self.audio_quality))
                                            .font(font_medium(13.0))
                                            .color(TEXT),
                                    )
                                    .show_ui(ui, |ui| {
                                        for quality in [320_u16, 256, 192, 128] {
                                            ui.selectable_value(
                                                &mut self.audio_quality,
                                                quality,
                                                format!("{quality} kbps"),
                                            );
                                        }
                                    });
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            ui.checkbox(
                                &mut self.embed_metadata,
                                RichText::new("Embed metadata")
                                    .font(font_body(13.0))
                                    .color(TEXT),
                            );
                            let thumb_ok = self.audio_format != AudioFormat::Wav;
                            ui.add_enabled_ui(thumb_ok, |ui| {
                                ui.checkbox(
                                    &mut self.embed_thumbnail,
                                    RichText::new("Embed cover art")
                                        .font(font_body(13.0))
                                        .color(TEXT),
                                );
                            });
                        });
                    }
                    Mode::Video => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                RichText::new("Container")
                                    .font(font_body(13.0))
                                    .color(TEXT_MUTED),
                            );
                            egui::ComboBox::from_id_salt("video_container")
                                .width(96.0)
                                .selected_text(
                                    RichText::new(self.video_container.label())
                                        .font(font_medium(13.0))
                                        .color(TEXT),
                                )
                                .show_ui(ui, |ui| {
                                    for container in VideoContainer::ALL {
                                        ui.selectable_value(
                                            &mut self.video_container,
                                            container,
                                            container.label(),
                                        );
                                    }
                                });
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Resolution")
                                    .font(font_body(13.0))
                                    .color(TEXT_MUTED),
                            );
                            egui::ComboBox::from_id_salt("resolution")
                                .width(160.0)
                                .selected_text(
                                    RichText::new(self.resolution.label())
                                        .font(font_medium(13.0))
                                        .color(TEXT),
                                )
                                .show_ui(ui, |ui| {
                                    for resolution in Resolution::ALL {
                                        ui.selectable_value(
                                            &mut self.resolution,
                                            resolution,
                                            resolution.label(),
                                        );
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            ui.checkbox(
                                &mut self.embed_metadata,
                                RichText::new("Embed metadata")
                                    .font(font_body(13.0))
                                    .color(TEXT),
                            );
                            ui.checkbox(
                                &mut self.embed_thumbnail,
                                RichText::new("Embed thumbnail")
                                    .font(font_body(13.0))
                                    .color(TEXT),
                            );
                            ui.checkbox(
                                &mut self.write_subs,
                                RichText::new("Subtitles (EN/ES)")
                                    .font(font_body(13.0))
                                    .color(TEXT),
                            );
                        });
                    }
                }
            });
        });
    }

    fn trim_card(&mut self, ui: &mut Ui) {
        let running = self.phase == Phase::Running;
        widgets::card(ui, |ui| {
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.clip_enabled,
                        RichText::new("Cut a section")
                            .font(font_semibold(14.0))
                            .color(TEXT),
                    );
                    ui.label(
                        RichText::new("Trim the download to a time range using FFmpeg")
                            .font(font_body(12.5))
                            .color(TEXT_MUTED),
                    );
                });
                if self.clip_enabled {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(
                            RichText::new("Start")
                                .font(font_body(13.0))
                                .color(TEXT_MUTED),
                        );
                        ui.add(
                            TextEdit::singleline(&mut self.clip_start)
                                .hint_text("HH:MM:SS")
                                .font(font_mono(13.5))
                                .desired_width(112.0)
                                .margin(Margin::symmetric(10, 8)),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("End")
                                .font(font_body(13.0))
                                .color(TEXT_MUTED),
                        );
                        ui.add(
                            TextEdit::singleline(&mut self.clip_end)
                                .hint_text("HH:MM:SS")
                                .font(font_mono(13.5))
                                .desired_width(112.0)
                                .margin(Margin::symmetric(10, 8)),
                        );
                        ui.add_space(6.0);
                        match validate_clip(&self.clip_start, &self.clip_end) {
                            Ok((start, end)) => {
                                Frame::NONE
                                    .fill(ACCENT_SOFT)
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "Clip length {}",
                                                format_timestamp(end - start)
                                            ))
                                            .font(font_semibold(12.0))
                                            .color(ACCENT_HOVER),
                                        );
                                    });
                            }
                            Err(message) => {
                                ui.label(
                                    RichText::new(message)
                                        .font(font_body(12.0))
                                        .color(WARNING),
                                );
                            }
                        }
                    });
                }
            });
        });
    }

    fn output_card(&mut self, ui: &mut Ui) {
        let running = self.phase == Phase::Running;
        widgets::card(ui, |ui| {
            widgets::overline(ui, "OUTPUT FOLDER");
            let gap = 8.0_f32;
            let browse_w = 92.0_f32;
            let open_w = 74.0_f32;
            let field_w =
                (ui.available_width() - browse_w - open_w - gap * 2.0).max(140.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.add_sized(
                    [field_w, 38.0],
                    TextEdit::singleline(&mut self.output_dir)
                        .font(font_body(13.0))
                        .margin(Margin::symmetric(12, 9)),
                );
                if widgets::secondary_button(ui, "Browse", !running, browse_w, 38.0).clicked() {
                    let start_dir = if PathBuf::from(&self.output_dir).is_dir() {
                        self.output_dir.clone()
                    } else {
                        tools::default_download_dir()
                            .to_string_lossy()
                            .into_owned()
                    };
                    if let Some(dir) = rfd::FileDialog::new()
                        .set_title("Choose output folder")
                        .set_directory(std::path::Path::new(&start_dir))
                        .pick_folder()
                    {
                        self.output_dir = dir.to_string_lossy().into_owned();
                    }
                }
                if widgets::secondary_button(ui, "Open", true, open_w, 38.0).clicked() {
                    tools::open_folder(std::path::Path::new(self.output_dir.trim()));
                }
            });

            let adv_label = if self.show_advanced {
                "Hide advanced options"
            } else {
                "Advanced options"
            };
            if widgets::link_button(ui, adv_label).clicked() {
                self.show_advanced = !self.show_advanced;
            }
            if self.show_advanced {
                Frame::NONE
                    .fill(FIELD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        widgets::overline(ui, "FILENAME TEMPLATE");
                        ui.add(
                            TextEdit::singleline(&mut self.output_template)
                                .font(font_mono(12.5))
                                .desired_width(f32::INFINITY)
                                .margin(Margin::symmetric(10, 8)),
                        );
                        ui.label(
                            RichText::new("yt-dlp output template, e.g. %(title)s [%(id)s].%(ext)s")
                                .font(font_body(11.5))
                                .color(TEXT_DIM),
                        );
                        ui.add_enabled_ui(!running, |ui| {
                            ui.checkbox(
                                &mut self.allow_playlist,
                                RichText::new("Allow downloading full playlists")
                                    .font(font_body(13.0))
                                    .color(TEXT),
                            );
                        });
                    });
            }
        });
    }

    fn log_section(&mut self, ui: &mut Ui) {
        if self.log.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            widgets::overline(ui, &format!("LOG · {} LINES", self.log.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if self.show_log { "Hide" } else { "Show" };
                if widgets::link_button(ui, label).clicked() {
                    self.show_log = !self.show_log;
                }
            });
        });
        if self.show_log {
            Frame::NONE
                .fill(FIELD_BG)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ScrollArea::vertical()
                        .id_salt("log_scroll")
                        .max_height(150.0)
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            for entry in &self.log {
                                let color = match entry.kind {
                                    LogKind::Normal => TEXT_MUTED,
                                    LogKind::Warning => WARNING,
                                    LogKind::Error => DANGER,
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&entry.text).font(font_mono(11.5)).color(color),
                                    )
                                    .wrap(),
                                );
                            }
                        });
                });
        }
    }

    fn activity_card(&mut self, ui: &mut Ui) {
        let mut show_in_folder: Option<PathBuf> = None;
        let mut open_folder: Option<PathBuf> = None;

        widgets::card(ui, |ui| match self.phase {
            Phase::Idle => {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Ready")
                            .font(font_semibold(14.0))
                            .color(TEXT),
                    );
                    ui.label(
                        RichText::new("Paste a URL above, pick a format and press Download.")
                            .font(font_body(12.5))
                            .color(TEXT_MUTED),
                    );
                });
            }
            Phase::Running => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(16.0).color(ACCENT));
                    ui.label(
                        RichText::new(&self.status_text)
                            .font(font_semibold(14.0))
                            .color(TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let pct = if self.progress.known {
                            format!("{:.0}%", self.progress.percent)
                        } else {
                            "…".to_string()
                        };
                        ui.label(
                            RichText::new(pct)
                                .font(font_semibold(20.0))
                                .color(TEXT),
                        );
                    });
                });
                let fraction = if self.progress.known {
                    Some(self.progress.percent / 100.0)
                } else {
                    None
                };
                let time = ui.input(|i| i.time);
                widgets::progress_bar(ui, fraction, 12.0, time);
                let elapsed = format_elapsed(self.elapsed_secs());
                let speed = self.progress.speed.clone().unwrap_or_else(|| "—".to_string());
                let eta = self.progress.eta.clone().unwrap_or_else(|| "—".to_string());
                let downloaded = match (&self.progress.downloaded, &self.progress.total) {
                    (Some(done), Some(total)) => format!("{done} / {total}"),
                    (Some(done), None) => done.clone(),
                    _ => "—".to_string(),
                };
                ui.columns(4, |cols| {
                    widgets::stat_block(&mut cols[0], "SPEED", &speed);
                    widgets::stat_block(&mut cols[1], "ETA", &eta);
                    widgets::stat_block(&mut cols[2], "DOWNLOADED", &downloaded);
                    widgets::stat_block(&mut cols[3], "ELAPSED", &elapsed);
                });
                ui.add_space(2.0);
                self.log_section(ui);
            }
            Phase::Completed => {
                ui.horizontal(|ui| {
                    widgets::badge(
                        ui,
                        26.0,
                        SUCCESS_SOFT,
                        SUCCESS,
                        widgets::BadgeKind::Check,
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new("Download complete")
                                .font(font_semibold(14.5))
                                .color(TEXT),
                        );
                        let name = self
                            .destination
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "Saved to the output folder".to_string());
                        ui.add(
                            egui::Label::new(
                                RichText::new(name).font(font_body(12.5)).color(TEXT_MUTED),
                            )
                            .wrap(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(dest) = &self.destination {
                            if widgets::secondary_button(ui, "Show in folder", true, 126.0, 32.0)
                                .clicked()
                            {
                                show_in_folder = Some(dest.clone());
                            }
                        }
                        if widgets::secondary_button(ui, "Open folder", true, 108.0, 32.0).clicked()
                        {
                            open_folder = Some(PathBuf::from(self.output_dir.trim()));
                        }
                    });
                });
                if let Some(elapsed) = self.finished_elapsed {
                    ui.label(
                        RichText::new(format!("Finished in {}", format_elapsed(elapsed)))
                            .font(font_body(12.0))
                            .color(TEXT_DIM),
                    );
                }
                self.log_section(ui);
            }
            Phase::Failed => {
                ui.horizontal(|ui| {
                    widgets::badge(ui, 26.0, DANGER_SOFT, DANGER, widgets::BadgeKind::Cross);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new("Download failed")
                                .font(font_semibold(14.5))
                                .color(TEXT),
                        );
                        if let Some(message) = &self.error_message {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(message)
                                        .font(font_body(12.5))
                                        .color(DANGER),
                                )
                                .wrap(),
                            );
                        }
                    });
                });
                self.log_section(ui);
            }
            Phase::Cancelled => {
                ui.horizontal(|ui| {
                    widgets::badge(
                        ui,
                        26.0,
                        WARNING_SOFT,
                        WARNING,
                        widgets::BadgeKind::Alert,
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new("Download cancelled")
                                .font(font_semibold(14.5))
                                .color(TEXT),
                        );
                        ui.label(
                            RichText::new("The yt-dlp process was stopped.")
                                .font(font_body(12.5))
                                .color(TEXT_MUTED),
                        );
                    });
                });
                self.log_section(ui);
            }
        });

        if let Some(path) = show_in_folder {
            tools::reveal_in_folder(&path);
        }
        if let Some(path) = open_folder {
            tools::open_folder(&path);
        }
    }
}

fn format_elapsed(secs: f32) -> String {
    let total = secs.max(0.0).round() as u64;
    if total >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            total / 3600,
            (total % 3600) / 60,
            total % 60
        )
    } else if total >= 60 {
        format!("{}:{:02}", total / 60, total % 60)
    } else {
        format!("{total}s")
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        self.poll_info();
        if self.phase == Phase::Running {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        self.header(ctx);
        self.footer(ctx);
        self.body(ctx);
    }
}

fn pill_for_tool(ui: &mut Ui, info: &Option<ToolInfo>, name: &str) {
    match info {
        Some(tool) => {
            let version = tool.version.as_deref().unwrap_or("");
            let short: String = if version.chars().count() > 14 {
                format!("{}…", version.chars().take(13).collect::<String>())
            } else {
                version.to_string()
            };
            let label = if short.is_empty() {
                format!("{name} ready")
            } else {
                format!("{name} {short}")
            };
            let tip = format!(
                "{} found ({})\n{}",
                tool.name,
                tool.origin,
                tool.path.display()
            );
            widgets::status_pill(ui, SUCCESS, label, Some(tip));
        }
        None => {
            let tip = format!("{name} was not found next to ytdlp-gui or in PATH.");
            widgets::status_pill(ui, DANGER, format!("{name} missing"), Some(tip));
        }
    }
}
