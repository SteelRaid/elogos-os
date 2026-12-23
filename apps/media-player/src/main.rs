//! Elogos OS Media Player.
//! Honest backend: playback is a child `ffplay` process (or `mpv` for
//! video when available, so video gets a real window). ffplay has no IPC,
//! so pause/resume use SIGSTOP/SIGCONT, stop kills the child, and seek /
//! volume changes restart the child at the right position with the new
//! settings. Progress is a timer checked against the `ffprobe` duration.

use chess_ui::{apply_theme, flat_header, run_app, run_cmd, safe_path_arg, Icon, Shot};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const AUDIO_EXTS: [&str; 12] = ["mp3", "flac", "ogg", "oga", "wav", "m4a", "aac", "opus", "wma", "aiff", "aif", "mka"];
const VIDEO_EXTS: [&str; 11] = ["mp4", "mkv", "webm", "avi", "mov", "m4v", "mpg", "mpeg", "ts", "flv", "3gp"];

fn ext_of(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
fn is_audio(path: &Path) -> bool {
    AUDIO_EXTS.contains(&ext_of(path).as_str())
}
fn is_video(path: &Path) -> bool {
    VIDEO_EXTS.contains(&ext_of(path).as_str())
}
fn is_media(path: &Path) -> bool {
    is_audio(path) || is_video(path)
}

fn tool_available(cmd: &str) -> bool {
    run_cmd("which", &[cmd]).map(|s| !s.trim().is_empty()).unwrap_or(false)
}

fn probe_duration(path: &Path) -> Option<f64> {
    let p = safe_path_arg(&path.to_string_lossy());
    let out = run_cmd(
        "ffprobe",
        &["-v", "error", "-show_entries", "format=duration", "-of", "default=noprint_wrappers=1:nokey=1", &p],
    )
    .ok()?;
    out.trim().parse::<f64>().ok().filter(|d| *d > 0.0 && d.is_finite())
}

fn fmt_time(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "0:00".to_string();
    }
    let s = secs as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[derive(Clone)]
struct Track {
    path: PathBuf,
    title: String,
    duration: Option<f64>,
}

impl Track {
    fn new(path: PathBuf) -> Self {
        let title = path
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        Track { path, title, duration: None }
    }
}

fn scan_folder(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    // Track canonical directories already visited: a symlink cycle
    // (a/link -> ..) otherwise re-adds the same tracks at every depth.
    fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>, seen: &mut std::collections::HashSet<PathBuf>) {
        if depth == 0 || out.len() >= 2000 {
            return;
        }
        if let Ok(canon) = std::fs::canonicalize(dir) {
            if !seen.insert(canon) {
                return;
            }
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            if out.len() >= 2000 {
                break;
            }
            let hidden = path.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(false);
            if hidden {
                continue;
            }
            if path.is_dir() {
                walk(&path, depth - 1, out, seen);
            } else if is_media(&path) {
                out.push(path);
            }
        }
    }
    walk(dir, depth, out, &mut std::collections::HashSet::new());
}

/// Backend stderr goes to a log file so an instant failure can show
/// the real reason (e.g. "audio open failed" on a machine with no
/// sound device) instead of always blaming a corrupt file.
fn backend_log() -> (PathBuf, Stdio) {
    let path = std::env::temp_dir().join(format!("chess-media-{}.log", std::process::id()));
    match std::fs::File::create(&path) {
        Ok(f) => (path, Stdio::from(f)),
        Err(_) => (path, Stdio::null()),
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

struct App {
    dark: bool,
    shot: Shot,
    playlist: Vec<Track>,
    current: Option<usize>,
    child: Option<Child>,
    backend: String,
    paused: bool,
    /// Seconds already played before `started_at` (seek offset + paused time).
    base_secs: f64,
    started_at: Option<Instant>,
    spawned_at: Option<Instant>,
    volume: i32, // 0..=100
    volume_before_mute: i32,
    shuffle: bool,
    repeat: bool,
    backend_log_path: Option<PathBuf>,
    file_input: String,
    folder_input: String,
    status: String,
    tools: Vec<(&'static str, bool)>,
}

impl App {
    fn new(args: Vec<String>) -> Self {
        let home = home_dir();
        let mut app = App {
            dark: chess_ui::load_dark(),
            shot: Shot::new(),
            playlist: Vec::new(),
            current: None,
            child: None,
            backend: String::new(),
            paused: false,
            base_secs: 0.0,
            started_at: None,
            spawned_at: None,
            volume: 70,
            volume_before_mute: 70,
            shuffle: false,
            repeat: false,
            backend_log_path: None,
            file_input: String::new(),
            folder_input: home.join("Music").to_string_lossy().to_string(),
            status: "Add a file or scan a folder, then press play. Audio plays here; video opens in an mpv/ffplay window.".to_string(),
            tools: ["ffplay", "mpv", "ffprobe"].iter().map(|t| (*t, tool_available(t))).collect(),
        };
        // Desktop %F / "open with" can pass several files at once.
        for p in args {
            let path = PathBuf::from(p);
            if path.is_dir() {
                app.add_folder(&path);
            } else if path.exists() {
                app.add_file(path);
            } else {
                app.status = format!("Not found: {}", path.display());
            }
        }
        app
    }

    fn has_tool(&self, name: &str) -> bool {
        self.tools.iter().any(|(n, ok)| *n == name && *ok)
    }

    fn add_file(&mut self, path: PathBuf) {
        if self.playlist.iter().any(|t| t.path == path) {
            self.status = "Already in the playlist.".to_string();
            return;
        }
        let title = Track::new(path.clone()).title;
        self.playlist.push(Track::new(path));
        if self.current.is_none() {
            self.current = Some(self.playlist.len() - 1);
        }
        self.status = format!("Added {title}");
    }

    fn add_folder(&mut self, dir: &Path) -> usize {
        if !dir.is_dir() {
            self.status = format!("Not a folder: {}", dir.display());
            return 0;
        }
        let mut found = Vec::new();
        scan_folder(dir, 4, &mut found);
        let before = self.playlist.len();
        let existing: std::collections::HashSet<PathBuf> =
            self.playlist.iter().map(|t| t.path.clone()).collect();
        for path in found {
            if !existing.contains(&path) {
                self.playlist.push(Track::new(path));
            }
        }
        let added = self.playlist.len() - before;
        if self.current.is_none() && !self.playlist.is_empty() {
            self.current = Some(0);
        }
        self.status = if added == 0 {
            format!("No new audio/video files found under {}", dir.display())
        } else {
            format!("Added {added} track{} from {}", if added == 1 { "" } else { "s" }, dir.display())
        };
        added
    }

    fn elapsed(&self) -> f64 {
        match (self.paused, self.started_at) {
            (false, Some(t)) => self.base_secs + t.elapsed().as_secs_f64(),
            _ => self.base_secs,
        }
    }

    fn current_duration(&self) -> Option<f64> {
        self.current.and_then(|i| self.playlist.get(i)).and_then(|t| t.duration)
    }

    fn kill_child(&mut self) {
        if let Some(mut child) = self.child.take() {
            // A SIGSTOPped child ignores SIGTERM until continued.
            let _ = run_cmd("kill", &["-CONT", &child.id().to_string()]);
            let _ = child.kill();
            let _ = child.wait();
        }
        self.started_at = None;
        self.paused = false;
    }

    /// Start (or restart) the current track at `offset_secs`.
    fn start_at(&mut self, offset_secs: f64) {
        let Some(idx) = self.current else {
            self.status = "Nothing selected to play.".to_string();
            return;
        };
        let Some(track) = self.playlist.get(idx).cloned() else { return };
        if !track.path.exists() {
            self.status = format!("File is gone: {}", track.path.display());
            return;
        }
        self.kill_child();

        // Probe duration once per track (ffprobe); failure just means the
        // progress bar shows elapsed time without a total.
        if self.playlist[idx].duration.is_none() {
            self.playlist[idx].duration = probe_duration(&track.path);
        }

        // Clamp seeks inside the track: starting ffplay past the end
        // exits instantly and the poller then skips to the next track.
        let offset_secs = match self.playlist[idx].duration {
            Some(d) if d > 1.0 => offset_secs.clamp(0.0, d - 0.5),
            _ => offset_secs.max(0.0),
        };
        let p = safe_path_arg(&track.path.to_string_lossy());
        let video = is_video(&track.path);
        let spawned: Result<(Child, &'static str), String> = if video && self.has_tool("mpv") {
            let vol = format!("--volume={}", self.volume);
            let start = format!("--start={offset_secs:.1}");
            let (log_path, log) = backend_log();
            self.backend_log_path = Some(log_path);
            Command::new("mpv")
                .args([&vol, &start, "--force-window=yes", &p])
                .stdout(Stdio::null())
                .stderr(log)
                .spawn()
                .map(|c| (c, "mpv"))
                .map_err(|e| format!("mpv: {e}"))
        } else if self.has_tool("ffplay") {
            let vol = self.volume.to_string();
            let ss = format!("{offset_secs:.1}");
            let mut cmd = Command::new("ffplay");
            cmd.args(["-autoexit", "-loglevel", "error", "-volume", &vol, "-ss", &ss]);
            if !video {
                cmd.arg("-nodisp");
            }
            let (log_path, log) = backend_log();
            self.backend_log_path = Some(log_path);
            cmd.arg(&p).stdout(Stdio::null()).stderr(log);
            cmd.spawn().map(|c| (c, "ffplay")).map_err(|e| format!("ffplay: {e}"))
        } else if self.has_tool("mpv") {
            let vol = format!("--volume={}", self.volume);
            let start = format!("--start={offset_secs:.1}");
            let (log_path, log) = backend_log();
            self.backend_log_path = Some(log_path);
            Command::new("mpv")
                .args([&vol, &start, "--no-video", &p])
                .stdout(Stdio::null())
                .stderr(log)
                .spawn()
                .map(|c| (c, "mpv"))
                .map_err(|e| format!("mpv: {e}"))
        } else {
            Err("neither ffplay nor mpv is installed — install ffmpeg (ffplay) or mpv to play media".to_string())
        };

        match spawned {
            Ok((child, backend)) => {
                self.child = Some(child);
                self.backend = backend.to_string();
                self.base_secs = offset_secs;
                self.started_at = Some(Instant::now());
                self.spawned_at = Some(Instant::now());
                self.paused = false;
                self.status = if video {
                    format!("Playing video in {backend} window: {}", track.title)
                } else {
                    format!("Playing ({backend}): {}", track.title)
                };
            }
            Err(e) => {
                self.status = e;
                self.backend.clear();
            }
        }
    }

    fn play_index(&mut self, idx: usize) {
        if idx < self.playlist.len() {
            self.current = Some(idx);
            self.start_at(0.0);
        }
    }

    fn toggle_pause(&mut self) {
        let Some(child) = &self.child else {
            // Nothing running: play the selection from the start.
            if let Some(idx) = self.current {
                self.play_index(idx);
            } else {
                self.status = "Add a track first.".to_string();
            }
            return;
        };
        let pid = child.id().to_string();
        if self.paused {
            match run_cmd("kill", &["-CONT", &pid]) {
                Ok(_) => {
                    self.paused = false;
                    self.started_at = Some(Instant::now());
                    self.status = "Resumed.".to_string();
                }
                Err(e) => self.status = format!("Resume failed: {e}"),
            }
        } else {
            match run_cmd("kill", &["-STOP", &pid]) {
                Ok(_) => {
                    self.base_secs = self.elapsed();
                    self.paused = true;
                    self.started_at = None;
                    self.status = "Paused.".to_string();
                }
                Err(e) => self.status = format!("Pause failed: {e}"),
            }
        }
    }

    fn stop(&mut self) {
        self.kill_child();
        self.base_secs = 0.0;
        self.backend.clear();
        self.status = "Stopped.".to_string();
    }

    fn next_index(&self) -> Option<usize> {
        let len = self.playlist.len();
        if len == 0 {
            return None;
        }
        let cur = self.current.unwrap_or(0);
        if self.shuffle && len > 1 {
            // Cheap shuffle: time-based pick, never the same track twice.
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(0);
            let mut pick = nanos % len;
            if pick == cur {
                pick = (pick + 1) % len;
            }
            Some(pick)
        } else if cur + 1 < len {
            Some(cur + 1)
        } else if self.repeat {
            Some(0)
        } else {
            None
        }
    }

    fn play_next(&mut self) {
        match self.next_index() {
            Some(idx) => self.play_index(idx),
            None => {
                self.stop();
                self.status = "End of playlist.".to_string();
            }
        }
    }

    fn play_prev(&mut self) {
        // Restart the track if we are well into it, like most players.
        if self.elapsed() > 3.0 {
            self.start_at(0.0);
            return;
        }
        let len = self.playlist.len();
        if len == 0 {
            return;
        }
        let cur = self.current.unwrap_or(0);
        let idx = if cur == 0 { if self.repeat { len - 1 } else { 0 } } else { cur - 1 };
        self.play_index(idx);
    }

    /// If the child exited on its own, advance the playlist.
    fn poll_child(&mut self) {
        let finished = match &mut self.child {
            Some(child) => match child.try_wait() {
                Ok(Some(_)) => true,
                Ok(None) => false,
                Err(_) => true,
            },
            None => false,
        };
        if finished {
            // A backend that dies instantly (corrupt file / bad codec) must
            // not spin through the whole playlist spawning processes.
            let ran = self.spawned_at.map(|t| t.elapsed()).unwrap_or(Duration::from_secs(99));
            self.child = None;
            self.spawned_at = None;
            if ran < Duration::from_millis(500) && self.base_secs < 0.5 {
                self.started_at = None;
                self.paused = false;
                self.backend.clear();
                let reason = self
                    .backend_log_path
                    .as_ref()
                    .and_then(|p| std::fs::read_to_string(p).ok())
                    .and_then(|text| {
                        text.lines()
                            .map(|l| l.trim().trim_start_matches("\u{1b}[2K").trim())
                            .filter(|l| !l.is_empty())
                            .last()
                            .map(|l| l.chars().take(160).collect::<String>())
                    })
                    .filter(|r| !r.is_empty());
                self.status = match reason {
                    Some(r) => format!("Playback failed immediately: {r}"),
                    None => "Playback failed immediately (corrupt file or unsupported codec). Pick another track.".to_string(),
                };
                return;
            }
            self.started_at = None;
            self.paused = false;
            self.base_secs = 0.0;
            if self.repeat && self.playlist.len() == 1 {
                self.start_at(0.0);
            } else {
                self.play_next();
            }
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.kill_child();
    }
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { chess_ui::glass_clear_color(self.dark) }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(ctx, self.dark);
        self.shot.tick(ctx);
        self.poll_child();
        if self.child.is_some() && !self.paused {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        if ctx.memory(|m| m.focused().is_none()) {
            let (space, left, right, mute, vol_up, vol_dn, next_k, prev_k) = ctx.input(|i| (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::M),
                i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals),
                i.key_pressed(egui::Key::Minus),
                i.key_pressed(egui::Key::N),
                i.key_pressed(egui::Key::P),
            ));
            if mute || vol_up || vol_dn {
                if mute {
                    if self.volume > 0 { self.volume_before_mute = self.volume; self.volume = 0; }
                    else { self.volume = self.volume_before_mute.max(1); }
                } else {
                    self.volume = (self.volume + if vol_up { 5 } else { -5 }).clamp(0, 100);
                }
                if self.child.is_some() {
                    let at = self.elapsed(); let was_paused = self.paused;
                    self.start_at(at);
                    if was_paused { self.toggle_pause(); }
                }
                self.status = if self.volume == 0 { "Muted (M to unmute).".into() } else { format!("Volume {}%.", self.volume) };
            } else if next_k { self.play_next(); }
            else if prev_k { self.play_prev(); }
            else if space { self.toggle_pause(); }
            else if (left || right) && self.current.is_some() {
                let was_paused = self.paused;
                let at = (self.elapsed() + if right { 10.0 } else { -10.0 }).max(0.0);
                self.start_at(at);
                if was_paused && self.child.is_some() { self.toggle_pause(); }
            }
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&self.status).small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (name, ok) in &self.tools {
                        let color = if *ok {
                            egui::Color32::from_rgb(120, 220, 160)
                        } else {
                            egui::Color32::from_rgb(240, 120, 120)
                        };
                        ui.label(egui::RichText::new(format!("{name} {}", if *ok { "ok" } else { "missing" })).small().color(color));
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            flat_header(ui, "Media Player", "Elogos OS \u{00b7} music and video, playlist included", "media-player", &mut self.dark);

            ui.horizontal(|ui| {
                ui.label("File:");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.file_input)
                        .hint_text("/path/to/song.mp3 or movie.mp4")
                        .desired_width(340.0),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Add file").clicked() || enter {
                    let p = PathBuf::from(self.file_input.trim());
                    if p.exists() && !p.is_dir() {
                        self.add_file(p);
                        self.file_input.clear();
                    } else {
                        self.status = format!("Not a file: {}", p.display());
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Folder:");
                ui.add(egui::TextEdit::singleline(&mut self.folder_input).desired_width(340.0));
                if ui.button("Scan folder").clicked() {
                    let dir = PathBuf::from(self.folder_input.trim());
                    self.add_folder(&dir);
                }
                if ui.button("Scan ~/Music + ~/Videos").clicked() {
                    // Combined status: the second scan used to overwrite
                    // the first, so "Videos missing" hid Music tracks added.
                    let music = home_dir().join("Music");
                    let videos = home_dir().join("Videos");
                    let a = self.add_folder(&music);
                    let b = self.add_folder(&videos);
                    self.status = format!(
                        "Added {} track(s) from ~/Music and {} from ~/Videos{}.",
                        a,
                        b,
                        if !videos.is_dir() { " (~/Videos does not exist)" } else { "" }
                    );
                }
                if ui.button("Clear playlist").clicked() {
                    self.stop();
                    self.playlist.clear();
                    self.current = None;
                    self.status = "Playlist cleared.".to_string();
                }
            });
            ui.separator();

            // Now playing
            let now_title = self
                .current
                .and_then(|i| self.playlist.get(i))
                .map(|t| t.title.clone())
                .unwrap_or_else(|| "Nothing selected".to_string());
            ui.label(egui::RichText::new(&now_title).size(20.0).strong());
            let state = if self.child.is_some() {
                if self.paused {
                    format!("Paused · {}", self.backend)
                } else {
                    format!("Playing · {}", self.backend)
                }
            } else {
                "Stopped".to_string()
            };
            ui.label(egui::RichText::new(state).small().weak());

            // Seek bar (restart-at-position; ffplay has no IPC)
            let duration = self.current_duration();
            let elapsed = match duration { Some(d) => self.elapsed().min(d), None => self.elapsed() };
            ui.horizontal(|ui| {
                ui.label(fmt_time(elapsed));
                let mut pos = elapsed as f32;
                let max = duration.map(|d| d as f32).unwrap_or_else(|| (elapsed as f32 + 60.0).max(60.0));
                let resp = ui.add(
                    egui::Slider::new(&mut pos, 0.0..=max).show_value(false),
                );
                if resp.drag_stopped() || (resp.lost_focus() && (pos as f64 - elapsed).abs() > 1.0) {
                    if self.child.is_some() || self.current.is_some() {
                        let was_paused = self.paused;
                        self.start_at((pos as f64).max(0.0));
                        if was_paused && self.child.is_some() { self.toggle_pause(); }
                        self.status = format!("Seeked to {} (backend restarted at position).", fmt_time(pos as f64));
                    }
                }
                ui.label(match duration {
                    Some(d) => fmt_time(d),
                    None => "--:--".to_string(),
                });
            });
            if let Some(d) = duration {
                if d > 0.0 {
                    ui.add(egui::ProgressBar::new((elapsed / d).clamp(0.0, 1.0) as f32).desired_width(ui.available_width()));
                }
            }

            // Transport controls
            ui.horizontal(|ui| {
                if ui.button("|< Prev").clicked() {
                    self.play_prev();
                }
                let play_label = if self.child.is_some() && !self.paused { "|| Pause" } else { "> Play" };
                if ui.add(egui::Button::new(egui::RichText::new(play_label).size(16.0))).clicked() {
                    self.toggle_pause();
                }
                if ui.button("Stop").clicked() {
                    self.stop();
                }
                if ui.button("Next >|").clicked() {
                    self.play_next();
                }
                ui.separator();
                ui.checkbox(&mut self.shuffle, "Shuffle");
                ui.checkbox(&mut self.repeat, "Repeat");
            });

            ui.horizontal(|ui| {
                ui.label("Volume");
                let resp = ui.add(egui::Slider::new(&mut self.volume, 0..=100).suffix("%"));
                if (resp.drag_stopped() || resp.lost_focus()) && self.child.is_some() {
                    // ffplay/mpv volume is set at start; restart in place.
                    let at = self.elapsed();
                    let was_paused = self.paused;
                    self.start_at(at);
                    if was_paused {
                        self.toggle_pause();
                    }
                    self.status = format!("Volume {}% (backend restarted at {}).", self.volume, fmt_time(at));
                }
                ui.label(
                    egui::RichText::new("Seek/volume restart the ffplay/mpv backend at the current position — it has no live control channel.")
                        .small()
                        .weak(),
                );
            });
            ui.separator();

            ui.label(egui::RichText::new(format!("Playlist ({} tracks) — click to select, double-click to play", self.playlist.len())).strong());
            let mut clicked: Option<usize> = None;
            let mut double_clicked: Option<usize> = None;
            let mut remove: Option<usize> = None;
            if self.playlist.is_empty() {
                ui.label(egui::RichText::new("Playlist is empty. Scan ~/Music or add a file above.").weak());
            }
            let playlist = &self.playlist;
            let current = self.current;
            let playing = self.child.is_some() && !self.paused;
            egui::ScrollArea::vertical().auto_shrink([false, false])
                .show_rows(ui, 28.0, playlist.len(), |ui, range| {
                for i in range {
                    let track = &playlist[i];
                    ui.horizontal(|ui| {
                        let marker = if Some(i) == current {
                            if playing { "> " } else { "* " }
                        } else { "  " };
                        let kind = if is_video(&track.path) { "video" } else { "audio" };
                        let dur = track.duration.map(fmt_time).unwrap_or_else(|| "--:--".to_string());
                        let label = format!("{marker}{}. {}  ({kind} \u{b7} {dur})", i + 1, track.title);
                        let resp = ui.selectable_label(Some(i) == current, label);
                        if resp.double_clicked() { double_clicked = Some(i); }
                        else if resp.clicked() { clicked = Some(i); }
                        if ui.small_button("Remove").clicked() { remove = Some(i); }
                    });
                }
            });
            if let Some(i) = double_clicked {
                self.play_index(i);
            } else if let Some(i) = clicked {
                self.current = Some(i);
                if self.playlist[i].duration.is_none() {
                    let path = self.playlist[i].path.clone();
                    self.playlist[i].duration = probe_duration(&path);
                }
            }
            if let Some(i) = remove {
                let was_current = Some(i) == self.current;
                if was_current {
                    self.stop();
                } else if let Some(cur) = self.current {
                    if i < cur {
                        self.current = Some(cur - 1);
                    }
                }
                if i < self.playlist.len() {
                    let removed = self.playlist.remove(i);
                    self.status = format!("Removed {}", removed.title);
                    if was_current {
                        // Keep a selection so Play works on the next track
                        // instead of claiming the playlist is empty.
                        self.current = if self.playlist.is_empty() {
                            None
                        } else {
                            Some(i.min(self.playlist.len() - 1))
                        };
                    }
                }
            }
        });
    }
}

/// Write a 1-second 440 Hz sine WAV so ffprobe has something real to parse.
fn write_test_wav(path: &Path) -> Result<(), String> {
    let sample_rate: u32 = 8000;
    let samples: u32 = sample_rate; // 1 second
    let data_len = samples * 2; // 16-bit mono
    let mut buf: Vec<u8> = Vec::with_capacity(44 + data_len as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    buf.extend_from_slice(&2u16.to_le_bytes()); // block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    for n in 0..samples {
        let t = n as f64 / sample_rate as f64;
        let v = (t * 440.0 * std::f64::consts::TAU).sin() * 8000.0;
        buf.extend_from_slice(&(v as i16).to_le_bytes());
    }
    std::fs::write(path, buf).map_err(|e| e.to_string())
}

fn selftest() -> i32 {
    let has_ffplay = tool_available("ffplay");
    let has_mpv = tool_available("mpv");
    if !tool_available("ffprobe") {
        if has_ffplay || has_mpv {
            println!("PASS-SKIP (playback backend present: {}; ffprobe missing, durations unavailable)", if has_ffplay { "ffplay" } else { "mpv" });
            return 0;
        }
        println!("PASS-SKIP (no ffplay, mpv, or ffprobe on PATH — install ffmpeg or mpv)");
        return 0;
    }
    if !has_ffplay && !has_mpv {
        println!("PASS-SKIP (ffprobe present but no ffplay/mpv playback backend — install ffmpeg or mpv)");
        return 0;
    }
    let wav = std::env::temp_dir().join(format!("chess-media-selftest-{}.wav", std::process::id()));
    let result = write_test_wav(&wav).and_then(|_| {
        probe_duration(&wav)
            .ok_or_else(|| "ffprobe could not parse the generated WAV".to_string())
            .and_then(|d| {
                if (0.9..=1.1).contains(&d) {
                    Ok(d)
                } else {
                    Err(format!("ffprobe duration {d:.3}s, expected ~1.0s"))
                }
            })
    });
    let _ = std::fs::remove_file(&wav);
    match result {
        Ok(d) => {
            println!(
                "PASS (ffprobe parsed generated WAV: {d:.3}s; backend: {})",
                if has_ffplay { "ffplay" } else { "mpv" }
            );
            0
        }
        Err(e) => {
            println!("FAIL: {e}");
            1
        }
    }
}

fn main() {
    let cli = chess_ui::parse_cli(
        "chess-media-player",
        env!("CARGO_PKG_VERSION"),
        "Usage: chess-media-player [FILE|FOLDER ...]\n  --selftest  run built-in checks",
    );
    if cli.selftest {
        std::process::exit(selftest());
    }
    if let Err(e) = run_app("Media Player", [860.0, 640.0], App::new(cli.positional)) {
        eprintln!("media-player: {e}");
        std::process::exit(1);
    }
}
