<p align="center">
  <img src="assets/logo.svg" width="96" alt="ytdlp-gui logo" />
</p>

<h1 align="center">ytdlp-gui</h1>

<p align="center">
  A modern, dark-mode desktop GUI for <a href="https://github.com/yt-dlp/yt-dlp">yt-dlp</a> and <a href="https://ffmpeg.org/">FFmpeg</a>, written in Rust with <code>egui</code>/<code>eframe</code>.
</p>

<p align="center">
  <a href="../../actions/workflows/ci.yml"><img alt="CI" src="../../actions/workflows/ci.yml/badge.svg" /></a>
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg" />
  <img alt="Rust" src="https://img.shields.io/badge/rust-1.81%2B-orange.svg" />
</p>

---

## Features

- **Audio extraction** – MP3 (320/256/192/128 kbps), M4A, OPUS, FLAC or WAV, with optional metadata and cover art.
- **Video downloads** – MP4 or MKV up to 4K, with quality preference for H.264/AAC when MP4 is selected, optional metadata, thumbnails and embedded subtitles (EN/ES).
- **Clip a section** – trim the download to an exact time range (`HH:MM:SS` / `MM:SS`) using FFmpeg keyframe-accurate cuts.
- **Video info preview** – fetches title, channel, duration and view count before downloading.
- **Live progress** – custom progress bar with percentage, speed, ETA, downloaded bytes and elapsed time.
- **Streaming log** – every line from yt-dlp is shown in a monospace console, with errors highlighted.
- **Cancel anytime** – stops yt-dlp and any FFmpeg child process.
- **Portable tool discovery** – finds `yt-dlp` and `ffmpeg` next to the executable (including `bin/`, `tools/` and one level of nested folders), then falls back to `PATH`.
- **Polished dark UI** – bundled Inter and JetBrains Mono fonts, custom-painted widgets, zero native theme dependencies.

## Tool discovery

`ytdlp-gui` does not bundle `yt-dlp` or `ffmpeg`. It looks for them in this order:

1. Environment variable overrides: `YTDLP_GUI_YTDLP` and `YTDLP_GUI_FFMPEG`.
2. Next to `ytdlp-gui(.exe)`: same folder, `bin/`, `tools/`, `tools/bin/`, and one level of sub-folders (e.g. `ffmpeg-7.1-essentials_build/bin/ffmpeg.exe`).
3. Your system `PATH`.

When FFmpeg is found, its folder is passed to yt-dlp via `--ffmpeg-location`, so the two tools stay in sync.

The status pills in the header show the detected versions (hover for the full path). Press **Rescan** after adding or updating a binary.

## Usage

1. Paste a video URL (Ctrl+V works in the URL field) and optionally press **Fetch info**.
2. Pick **Audio** or **Video**, then choose format, quality and options.
3. Optionally enable **Cut a section** and enter start/end times, e.g. `16:30` and `18:06`.
4. Choose the output folder (defaults to your Downloads folder).
5. Press **Download**. Follow progress live; when finished use **Show in folder**.

Advanced options let you change the yt-dlp filename template and allow full playlist downloads (disabled by default, so playlist URLs only fetch the linked video).

## Build from source

Requirements: Rust 1.81 or newer.

```bash
git clone https://github.com/sodacan11lead/ytdlp-gui.git
cd ytdlp-gui
cargo build --release
```

The binary is written to `target/release/ytdlp-gui` (`ytdlp-gui.exe` on Windows). Every push and pull request is built and tested on Windows and Linux by GitHub Actions; tagged releases (`v*`) attach binaries automatically.

### Linux packages

On Debian/Ubuntu:

```bash
sudo apt-get install -y libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev pkg-config
```

## Tests

```bash
cargo test
```

Unit tests cover timestamp parsing, clip validation, argument construction and progress/metadata parsing.

## Project structure

```
src/
  main.rs      entry point, native options, procedural window icon
  app.rs       application state, event handling and UI layout
  theme.rs     dark palette, bundled fonts and egui styling
  widgets.rs   custom-painted buttons, pills, progress bar and badges
  model.rs     download request, yt-dlp arguments, time/progress parsing
  download.rs  worker threads for downloads and metadata
  tools.rs     yt-dlp / FFmpeg discovery and OS helpers
assets/
  fonts/       Inter and JetBrains Mono (OFL)
  logo.svg
```

## Notes

- yt-dlp is invoked with `--no-color --newline --ignore-config` and a custom `--progress-template` for reliable parsing.
- Only download content you are allowed to download.

## Credits

- [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [FFmpeg](https://ffmpeg.org/)
- [egui](https://github.com/emilk/egui) by Emil Ernerfeldt
- [Inter](https://rsms.me/inter/) by Rasmus Andersson and [JetBrains Mono](https://www.jetbrains.com/lp/mono/) by JetBrains – both licensed under the SIL Open Font License (see `assets/fonts/`).

## License

MIT – see [LICENSE](LICENSE).
