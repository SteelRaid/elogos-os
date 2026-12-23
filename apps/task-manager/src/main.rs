//! Elogos OS Task Manager — egui/eframe 0.32, shared chess-ui theme.
//! Live CPU/memory graphs (painter polylines), per-core bars, process
//! list from /proc with sort/search/end-task, system info. Refreshes 1s.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use egui::{Color32, RichText};

// ------------------------------------------------------------------ /proc

#[derive(Clone, Default)]
struct CpuTimes {
    total: u64,
    idle: u64,
}

fn parse_cpu_line(line: &str) -> Option<CpuTimes> {
    let mut it = line.split_whitespace();
    let _label = it.next()?;
    let fields: Vec<u64> = it.filter_map(|f| f.parse().ok()).collect();
    if fields.len() < 5 {
        return None;
    }
    // user nice system idle iowait irq softirq steal guest guest_nice
    // (guest already counted in user/nice, so stop at steal = index 7).
    let total: u64 = fields.iter().take(8).sum();
    let idle = fields[3] + fields[4]; // idle + iowait
    Some(CpuTimes { total, idle })
}

fn cpu_percent(prev: &CpuTimes, now: &CpuTimes) -> f32 {
    let total_delta = now.total.saturating_sub(prev.total);
    let idle_delta = now.idle.saturating_sub(prev.idle);
    if total_delta == 0 {
        return 0.0;
    }
    let busy = total_delta.saturating_sub(idle_delta) as f64;
    ((busy / total_delta as f64) * 100.0).clamp(0.0, 100.0) as f32
}

/// (aggregate, per-core) CPU times from /proc/stat.
fn read_cpu_times() -> Option<(CpuTimes, Vec<CpuTimes>)> {
    let text = std::fs::read_to_string("/proc/stat").ok()?;
    let mut agg: Option<CpuTimes> = None;
    let mut cores = Vec::new();
    for line in text.lines() {
        if line.starts_with("cpu ") || line == "cpu" {
            agg = parse_cpu_line(line);
        } else if line.starts_with("cpu")
            && line[3..].chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
        {
            if let Some(t) = parse_cpu_line(line) {
                cores.push(t);
            }
        }
    }
    agg.map(|a| (a, cores))
}

#[derive(Clone, Default)]
struct MemInfo {
    total_kb: u64,
    available_kb: u64,
    free_kb: u64,
    cached_kb: u64,
    swap_total_kb: u64,
    swap_free_kb: u64,
}

impl MemInfo {
    fn used_kb(&self) -> u64 {
        self.total_kb.saturating_sub(self.available_kb)
    }
    fn used_pct(&self) -> f32 {
        if self.total_kb == 0 {
            0.0
        } else {
            (self.used_kb() as f64 / self.total_kb as f64 * 100.0) as f32
        }
    }
}

fn read_meminfo() -> MemInfo {
    let mut m = MemInfo::default();
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return m;
    };
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(key), Some(val)) = (parts.next(), parts.next()) else {
            continue;
        };
        let v: u64 = val.parse().unwrap_or(0);
        match key {
            "MemTotal:" => m.total_kb = v,
            "MemAvailable:" => m.available_kb = v,
            "MemFree:" => m.free_kb = v,
            "Cached:" => m.cached_kb = v,
            "SwapTotal:" => m.swap_total_kb = v,
            "SwapFree:" => m.swap_free_kb = v,
            _ => {}
        }
    }
    if m.available_kb == 0 {
        m.available_kb = m.free_kb + m.cached_kb;
    }
    m
}

fn read_uptime_secs() -> f64 {
    std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse().ok()))
        .unwrap_or(0.0)
}

fn fmt_uptime(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let (d, h, m) = (s / 86_400, (s % 86_400) / 3600, (s % 3600) / 60);
    if d > 0 {
        format!("{}d {}h {}m", d, h, m)
    } else if h > 0 {
        format!("{}h {}m", h, m)
    } else {
        format!("{}m {}s", m, s % 60)
    }
}

fn cpu_model() -> String {
    if let Ok(text) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("model name") {
                if let Some((_, value)) = rest.split_once(':') {
                    let v = value.trim();
                    if !v.is_empty() {
                        return v.to_string();
                    }
                }
            }
        }
    }
    "Unknown CPU".to_string()
}

fn kernel_version() -> String {
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string())
}

fn load_users() -> HashMap<u32, String> {
    let mut map = HashMap::new();
    if let Ok(text) = std::fs::read_to_string("/etc/passwd") {
        for line in text.lines() {
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() >= 3 {
                if let Ok(uid) = fields[2].parse::<u32>() {
                    map.insert(uid, fields[0].to_string());
                }
            }
        }
    }
    map
}

// -------------------------------------------------------------- processes

#[derive(Clone)]
struct Process {
    pid: i32,
    start_time: u64,
    name: String,
    cpu_pct: f32,
    mem_bytes: u64,
    user: String,
    state: String,
    threads: u64,
}

/// Raw per-process sample before CPU% is computed against the last tick.
struct RawProc {
    pid: i32,
    name: String,
    ticks: u64,      // utime + stime
    start_time: u64, // detects pid reuse
    rss_pages: i64,
    uid: u32,
    state: String,
    threads: u64,
}

fn read_raw_process(pid: i32) -> Option<RawProc> {
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    // comm sits in parentheses and may contain spaces or parens itself.
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    if close <= open {
        return None;
    }
    let mut name = stat[open + 1..close].to_string();
    // comm is truncated to 15 chars by the kernel; argv[0] basename is
    // the fuller name (kernel threads have an empty cmdline, keep comm).
    if let Ok(cmdline) = std::fs::read(format!("/proc/{}/cmdline", pid)) {
        if let Some(argv0) = cmdline.split(|b| *b == 0).next() {
            let argv0 = String::from_utf8_lossy(argv0);
            let base = argv0.rsplit(['/', '\\']).next().unwrap_or("").trim();
            if base.len() > name.len() {
                name = base.to_string();
            }
        }
    }
    // Fields after comm: index 0 = state (field 3 overall), so
    // utime(14)->11, stime(15)->12, num_threads(20)->17,
    // starttime(22)->19, rss(24)->21.
    let rest: Vec<&str> = stat[close + 1..].split_whitespace().collect();
    if rest.len() < 22 {
        return None;
    }
    let parse_u = |i: usize| rest.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let state = rest.first().copied().unwrap_or("?").to_string();
    let ticks = parse_u(11) + parse_u(12);
    let threads = parse_u(17);
    let start_time = parse_u(19);
    let rss_pages: i64 = rest.get(21).and_then(|v| v.parse().ok()).unwrap_or(0);

    // Real uid from /proc/<pid>/status ("Uid:\t1000\t1000\t...").
    let mut uid = u32::MAX;
    if let Ok(status) = std::fs::read_to_string(format!("/proc/{}/status", pid)) {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                if let Some(first) = rest.split_whitespace().next() {
                    uid = first.parse().unwrap_or(u32::MAX);
                }
                break;
            }
        }
    }
    Some(RawProc {
        pid,
        name,
        ticks,
        start_time,
        rss_pages,
        uid,
        state,
        threads,
    })
}

fn list_pids() -> Vec<i32> {
    let mut pids = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/proc") {
        for entry in rd.flatten() {
            if let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() {
                pids.push(pid);
            }
        }
    }
    pids
}


// --------------------------------------------------------------- autostart
// Startup tab (like the Windows/WinRust task manager): real XDG
// autostart entries from ~/.config/autostart (user, wins) and
// /etc/xdg/autostart (system). Disabling writes a user override with
// Hidden=true; enabling removes that override (or flips Hidden off in
// a user-owned entry). Nothing is deleted from the system dir.

#[derive(Clone, Debug)]
struct StartupEntry {
    file: String,          // e.g. "chess-welcome.desktop"
    name: String,
    exec: String,
    enabled: bool,
    user_owned: bool,      // entry itself lives in ~/.config/autostart
    overridden: bool,      // a user file shadows a system file
}

fn parse_desktop_entry(text: &str) -> (String, String, bool) {
    let (mut name, mut exec, mut hidden, mut gnome_enabled) =
        (String::new(), String::new(), false, true);
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "Name" if name.is_empty() => name = v.trim().to_string(),
                "Exec" if exec.is_empty() => exec = v.trim().to_string(),
                "Hidden" => hidden = v.trim().eq_ignore_ascii_case("true"),
                "X-GNOME-Autostart-enabled" => {
                    gnome_enabled = !v.trim().eq_ignore_ascii_case("false")
                }
                _ => {}
            }
        }
    }
    (name, exec, !hidden && gnome_enabled)
}

fn autostart_dirs() -> (Option<std::path::PathBuf>, std::path::PathBuf) {
    let user = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|h| std::path::PathBuf::from(h).join(".config"))
        })
        .map(|c| c.join("autostart"));
    (user, std::path::PathBuf::from("/etc/xdg/autostart"))
}

fn read_autostart_dir(dir: &std::path::Path) -> Vec<(String, String, String, bool)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            if !file.ends_with(".desktop") {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(e.path()) {
                let (name, exec, enabled) = parse_desktop_entry(&text);
                out.push((file, name, exec, enabled));
            }
        }
    }
    out
}

fn load_startup_entries() -> Vec<StartupEntry> {
    let (user_dir, sys_dir) = autostart_dirs();
    let sys = read_autostart_dir(&sys_dir);
    let user = user_dir.as_deref().map(read_autostart_dir).unwrap_or_default();
    let mut entries: Vec<StartupEntry> = Vec::new();
    for (file, name, exec, enabled) in &user {
        entries.push(StartupEntry {
            file: file.clone(),
            name: if name.is_empty() { file.clone() } else { name.clone() },
            exec: exec.clone(),
            enabled: *enabled,
            user_owned: true,
            overridden: sys.iter().any(|(f, ..)| f == file),
        });
    }
    for (file, name, exec, enabled) in &sys {
        if user.iter().any(|(f, ..)| f == file) {
            continue; // user override wins (XDG spec)
        }
        entries.push(StartupEntry {
            file: file.clone(),
            name: if name.is_empty() { file.clone() } else { name.clone() },
            exec: exec.clone(),
            enabled: *enabled,
            user_owned: false,
            overridden: false,
        });
    }
    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    entries
}

/// Enable/disable one entry the XDG way. Returns a status message.
fn set_startup_enabled(entry: &StartupEntry, enable: bool) -> Result<String, String> {
    let (user_dir, _) = autostart_dirs();
    let user_dir = user_dir.ok_or("HOME is not set")?;
    let user_file = user_dir.join(&entry.file);
    if enable {
        if entry.overridden {
            // Our Hidden=true override shadows the system entry: remove it.
            std::fs::remove_file(&user_file)
                .map_err(|e| format!("{}: {}", user_file.display(), e))?;
        } else if entry.user_owned {
            // Flip Hidden/X-GNOME-Autostart-enabled off in the user file.
            let text = std::fs::read_to_string(&user_file)
                .map_err(|e| format!("{}: {}", user_file.display(), e))?;
            let fixed: Vec<String> = text
                .lines()
                .filter(|l| {
                    let k = l.split('=').next().unwrap_or("").trim();
                    k != "Hidden" && k != "X-GNOME-Autostart-enabled"
                })
                .map(|l| l.to_string())
                .collect();
            std::fs::write(&user_file, fixed.join("\n") + "\n")
                .map_err(|e| format!("{}: {}", user_file.display(), e))?;
        }
        Ok(format!("{} will start on login.", entry.name))
    } else {
        std::fs::create_dir_all(&user_dir)
            .map_err(|e| format!("{}: {}", user_dir.display(), e))?;
        let body = format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec={}\nHidden=true\nX-GNOME-Autostart-enabled=false\n",
            entry.name, entry.exec
        );
        std::fs::write(&user_file, body)
            .map_err(|e| format!("{}: {}", user_file.display(), e))?;
        Ok(format!("{} won't start on login.", entry.name))
    }
}

// -------------------------------------------------------------------- app

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Processes,
    Performance,
    Startup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Cpu,
    Memory,
    Name,
    Pid,
}

const HISTORY_LEN: usize = 120;
fn page_size() -> u64 {
    // rss is reported in pages; ask the system instead of assuming 4096.
    chess_ui::run_cmd_checked("getconf", &["PAGESIZE"])
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|n| *n >= 1024)
        .unwrap_or(4096)
}

struct TaskManager {
    dark: bool,
    shot: chess_ui::Shot,
    tab: Tab,
    sort: SortKey,
    search: String,
    selected: Option<(i32, u64)>, // (pid, start_time) — pid alone can be reused
    confirm_kill: Option<(i32, String, u64)>,
    sort_asc: bool,
    page_size: u64,
    status: String,
    status_err: bool,

    cpu_pct: f32,
    mem: MemInfo,
    cores_pct: Vec<f32>,
    cpu_hist: Vec<f32>,
    mem_hist: Vec<f32>,
    processes: Vec<Process>,
    uptime_secs: f64,

    prev_cpu: Option<CpuTimes>,
    prev_cores: Vec<CpuTimes>,
    prev_proc_ticks: HashMap<i32, (u64, u64)>, // pid -> (ticks, start_time)
    users: HashMap<u32, String>,
    model: String,
    kernel: String,
    last_refresh: Instant,
    paused: bool,
    visible_cache: Vec<usize>,
    startup: Vec<StartupEntry>,
}

impl TaskManager {
    fn new() -> Self {
        let mut app = Self {
            dark: chess_ui::load_dark(),
            shot: chess_ui::Shot::new(),
            tab: if std::env::var("CHESS_TM_TAB").as_deref() == Ok("startup") {
                Tab::Startup
            } else {
                Tab::Processes
            },
            sort: SortKey::Cpu,
            search: String::new(),
            selected: None,
            confirm_kill: None,
            sort_asc: false,
            page_size: page_size(),
            status: String::new(),
            status_err: false,
            cpu_pct: 0.0,
            mem: MemInfo::default(),
            cores_pct: Vec::new(),
            cpu_hist: Vec::new(),
            mem_hist: Vec::new(),
            processes: Vec::new(),
            uptime_secs: 0.0,
            prev_cpu: None,
            prev_cores: Vec::new(),
            prev_proc_ticks: HashMap::new(),
            users: load_users(),
            model: cpu_model(),
            kernel: kernel_version(),
            last_refresh: Instant::now() - Duration::from_secs(2),
            paused: false,
            visible_cache: Vec::new(),
            startup: load_startup_entries(),
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        self.last_refresh = Instant::now();
        self.mem = read_meminfo();
        self.uptime_secs = read_uptime_secs();

        let mut total_delta: u64 = 0;
        if let Some((agg, cores)) = read_cpu_times() {
            if let Some(prev) = &self.prev_cpu {
                self.cpu_pct = cpu_percent(prev, &agg);
                total_delta = agg.total.saturating_sub(prev.total);
            }
            if self.prev_cores.len() == cores.len() {
                self.cores_pct = cores
                    .iter()
                    .zip(self.prev_cores.iter())
                    .map(|(now, prev)| cpu_percent(prev, now))
                    .collect();
            } else {
                self.cores_pct = vec![0.0; cores.len()];
            }
            self.prev_cpu = Some(agg);
            self.prev_cores = cores;
        }

        self.cpu_hist.push(self.cpu_pct);
        if self.cpu_hist.len() > HISTORY_LEN {
            self.cpu_hist.remove(0);
        }
        self.mem_hist.push(self.mem.used_pct());
        if self.mem_hist.len() > HISTORY_LEN {
            self.mem_hist.remove(0);
        }

        let num_cores = self.cores_pct.len().max(1) as f64;
        let mut new_ticks: HashMap<i32, (u64, u64)> = HashMap::new();
        let mut procs: Vec<Process> = Vec::new();
        for pid in list_pids() {
            let Some(raw) = read_raw_process(pid) else { continue };
            new_ticks.insert(pid, (raw.ticks, raw.start_time));
            // top-style CPU%: 100% = one full core.
            let cpu_pct = match self.prev_proc_ticks.get(&pid) {
                Some(&(prev_ticks, prev_start))
                    if prev_start == raw.start_time && total_delta > 0 =>
                {
                    let delta = raw.ticks.saturating_sub(prev_ticks) as f64;
                    ((delta / total_delta as f64) * 100.0 * num_cores) as f32
                }
                _ => 0.0,
            };
            let user = if raw.uid == u32::MAX {
                "?".to_string()
            } else {
                self.users
                    .get(&raw.uid)
                    .cloned()
                    .unwrap_or_else(|| raw.uid.to_string())
            };
            procs.push(Process {
                pid,
                start_time: raw.start_time,
                name: raw.name,
                cpu_pct: cpu_pct.clamp(0.0, 100.0 * num_cores as f32),
                mem_bytes: (raw.rss_pages.max(0) as u64) * self.page_size,
                user,
                state: raw.state,
                threads: raw.threads,
            });
        }
        self.prev_proc_ticks = new_ticks;
        self.processes = procs;
        if let Some(sel) = self.selected {
            if !self.processes.iter().any(|p| (p.pid, p.start_time) == sel) {
                self.selected = None;
            }
        }
        self.recompute_visible();
    }

    fn recompute_visible(&mut self) {
        let q = self.search.trim().to_lowercase();
        let mut v: Vec<usize> = self.processes.iter().enumerate()
            .filter(|(_, p)| q.is_empty() || p.name.to_lowercase().contains(&q)
                || p.pid.to_string() == q || p.user.to_lowercase().contains(&q))
            .map(|(i, _)| i).collect();
        let procs = &self.processes;
        let asc = self.sort_asc;
        // Pid tie-break keeps equal rows from jittering every second.
        v.sort_by(|&a, &b| {
            let ord = match self.sort {
                SortKey::Cpu => procs[a].cpu_pct.partial_cmp(&procs[b].cpu_pct).unwrap_or(Ordering::Equal),
                SortKey::Memory => procs[a].mem_bytes.cmp(&procs[b].mem_bytes),
                SortKey::Name => procs[a].name.to_lowercase().cmp(&procs[b].name.to_lowercase()),
                SortKey::Pid => procs[a].pid.cmp(&procs[b].pid),
            };
            let ord = if asc { ord } else { ord.reverse() };
            ord.then(procs[a].pid.cmp(&procs[b].pid))
        });
        self.visible_cache = v;
    }

    fn end_task(&mut self, pid: i32, start_time: u64, force: bool) {
        // The confirm dialog can sit open while the process exits and
        // its pid is reused by something else. Verify identity first.
        match read_raw_process(pid) {
            Some(raw) if raw.start_time == start_time => {}
            _ => {
                self.status = format!("Pid {} already exited (or was reused) — nothing killed.", pid);
                self.status_err = true;
                self.selected = None;
                return;
            }
        }
        if pid == std::process::id() as i32 {
            self.status = "That is this app — close the window instead".into();
            self.status_err = true;
            return;
        }
        if pid <= 1 {
            self.status = "Refusing to kill a system process".into();
            self.status_err = true;
            return;
        }
        let sig = if force { "-KILL" } else { "-TERM" };
        let pid_s = pid.to_string();
        match chess_ui::run_cmd_checked("kill", &[sig, &pid_s]) {
            Ok(_) => {
                self.status = format!(
                    "Sent {} to pid {}{}",
                    sig,
                    pid,
                    if pid == std::process::id() as i32 {
                        " (that is this app)"
                    } else {
                        ""
                    }
                );
                self.status_err = false;
                self.selected = None;
            }
            Err(e) => {
                self.status = format!("Could not end pid {}: {}", pid, e.trim());
                self.status_err = true;
            }
        }
    }
}

// ---------------------------------------------------------------------- UI

/// History graph drawn with the egui painter: faint panel, grid lines at
/// 25/50/75%, polyline, filled dot on the latest value. Values are 0-100.
fn graph(ui: &mut egui::Ui, hist: &[f32], color: Color32, height: f32) {
    let f = chess_ui::flat(ui.visuals().dark_mode);
    let width = ui.available_width().max(120.0);
    let (rect, _resp) =
        ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(10),
        f.card,
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(10),
        egui::Stroke::new(1.0, f.border),
        egui::StrokeKind::Inside,
    );
    for frac in [0.25_f32, 0.5, 0.75] {
        let y = rect.bottom() - frac * rect.height();
        painter.line_segment(
            [egui::pos2(rect.left() + 4.0, y), egui::pos2(rect.right() - 4.0, y)],
            egui::Stroke::new(1.0, f.border),
        );
        painter.text(
            egui::pos2(rect.left() + 6.0, y - 2.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{}%", (frac * 100.0) as i32),
            egui::FontId::proportional(10.0),
            f.faint,
        );
    }
    if hist.len() >= 2 {
        let n = hist.len();
        let points: Vec<egui::Pos2> = hist
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let x = rect.left()
                    + 4.0
                    + (i as f32 / (HISTORY_LEN - 1) as f32) * (rect.width() - 8.0)
                    + ((HISTORY_LEN - n) as f32 / (HISTORY_LEN - 1) as f32)
                        * (rect.width() - 8.0);
                let y = rect.bottom()
                    - 4.0
                    - (v.clamp(0.0, 100.0) / 100.0) * (rect.height() - 8.0);
                egui::pos2(x.min(rect.right() - 4.0), y)
            })
            .collect();
        if let Some(last) = points.last().copied() {
            painter.add(egui::Shape::line(points, egui::Stroke::new(2.0, color)));
            painter.circle_filled(last, 3.5, color);
        }
    } else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Collecting data...",
            egui::FontId::proportional(12.0),
            f.weak,
        );
    }
}

fn stat_card(ui: &mut egui::Ui, label: &str, value: String, sub: String, color: Color32) {
    chess_ui::glass_frame(ui).show(ui, |ui| {
        ui.set_min_width(170.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(label).small().weak().strong());
            ui.label(RichText::new(value).size(24.0).strong().color(color));
            ui.label(RichText::new(sub).small().weak());
        });
    });
}

impl eframe::App for TaskManager {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { chess_ui::glass_clear_color(self.dark) }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        chess_ui::apply_theme(ctx, self.dark);
        self.shot.tick(ctx);
        if !self.paused && self.last_refresh.elapsed() >= Duration::from_secs(1) {
            self.refresh();
        }
        // Data changes once a second; repainting 4x/s only burns CPU.
        if !self.paused {
            ctx.request_repaint_after(Duration::from_millis(1000));
        }
        // F5 refresh now; Delete ends the selected task (same confirm
        // dialog as the button; never while typing or confirming).
        let typing = ctx.memory(|m| m.focused().is_some());
        if !typing && self.confirm_kill.is_none() {
            if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
                self.refresh();
            } else if self.tab == Tab::Processes
                && ctx.input(|i| i.key_pressed(egui::Key::Delete))
            {
                if let Some(sel) = self.selected {
                    if sel.0 != std::process::id() as i32 && sel.0 > 1 {
                        if let Some(p) = self.processes.iter().find(|p| (p.pid, p.start_time) == sel) {
                            self.confirm_kill = Some((p.pid, p.name.clone(), p.start_time));
                        }
                    }
                }
            }
        }

        egui::TopBottomPanel::top("tm_top").show(ctx, |ui| {
            chess_ui::flat_header(ui, "Task Manager", "Elogos OS \u{00b7} live CPU, memory and processes", "task-manager", &mut self.dark);
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(self.tab == Tab::Processes, RichText::new("Processes").size(15.0))
                    .clicked()
                {
                    self.tab = Tab::Processes;
                }
                if ui
                    .selectable_label(self.tab == Tab::Performance, RichText::new("Performance").size(15.0))
                    .clicked()
                {
                    self.tab = Tab::Performance;
                }
                if ui
                    .selectable_label(self.tab == Tab::Startup, RichText::new("Startup").size(15.0))
                    .clicked()
                {
                    self.tab = Tab::Startup;
                    self.startup = load_startup_entries();
                }
                ui.separator();
                ui.label(format!("CPU {:.0}%", self.cpu_pct));
                ui.label(format!("Memory {:.0}%", self.mem.used_pct()));
                ui.label(format!("{} processes", self.processes.len()));
                ui.label(format!("Up {}", fmt_uptime(self.uptime_secs)));
            });
        });

        egui::TopBottomPanel::bottom("tm_status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(if self.paused { "Paused" } else { "Refreshes every second" }).small().weak());
                if let Some(sel) = self.selected {
                    if let Some(p) = self.processes.iter().find(|p| (p.pid, p.start_time) == sel) {
                        ui.separator();
                        ui.label(format!(
                            "Selected: {} (pid {}, {:.1}% CPU, {}, {} threads, state {})",
                            p.name,
                            p.pid,
                            p.cpu_pct,
                            chess_ui::fmt_bytes(p.mem_bytes),
                            p.threads,
                            p.state
                        ));
                    }
                }
                if !self.status.is_empty() {
                    ui.separator();
                    let color = if self.status_err {
                        Color32::from_rgb(255, 120, 120)
                    } else {
                        chess_ui::ACCENT
                    };
                    ui.label(RichText::new(&self.status).color(color));
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Processes => self.processes_ui(ui),
            Tab::Performance => self.performance_ui(ui),
            Tab::Startup => self.startup_ui(ui),
        });

        self.confirm_ui(ctx);
    }
}

impl TaskManager {
    fn processes_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Search").weak());
            if ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Name, pid or user")
                    .desired_width(200.0),
            ).changed() { self.recompute_visible(); }
            if !self.search.is_empty() && ui.button("Clear").clicked() {
                self.search.clear();
                self.recompute_visible();
            }
            ui.separator();
            ui.label(RichText::new("Sort by").weak());
            for (key, label) in [
                (SortKey::Cpu, "CPU"),
                (SortKey::Memory, "Memory"),
                (SortKey::Name, "Name"),
                (SortKey::Pid, "PID"),
            ] {
                if ui.selectable_label(self.sort == key, label).clicked() {
                    if self.sort == key {
                        self.sort_asc = !self.sort_asc;
                    } else {
                        self.sort = key;
                        self.sort_asc = matches!(key, SortKey::Name | SortKey::Pid);
                    }
                    self.recompute_visible();
                }
            }
            ui.separator();
            let own_pid = std::process::id() as i32;
            let can_end = self.selected.map(|(pid, _)| pid != own_pid && pid > 1).unwrap_or(false);
            if ui
                .add_enabled(can_end, egui::Button::new("End Task"))
                .clicked()
            {
                if let Some(sel) = self.selected {
                    if let Some(p) = self.processes.iter().find(|p| (p.pid, p.start_time) == sel) {
                        self.confirm_kill = Some((p.pid, p.name.clone(), p.start_time));
                    }
                }
            }
            if ui.button("Refresh now").clicked() {
                self.refresh();
            }
            if ui.button(if self.paused { "Resume" } else { "Pause" }).clicked() {
                self.paused = !self.paused;
            }
        });
        ui.separator();

        let procs = self.visible_cache.clone();
        if procs.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No processes match").size(18.0).weak());
            });
            return;
        }

        let avail = ui.available_width();
        let pid_w = 70.0;
        let cpu_w = 90.0;
        let mem_w = 110.0;
        let user_w = 130.0;
        let name_w = (avail - pid_w - cpu_w - mem_w - user_w - 40.0).max(180.0);

        let mut header_sort: Option<SortKey> = None;
        ui.horizontal(|ui| {
            for (label, w, key) in [
                ("PID", pid_w, Some(SortKey::Pid)),
                ("Name", name_w, Some(SortKey::Name)),
                ("CPU %", cpu_w, Some(SortKey::Cpu)),
                ("Memory", mem_w, Some(SortKey::Memory)),
                ("User", user_w, None),
            ] {
                let arrow = match key {
                    Some(k) if k == self.sort => if self.sort_asc { " ^" } else { " v" },
                    _ => "",
                };
                let resp = chess_ui::header_cell(ui, &format!("{}{}", label, arrow), w);
                if resp.clicked() {
                    header_sort = key;
                }
            }
        });
        if let Some(key) = header_sort {
            if self.sort == key {
                self.sort_asc = !self.sort_asc;
            } else {
                self.sort = key;
                self.sort_asc = matches!(key, SortKey::Name | SortKey::Pid);
            }
            self.recompute_visible();
        }
        ui.separator();

        let mut clicked: Option<(i32, u64)> = None;
        let mut end_request: Option<(i32, String, u64)> = None;
        let processes = &self.processes;
        let selected = self.selected;
        egui::ScrollArea::vertical()
            .id_salt("tm_procs")
            .auto_shrink([false, false])
            .show_rows(ui, 32.0, procs.len(), |ui, range| {
                for &pi in &procs[range] {
                    let p = &processes[pi];
                    let is_sel = selected == Some((p.pid, p.start_time));
                    let own = p.pid == std::process::id() as i32;
                    let name = if own { format!("{} (this app)", p.name) } else { p.name.clone() };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for (idx, (text, w, weak)) in [
                            (p.pid.to_string(), pid_w, true),
                            (name, name_w, false),
                            (format!("{:.1}", p.cpu_pct), cpu_w, false),
                            (chess_ui::fmt_bytes(p.mem_bytes), mem_w, false),
                            (p.user.clone(), user_w, true),
                        ].into_iter().enumerate() {
                            let resp = ui.allocate_ui_with_layout(
                                egui::vec2(w, 32.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| chess_ui::row_label(ui, is_sel, &text, 32.0, weak, 0.0),
                            ).inner;
                            if resp.clicked() { clicked = Some((p.pid, p.start_time)); }
                            if idx == 1 && !own {
                                let (pid, nm, st) = (p.pid, p.name.clone(), p.start_time);
                                resp.context_menu(|ui| {
                                    if ui.button("End Task").clicked() {
                                        end_request = Some((pid, nm.clone(), st));
                                        ui.close_menu();
                                    }
                                });
                            }
                        }
                    });
                }
            });
        if let Some(sel) = clicked {
            self.selected = Some(sel);
        }
        if let Some((pid, name, st)) = end_request {
            self.selected = Some((pid, st));
            self.confirm_kill = Some((pid, name, st));
        }
    }


    fn startup_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let enabled = self.startup.iter().filter(|e| e.enabled).count();
            ui.label(format!(
                "{} program(s) set to start on login, {} enabled",
                self.startup.len(),
                enabled
            ));
            if ui.button("Refresh").clicked() {
                self.startup = load_startup_entries();
            }
        });
        ui.label(
            RichText::new("From ~/.config/autostart and /etc/xdg/autostart. Disabling writes a user override; system entries are never deleted.")
                .small()
                .weak(),
        );
        ui.add_space(6.0);
        if self.startup.is_empty() {
            ui.label(RichText::new("Nothing starts automatically on login.").weak());
            return;
        }
        let mut action: Option<(StartupEntry, bool)> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for entry in &self.startup {
                chess_ui::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&entry.name).strong().size(15.0));
                                let (txt, col) = if entry.enabled {
                                    ("Enabled", Color32::from_rgb(94, 220, 160))
                                } else {
                                    ("Disabled", Color32::from_rgb(160, 160, 160))
                                };
                                ui.label(RichText::new(txt).size(12.0).color(col));
                                ui.label(
                                    RichText::new(if entry.user_owned {
                                        "yours"
                                    } else {
                                        "system"
                                    })
                                    .size(12.0)
                                    .weak(),
                                );
                            });
                            ui.label(RichText::new(&entry.exec).small().weak());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let label = if entry.enabled { "Disable" } else { "Enable" };
                            if ui.button(label).clicked() {
                                action = Some((entry.clone(), !entry.enabled));
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });
        if let Some((entry, enable)) = action {
            match set_startup_enabled(&entry, enable) {
                Ok(msg) => {
                    self.status = msg;
                    self.status_err = false;
                }
                Err(e) => {
                    self.status = e;
                    self.status_err = true;
                }
            }
            self.startup = load_startup_entries();
        }
    }

    fn performance_ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("tm_perf")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    stat_card(
                        ui,
                        "CPU",
                        format!("{:.0}%", self.cpu_pct),
                        format!("{} cores", self.cores_pct.len()),
                        chess_ui::ACCENT,
                    );
                    stat_card(
                        ui,
                        "MEMORY",
                        format!("{:.0}%", self.mem.used_pct()),
                        format!(
                            "{} of {}",
                            chess_ui::fmt_bytes(self.mem.used_kb() * 1024),
                            chess_ui::fmt_bytes(self.mem.total_kb * 1024)
                        ),
                        chess_ui::ACCENT2,
                    );
                    stat_card(
                        ui,
                        "PROCESSES",
                        self.processes.len().to_string(),
                        "running now".to_string(),
                        Color32::from_rgb(200, 200, 200),
                    );
                    stat_card(
                        ui,
                        "UPTIME",
                        fmt_uptime(self.uptime_secs),
                        format!("kernel {}", self.kernel),
                        Color32::from_rgb(200, 200, 200),
                    );
                });
                ui.add_space(10.0);

                ui.label(RichText::new("CPU usage — last 2 minutes").strong());
                graph(ui, &self.cpu_hist, chess_ui::ACCENT, 150.0);
                ui.add_space(8.0);
                ui.label(RichText::new("Memory usage — last 2 minutes").strong());
                graph(ui, &self.mem_hist, chess_ui::ACCENT2, 150.0);
                ui.add_space(10.0);

                if !self.cores_pct.is_empty() {
                    ui.label(RichText::new("Per-core usage").strong());
                    egui::Grid::new("tm_cores")
                        .num_columns(2)
                        .spacing([12.0, 5.0])
                        .show(ui, |ui| {
                            for (i, pct) in self.cores_pct.iter().enumerate() {
                                ui.add_sized([56.0, 18.0], egui::Label::new(format!("Core {}", i)));
                                ui.add(
                                    egui::ProgressBar::new((pct / 100.0).clamp(0.0, 1.0))
                                        .desired_width(320.0)
                                        .text(format!("{:.0}%", pct))
                                        .fill(chess_ui::ACCENT),
                                );
                                ui.end_row();
                            }
                        });
                    ui.add_space(10.0);
                }

                ui.label(RichText::new("System").strong());
                ui.separator();
                egui::Grid::new("tm_sys")
                    .num_columns(2)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        let rows: Vec<(&str, String)> = vec![
                            ("CPU model", self.model.clone()),
                            ("Cores", self.cores_pct.len().to_string()),
                            ("Kernel", self.kernel.clone()),
                            ("Uptime", fmt_uptime(self.uptime_secs)),
                            (
                                "Memory total",
                                chess_ui::fmt_bytes(self.mem.total_kb * 1024),
                            ),
                            (
                                "Memory used",
                                format!(
                                    "{} ({:.0}%)",
                                    chess_ui::fmt_bytes(self.mem.used_kb() * 1024),
                                    self.mem.used_pct()
                                ),
                            ),
                            (
                                "Memory available",
                                chess_ui::fmt_bytes(self.mem.available_kb * 1024),
                            ),
                            (
                                "Cached",
                                chess_ui::fmt_bytes(self.mem.cached_kb * 1024),
                            ),
                            (
                                "Swap",
                                if self.mem.swap_total_kb == 0 {
                                    "none".to_string()
                                } else {
                                    format!(
                                        "{} used of {}",
                                        chess_ui::fmt_bytes(
                                            self.mem
                                                .swap_total_kb
                                                .saturating_sub(self.mem.swap_free_kb)
                                                * 1024,
                                        ),
                                        chess_ui::fmt_bytes(self.mem.swap_total_kb * 1024)
                                    )
                                },
                            ),
                        ];
                        for (k, v) in rows {
                            ui.label(RichText::new(k).weak());
                            ui.label(v);
                            ui.end_row();
                        }
                    });
            });
    }

    fn confirm_ui(&mut self, ctx: &egui::Context) {
        let Some((pid, name, start_time)) = self.confirm_kill.clone() else {
            return;
        };
        let mut keep = true;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            keep = false; // Esc cancels, same as the Cancel button
        }
        let mut kill: Option<bool> = None; // Some(force)
        egui::Window::new("End Task?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(330.0);
                ui.label(format!(
                    "End \"{}\" (pid {})?\nUnsaved work in that program may be lost.",
                    name, pid
                ));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("End Task").clicked() {
                        kill = Some(false);
                        keep = false;
                    }
                    if ui
                        .button(
                            RichText::new("Force Kill")
                                .color(Color32::from_rgb(255, 120, 120)),
                        )
                        .clicked()
                    {
                        kill = Some(true);
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });
        if !keep {
            self.confirm_kill = None;
        }
        if let Some(force) = kill {
            self.end_task(pid, start_time, force);
            self.refresh();
        }
    }
}

// ---------------------------------------------------------------- selftest

fn selftest() -> Result<(), String> {
    let (agg, cores) = read_cpu_times().ok_or("cannot read /proc/stat")?;
    if agg.total == 0 {
        return Err("/proc/stat total is zero".into());
    }
    if cores.is_empty() {
        return Err("no per-core lines in /proc/stat".into());
    }
    let pct = cpu_percent(&agg, &agg);
    if pct != 0.0 {
        return Err("cpu_percent of identical samples must be 0".into());
    }
    let mem = read_meminfo();
    if mem.total_kb == 0 {
        return Err("/proc/meminfo MemTotal is zero".into());
    }
    if read_uptime_secs() <= 0.0 {
        return Err("/proc/uptime not positive".into());
    }
    let pids = list_pids();
    if pids.is_empty() {
        return Err("no processes found in /proc".into());
    }
    let own = std::process::id() as i32;
    let me = read_raw_process(own).ok_or("cannot read own /proc/<pid>/stat")?;
    if me.name.is_empty() {
        return Err("own process name empty".into());
    }
    let parsed = pids.iter().filter(|&&p| read_raw_process(p).is_some()).count();
    if parsed == 0 {
        return Err("no process stat could be parsed".into());
    }
    if kernel_version().is_empty() || cpu_model().is_empty() {
        return Err("kernel/cpu model empty".into());
    }
    // Startup tab: desktop-entry parsing + real autostart read.
    let (n, e, on) = parse_desktop_entry(
        "[Desktop Entry]\nName=Elogos Welcome\nExec=chess-welcome --autostart\nHidden=false\n",
    );
    if n != "Elogos Welcome" || e != "chess-welcome --autostart" || !on {
        return Err("autostart parse (enabled) wrong".into());
    }
    let (_, _, on) = parse_desktop_entry("[Desktop Entry]\nName=X\nExec=x\nHidden=true\n");
    if on {
        return Err("Hidden=true must parse as disabled".into());
    }
    let (_, _, on) =
        parse_desktop_entry("[Desktop Entry]\nName=X\nExec=x\nX-GNOME-Autostart-enabled=false\n");
    if on {
        return Err("X-GNOME-Autostart-enabled=false must parse as disabled".into());
    }
    let startup = load_startup_entries();
    println!("startup entries={}", startup.len());
    println!(
        "cpu cores={} mem_total={} processes={} parsed={} own={} ({})",
        cores.len(),
        chess_ui::fmt_bytes(mem.total_kb * 1024),
        pids.len(),
        parsed,
        me.name,
        own
    );
    Ok(())
}

fn main() {
    let usage = "Usage: chess-task-manager\n  --selftest  run built-in checks";
    let cli = chess_ui::parse_cli("chess-task-manager", env!("CARGO_PKG_VERSION"), usage);
    chess_ui::reject_positional("chess-task-manager", usage, &cli);
    if cli.selftest {
        match selftest() {
            Ok(()) => println!("PASS"),
            Err(e) => {
                eprintln!("FAIL: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(e) = chess_ui::run_app("Task Manager", [1060.0, 700.0], TaskManager::new()) {
        eprintln!("Task Manager: {}", e);
        std::process::exit(1);
    }
}
