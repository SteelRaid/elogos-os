//! Elogos OS Settings 1.7.0 (v23) — 22 pages, full-size window,
//! classic macOS System Settings layout:
//! search + profile sidebar, grouped inset rows, toggles.
//! Heitik's own settings-* icons; original Linux code, see NOTICE.md.
//! Every backend (nmcli, xrandr, pactl, powerprofilesctl, /sys) is optional:
//! failures are shown in the UI, never a crash.

use chess_ui::{apply_theme, fmt_bytes, run_app, run_cmd, Icon, Shot};
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Rect, RichText};

// ---------------------------------------------------------------- helpers

/// Elogos OS release version from /etc/os-release (VERSION_ID),
/// NOT the Settings app version.
fn os_version() -> String {
    std::fs::read_to_string("/etc/os-release").ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("VERSION_ID="))
            .map(|v| v.trim().trim_matches('"').to_string()))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "1.0".to_string())
}
fn read_trim(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn fmt_uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60);
    if d > 0 {
        format!("{}d {}h {}m", d, h, m)
    } else if h > 0 {
        format!("{}h {}m", h, m)
    } else {
        format!("{}m", m)
    }
}

// ------------------------------------------------- macOS-style grouped UI
// Classic System Settings layout (original egui implementation):
// solid sidebar with search + profile on top, grouped inset lists
// with hairline dividers, label-left / value-right rows, green
// toggle switches. No glass, no gradient (no-slop; glass is dock/notch).

struct Pal {
    bg: Color32,
    sidebar: Color32,
    card: Color32,
    border: Color32,
    text: Color32,
    weak: Color32,
    accent: Color32,
    sel: Color32,
    hover: Color32,
    input: Color32,
    track: Color32,
    green: Color32,
}

/// Live liquid-glass state for pal(), refreshed every frame in
/// update() from chess_ui's cache. The old OnceLock froze the palette
/// at first paint while clear_color() re-read the file each call, so
/// toggling Liquid glass left translucent panels over a mismatched
/// clear colour — the desktop ghosted through and scrolling text
/// smeared against the backdrop.
static LIQUID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn pal(dark: bool) -> Pal {
    let liquid = LIQUID.load(std::sync::atomic::Ordering::Relaxed);
    let a = |c: Color32, alpha: u8| if liquid {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
    } else { c };
    if dark {
        Pal {
            // Opaque ground: alpha here let the window behind ghost
            // through the whole app (chess-ui made panel_fill opaque
            // in v29 for the same reason; this palette undid it).
            bg: Color32::from_rgb(28, 28, 34),
            sidebar: Color32::from_rgb(36, 36, 44),
            card: a(Color32::from_rgb(46, 48, 58), 240),
            border: if liquid { Color32::from_rgba_unmultiplied(255,255,255,72) } else { Color32::from_rgb(64,64,68) },
            text: Color32::from_rgb(245, 245, 247),
            weak: Color32::from_rgb(174, 174, 178),
            accent: Color32::from_rgb(10, 132, 255),
            sel: a(Color32::from_rgb(72, 72, 76), 150),
            hover: a(Color32::from_rgb(54, 54, 58), 92),
            input: a(Color32::from_rgb(28, 28, 30), 150),
            track: a(Color32::from_rgb(72, 72, 76), 140),
            green: Color32::from_rgb(48, 209, 88),
        }
    } else {
        Pal {
            bg: Color32::from_rgb(242, 242, 245),
            sidebar: Color32::from_rgb(232, 236, 246),
            card: a(Color32::WHITE, 242),
            border: Color32::from_rgb(216, 216, 221),
            text: Color32::from_rgb(29, 29, 31),
            weak: Color32::from_rgb(110, 110, 115),
            accent: Color32::from_rgb(0, 122, 255),
            sel: a(Color32::from_rgb(190, 214, 248), 170),
            hover: a(Color32::from_rgb(222, 228, 240), 130),
            input: a(Color32::WHITE, 170),
            track: a(Color32::from_rgb(209, 209, 214), 170),
            green: Color32::from_rgb(52, 199, 89),
        }
    }
}

/// Grouped inset list: optional section title above a solid card.
fn group(ui: &mut egui::Ui, dark: bool, title: Option<&str>, body: impl FnOnce(&mut egui::Ui)) {
    let p = pal(dark);
    if let Some(t) = title {
        ui.label(RichText::new(t).size(13.0).strong().color(p.text));
        ui.add_space(6.0);
    }
    egui::Frame::new()
        .fill(p.card)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin { left: 14, right: 14, top: 4, bottom: 4 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            body(ui);
        });
    ui.add_space(20.0);
}

fn divider(ui: &mut egui::Ui, dark: bool) {
    let p = pal(dark);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, p.border);
}

/// Label left, value right (weak), 38px row.
fn kv_row(ui: &mut egui::Ui, dark: bool, key: &str, value: &str) {
    let p = pal(dark);
    ui.horizontal(|ui| {
        ui.set_min_height(38.0);
        ui.label(RichText::new(key).size(13.5).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.set_max_width(430.0);
            ui.label(RichText::new(value).size(13.5).color(p.weak));
        });
    });
}

/// Full-width navigation row inside a group: icon, label, value, chevron.
fn nav_row(ui: &mut egui::Ui, dark: bool, icon: &str, label: &str, value: &str) -> bool {
    let p = pal(dark);
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 46.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), p.hover);
    }
    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 15.0, rect.center().y), egui::vec2(30.0, 30.0));
    chess_ui::draw_app_icon(ui, icon_rect, icon);
    let painter = ui.painter();
    painter.text(egui::pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER, label,
        FontId::new(13.5, FontFamily::Proportional), p.text);
    painter.text(egui::pos2(rect.right() - 4.0, rect.center().y),
        Align2::RIGHT_CENTER, "\u{203a}",
        FontId::new(20.0, FontFamily::Proportional), p.weak);
    if !value.is_empty() {
        painter.text(egui::pos2(rect.right() - 22.0, rect.center().y),
            Align2::RIGHT_CENTER, value,
            FontId::new(13.5, FontFamily::Proportional), p.weak);
    }
    resp.clicked()
}

/// macOS toggle switch (green on, grey off). Returns true if changed.
fn toggle(ui: &mut egui::Ui, dark: bool, on: &mut bool) -> bool {
    let p = pal(dark);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(42.0, 25.0), egui::Sense::click());
    let fill = if *on { p.green } else { p.track };
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    // Knob slides (160ms) instead of teleporting.
    let target = if *on { 1.0 } else { 0.0 };
    let t = ui.ctx().animate_value_with_time(
        ui.id().with("toggle-knob"), target, 0.16);
    let cx = rect.left() + 13.0 + t * (rect.width() - 26.0);
    ui.painter().circle_filled(egui::pos2(cx, rect.center().y), 10.5, Color32::WHITE);
    ui.painter().circle_stroke(egui::pos2(cx, rect.center().y), 10.5,
        egui::Stroke::new(0.5_f32, Color32::from_black_alpha(40)));
    if resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

fn toggle_row(ui: &mut egui::Ui, dark: bool, label: &str, on: &mut bool) -> bool {
    let p = pal(dark);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.set_min_height(42.0);
        ui.label(RichText::new(label).size(13.5).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = toggle(ui, dark, on);
        });
    });
    changed
}

/// Segmented control; returns clicked index.
fn segmented(ui: &mut egui::Ui, dark: bool, options: &[&str], selected: usize) -> Option<usize> {
    let p = pal(dark);
    let mut clicked = None;
    egui::Frame::new()
        .fill(if dark { Color32::from_rgb(32, 32, 35) } else { Color32::from_rgb(233, 233, 238) })
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (i, opt) in options.iter().enumerate() {
                    let w = (opt.len() as f32 * 7.5 + 28.0).max(72.0);
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 26.0), egui::Sense::click());
                    if i == selected {
                        ui.painter().rect_filled(rect, CornerRadius::same(6),
                            if dark { Color32::from_rgb(88, 88, 94) } else { Color32::WHITE });
                        ui.painter().rect_stroke(rect, CornerRadius::same(6),
                            egui::Stroke::new(0.5_f32, p.border), egui::StrokeKind::Inside);
                    }
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, *opt,
                        FontId::new(13.0, FontFamily::Proportional), p.text);
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                }
            });
        });
    clicked
}

/// Thin usage bar (track + accent fill).
fn usage_bar(ui: &mut egui::Ui, dark: bool, frac: f32) {
    let p = pal(dark);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 7.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), p.track);
    let w = rect.width() * frac.clamp(0.0, 1.0);
    if w > 6.0 {
        let fill = Rect::from_min_size(rect.min, egui::vec2(w, rect.height()));
        ui.painter().rect_filled(fill, CornerRadius::same(3), p.accent);
    }
}

fn footnote(ui: &mut egui::Ui, dark: bool, text: &str) {
    if !text.is_empty() {
        let p = pal(dark);
        ui.label(RichText::new(text).size(12.5).color(p.weak));
        ui.add_space(14.0);
    }
}

fn status_line(ui: &mut egui::Ui, status: &str) {
    footnote(ui, ui.visuals().dark_mode, status);
}

/// Slider row: label left, mac-style slider (accent fill, white knob),
/// percent right. Returns true when the value should be applied
/// (drag released or track clicked) — same semantics as before.
fn slider_row(ui: &mut egui::Ui, dark: bool, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) -> bool {
    let p = pal(dark);
    let mut apply = false;
    ui.horizontal(|ui| {
        ui.set_min_height(44.0);
        ui.allocate_ui_with_layout(egui::vec2(96.0, 44.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| { ui.label(RichText::new(label).size(13.5).color(p.text)); });
        let w = (ui.available_width() - 64.0).max(120.0);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), egui::Sense::click_and_drag());
        let (lo, hi) = (*range.start(), *range.end());
        let frac = ((*value - lo) / (hi - lo)).clamp(0.0, 1.0);
        let track = Rect::from_center_size(rect.center(), egui::vec2(rect.width() - 20.0, 5.0));
        ui.painter().rect_filled(track, CornerRadius::same(2), p.track);
        let fill_w = track.width() * frac;
        if fill_w > 4.0 {
            let fill = Rect::from_min_size(track.min, egui::vec2(fill_w, track.height()));
            ui.painter().rect_filled(fill, CornerRadius::same(2), p.accent);
        }
        let knob = egui::pos2(track.left() + fill_w, rect.center().y);
        ui.painter().circle_filled(knob, 10.0, Color32::WHITE);
        ui.painter().circle_stroke(knob, 10.0,
            egui::Stroke::new(0.5_f32, Color32::from_black_alpha(70)));
        if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let f = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
                *value = lo + f * (hi - lo);
            }
        }
        if resp.drag_stopped() || resp.clicked() {
            apply = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(format!("{}%", value.round() as i32)).size(13.5).color(p.weak));
        });
    });
    apply
}

// ------------------------------------------------------------------- data

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Wifi,
    Bluetooth,
    Display,
    Sound,
    Power,
    Appearance,
    Storage,
    About,
    Wallpaper,
    Dock,
    Notifications,
    Battery,
    Keyboard,
    Mouse,
    DateTime,
    Language,
    Privacy,
    Users,
    Accessibility,
    Apps,
    Update,
}

impl Page {
    fn is_extra(self) -> bool {
        matches!(self, Page::Bluetooth | Page::Wallpaper | Page::Dock
            | Page::Notifications | Page::Battery | Page::Keyboard
            | Page::Mouse | Page::DateTime | Page::Language | Page::Privacy
            | Page::Users | Page::Accessibility | Page::Apps | Page::Update)
    }
}

#[derive(Clone)]
struct WifiNet {
    ssid: String,
    signal: i32,
    security: String,
    in_use: bool,
}

/// Split an `nmcli -t` line on unescaped ':' (nmcli escapes ':' as '\:').
fn split_nmcli(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            ':' => fields.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    fields.push(cur);
    fields
}

fn parse_wifi(output: &str) -> Vec<WifiNet> {
    let mut nets: Vec<WifiNet> = Vec::new();
    for line in output.lines() {
        let f = split_nmcli(line);
        if f.len() < 4 {
            continue;
        }
        let ssid = f[1].trim().to_string();
        if ssid.is_empty() {
            continue; // hidden network
        }
        let net = WifiNet {
            in_use: f[0].trim() == "*",
            ssid,
            signal: f[2].trim().parse().unwrap_or(0),
            security: {
                let s = f[3].trim();
                if s.is_empty() || s == "--" { "Open".to_string() } else { s.to_string() }
            },
        };
        // De-duplicate by SSID, keeping the strongest / connected entry.
        // A connected entry must never be replaced by a stronger
        // not-connected AP with the same SSID (that lost "(connected)").
        if let Some(old) = nets.iter_mut().find(|n| n.ssid == net.ssid) {
            if (net.in_use && !old.in_use) || (net.in_use == old.in_use && net.signal > old.signal) {
                *old = net;
            }
        } else {
            nets.push(net);
        }
    }
    nets.sort_by(|a, b| b.in_use.cmp(&a.in_use).then(b.signal.cmp(&a.signal)));
    nets
}

#[derive(Clone)]
struct Battery {
    name: String,
    capacity: Option<i32>,
    status: String,
}

struct SysInfo {
    kernel: String,
    hostname: String,
    cpu: String,
    cores: usize,
    mem_total: u64,
    mem_avail: u64,
    disk_total: u64,
    disk_used: u64,
    uptime: u64,
    desktop: String,
    session: String,
}

fn load_sysinfo() -> SysInfo {
    let cpuinfo = read_trim("/proc/cpuinfo").unwrap_or_default();
    let cpu = cpuinfo
        .lines()
        .find_map(|l| l.strip_prefix("model name"))
        .and_then(|l| l.split(':').nth(1))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown CPU".to_string());
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);

    let meminfo = read_trim("/proc/meminfo").unwrap_or_default();
    let mem_kb = |key: &str| -> u64 {
        meminfo
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .and_then(|l| l.split_whitespace().next())
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0)
            * 1024
    };

    let (mut disk_total, mut disk_used) = (0u64, 0u64);
    if let Ok(out) = chess_ui::run_cmd_checked("df", &["-B1", "-P", "/"]) {
        if let Some(line) = out.lines().nth(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() >= 3 {
                disk_total = f[1].parse().unwrap_or(0);
                disk_used = f[2].parse().unwrap_or(0);
            }
        }
    }

    SysInfo {
        kernel: read_trim("/proc/sys/kernel/osrelease")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "unknown".to_string()),
        hostname: read_trim("/proc/sys/kernel/hostname")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "elogos".to_string()),
        cpu,
        cores,
        mem_total: mem_kb("MemTotal:"),
        mem_avail: mem_kb("MemAvailable:"),
        disk_total,
        disk_used,
        uptime: read_trim("/proc/uptime")
            .and_then(|s| s.split_whitespace().next().map(|v| v.to_string()))
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| v as u64)
            .unwrap_or(0),
        desktop: std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "Elogos OS".to_string()),
        session: std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".to_string()),
    }
}

/// Parse `xrandr` output: (connected output, its modes, current mode).
/// Prefers the primary output — taking the first connected one could
/// change the resolution of the wrong monitor on multi-display setups.
fn parse_xrandr(output: &str) -> (Option<String>, Vec<String>, Option<String>) {
    // (name, primary, modes, current)
    let mut outputs: Vec<(String, bool, Vec<String>, Option<String>)> = Vec::new();
    let mut active: Option<usize> = None;
    for line in output.lines() {
        if !line.starts_with(char::is_whitespace) {
            let mut parts = line.split_whitespace();
            let name = parts.next().unwrap_or("");
            let state = parts.next().unwrap_or("");
            if state == "connected" && !name.is_empty() {
                let primary = line.split_whitespace().any(|w| w == "primary");
                outputs.push((name.to_string(), primary, Vec::new(), None));
                active = Some(outputs.len() - 1);
            } else {
                active = None;
            }
        } else if let Some((_, _, modes, current)) = active.and_then(|i| outputs.get_mut(i)) {
            if let Some(mode) = line.split_whitespace().next() {
                if mode.contains('x') && mode.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                    if line.contains('*') {
                        *current = Some(mode.to_string());
                    }
                    if !modes.iter().any(|m| m == mode) {
                        modes.push(mode.to_string());
                    }
                }
            }
        }
    }
    let chosen = outputs
        .iter()
        .position(|(_, primary, modes, _)| *primary && !modes.is_empty())
        .or_else(|| outputs.iter().position(|(_, _, modes, _)| !modes.is_empty()))
        .or_else(|| if outputs.is_empty() { None } else { Some(0) });
    match chosen {
        Some(i) => {
            let (name, _, modes, current) = outputs.into_iter().nth(i).unwrap();
            (Some(name), modes, current)
        }
        None => (None, Vec::new(), None),
    }
}

/// Parse `powerprofilesctl` list output into profile names.
/// Driver lines are indented deeper ("    CpuDriver: ...") and were
/// previously offered as profiles; setting them always failed.
fn parse_profiles(output: &str) -> Vec<String> {
    let mut profiles = Vec::new();
    for line in output.lines() {
        let indent = line.len() - line.trim_start().len();
        if indent > 2 {
            continue;
        }
        let t = line.trim().trim_start_matches('*').trim();
        if let Some((name, _)) = t.split_once(':') {
            let name = name.trim();
            if !name.is_empty()
                && !name.contains(char::is_whitespace)
                && !profiles.iter().any(|p: &String| p == name)
            {
                profiles.push(name.to_string());
            }
        }
    }
    profiles
}

// -------------------------------------------------------------------- app

struct SettingsApp {
    dark: bool,
    shot: Shot,
    page: Page,

    // Wi-Fi
    wifi_loaded: bool,
    wifi: Vec<WifiNet>,
    wifi_status: String,
    wifi_selected: String,
    wifi_password: String,
    wifi_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,

    // Display
    display_loaded: bool,
    backlight: Option<String>,
    brightness_max: u64,
    brightness_pct: f32,
    display_status: String,
    output: Option<String>,
    resolutions: Vec<String>,
    selected_res: String,
    current_res: Option<String>,

    // Sound
    sound_loaded: bool,
    volume_pct: f32,
    muted: bool,
    sinks: Vec<(String, String)>, // (pactl name, description)
    sound_status: String,

    // Power
    power_loaded: bool,
    batteries: Vec<Battery>,
    ac_online: Option<bool>,
    profile: String,
    profiles: Vec<String>,
    power_status: String,
    about_status: String,

    sys: SysInfo,
    search: String,
    appearance_status: String,
    prev_page: Page,
    // v23 extra pages
    extra_rows: Vec<(String, String, String)>,
    extra_status: String,
    extra_loaded: Option<Page>,
    wallpapers: Vec<String>,
    page_changed_at: std::time::Instant,
    maximized_sent: bool,
    maximize_frames: u32,
}

impl SettingsApp {
    fn new() -> Self {
        SettingsApp {
            dark: chess_ui::load_dark(),
            shot: Shot::new(),
            page: match std::env::var("CHESS_SETTINGS_PAGE").as_deref() {
                Ok("display") => Page::Display,
                Ok("sound") => Page::Sound,
                Ok("power") => Page::Power,
                Ok("network") | Ok("wifi") => Page::Wifi,
                Ok("general") => Page::Home,
                Ok("appearance") => Page::Appearance,
                Ok("storage") => Page::Storage,
                Ok("about") => Page::About,
                Ok("bluetooth") => Page::Bluetooth,
                Ok("wallpaper") => Page::Wallpaper,
                Ok("dock") => Page::Dock,
                Ok("notifications") => Page::Notifications,
                Ok("battery") => Page::Battery,
                Ok("keyboard") => Page::Keyboard,
                Ok("mouse") => Page::Mouse,
                Ok("datetime") | Ok("date-time") => Page::DateTime,
                Ok("language") => Page::Language,
                Ok("privacy") => Page::Privacy,
                Ok("users") => Page::Users,
                Ok("accessibility") => Page::Accessibility,
                Ok("apps") => Page::Apps,
                Ok("update") => Page::Update,
                _ => Page::Home,
            },
            wifi_loaded: false,
            wifi: Vec::new(),
            wifi_status: String::new(),
            wifi_selected: String::new(),
            wifi_password: String::new(),
            wifi_rx: None,
            display_loaded: false,
            backlight: None,
            brightness_max: 0,
            brightness_pct: 70.0,
            display_status: String::new(),
            output: None,
            resolutions: Vec::new(),
            selected_res: String::new(),
            current_res: None,
            sound_loaded: false,
            volume_pct: 50.0,
            muted: false,
            sinks: Vec::new(),
            sound_status: String::new(),
            power_loaded: false,
            batteries: Vec::new(),
            ac_online: None,
            profile: String::new(),
            profiles: Vec::new(),
            power_status: String::new(),
            about_status: String::new(),
            sys: load_sysinfo(),
            search: std::env::var("CHESS_SETTINGS_SEARCH").unwrap_or_default(),
            appearance_status: String::new(),
            prev_page: Page::Home,
            extra_rows: Vec::new(),
            extra_status: String::new(),
            extra_loaded: None,
            wallpapers: Vec::new(),
            page_changed_at: std::time::Instant::now(),
            maximized_sent: false,
            maximize_frames: 0,
        }
    }

    // ------------------------------------------------------------ loaders

    fn load_wifi(&mut self, rescan: bool) {
        self.wifi_loaded = true;
        if rescan {
            let _ = run_cmd("nmcli", &["device", "wifi", "rescan"]);
        }
        match chess_ui::run_cmd_checked("nmcli", &["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list"]) {
            Ok(out) => {
                self.wifi = parse_wifi(&out);
                self.wifi_status = if self.wifi.is_empty() {
                    "No Wi-Fi networks found. Try Scan again.".to_string()
                } else {
                    format!("{} network(s) found.", self.wifi.len())
                };
            }
            Err(e) => {
                self.wifi.clear();
                self.wifi_status = format!("NetworkManager not available: {}", e.trim());
            }
        }
    }

    fn connect_wifi(&mut self) {
        // Runs on a thread: nmcli connect can take ~30s and used to freeze
        // the whole GUI. The password is fed on stdin via --ask instead
        // of argv, where any local user could read it from `ps`.
        if self.wifi_rx.is_some() {
            return;
        }
        let ssid = self.wifi_selected.clone();
        if ssid.is_empty() {
            self.wifi_status = "Select a network first.".to_string();
            return;
        }
        let password = std::mem::take(&mut self.wifi_password);
        let (tx, rx) = std::sync::mpsc::channel();
        self.wifi_rx = Some(rx);
        self.wifi_status = format!("Connecting to {}...", ssid);
        std::thread::spawn(move || {
            use std::io::Write;
            let mut cmd = std::process::Command::new("nmcli");
            if password.is_empty() {
                cmd.args(["device", "wifi", "connect", &ssid]);
            } else {
                cmd.args(["--ask", "device", "wifi", "connect", &ssid])
                    .stdin(std::process::Stdio::piped());
            }
            let result = (|| -> Result<String, String> {
                let mut child = cmd
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .spawn()
                    .map_err(|e| format!("nmcli: {e}"))?;
                if !password.is_empty() {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = writeln!(stdin, "{}", password);
                    }
                }
                let out = child.wait_with_output().map_err(|e| e.to_string())?;
                if out.status.success() {
                    let msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    Ok(if msg.is_empty() { format!("Connected to {}.", ssid) } else { msg })
                } else {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    Err(if err.is_empty() {
                        format!("nmcli exited with {}", out.status)
                    } else {
                        err
                    })
                }
            })();
            let _ = tx.send(result);
        });
    }

    fn poll_wifi(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.wifi_rx else { return };
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
        match rx.try_recv() {
            Ok(Ok(msg)) => {
                self.wifi_rx = None;
                self.load_wifi(false);
                self.wifi_status = msg;
            }
            Ok(Err(e)) => {
                self.wifi_rx = None;
                self.wifi_status = format!("Could not connect: {}", e.trim());
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.wifi_rx = None;
                self.wifi_status = "Connection attempt stopped unexpectedly.".to_string();
            }
        }
    }

    fn load_display(&mut self) {
        self.display_loaded = true;
        // Backlight: first device under /sys/class/backlight with a max.
        self.backlight = None;
        if let Ok(entries) = std::fs::read_dir("/sys/class/backlight") {
            let mut names: Vec<String> = entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            names.sort();
            for name in names {
                let base = format!("/sys/class/backlight/{}", name);
                let max: u64 = read_trim(&format!("{}/max_brightness", base))
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                if max > 0 {
                    let cur: u64 = read_trim(&format!("{}/brightness", base))
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                    self.brightness_max = max;
                    self.brightness_pct = (cur as f32 / max as f32 * 100.0).clamp(1.0, 100.0);
                    self.backlight = Some(name);
                    break;
                }
            }
        }
        if self.backlight.is_none() {
            // Fall back to brightnessctl if present.
            if let Ok(out) = chess_ui::run_cmd_checked("brightnessctl", &["-m"]) {
                // name,class,current,percent,max — only class "backlight";
                // the first device can be a keyboard LED.
                for line in out.lines() {
                let f: Vec<&str> = line.trim().split(',').collect();
                if f.len() >= 5 && f[1] == "backlight" {
                    self.backlight = Some(f[0].to_string());
                    self.brightness_pct =
                        f[3].trim_end_matches('%').parse::<f32>().unwrap_or(70.0).clamp(1.0, 100.0);
                    self.brightness_max = f[4].parse().unwrap_or(0);
                    break;
                }
                }
            }
        }

        match chess_ui::run_cmd_checked("xrandr", &[]) {
            Ok(out) => {
                let (output, modes, current) = parse_xrandr(&out);
                self.output = output;
                self.resolutions = modes;
                self.current_res = current.clone();
                if let Some(c) = current {
                    self.selected_res = c;
                } else if let Some(first) = self.resolutions.first() {
                    self.selected_res = first.clone();
                }
                if self.output.is_none() {
                    self.display_status =
                        "No connected display reported by xrandr (normal on Wayland).".to_string();
                }
            }
            Err(e) => {
                self.output = None;
                self.resolutions.clear();
                self.display_status = format!(
                    "Resolution list unavailable (xrandr: {}). On Wayland/KDE use the compositor display settings.",
                    e.trim()
                );
            }
        }
    }

    fn apply_brightness(&mut self) {
        let pct = self.brightness_pct.round().clamp(1.0, 100.0);
        // 1) Direct sysfs write (works when udev rules grant access).
        if let Some(name) = self.backlight.clone() {
            if self.brightness_max > 0 {
                let raw = ((pct / 100.0) * self.brightness_max as f32).round().max(1.0) as u64;
                let path = format!("/sys/class/backlight/{}/brightness", name);
                if std::fs::write(&path, raw.to_string()).is_ok() {
                    self.display_status = format!("Brightness set to {}%.", pct as i32);
                    return;
                }
            }
        }
        // 2) brightnessctl fallback, addressed to the backlight device
        // (without -d it can set a keyboard LED instead).
        let arg = format!("{}%", pct as i32);
        let result = match &self.backlight {
            Some(name) => chess_ui::run_cmd_checked("brightnessctl", &["-d", name, "set", &arg]),
            None => chess_ui::run_cmd_checked("brightnessctl", &["set", &arg]),
        };
        match result {
            Ok(_) => self.display_status = format!("Brightness set to {}%.", pct as i32),
            Err(e) => {
                self.display_status = format!(
                    "Could not set brightness ({}). The backlight device may need udev permissions or brightnessctl.",
                    e.trim()
                )
            }
        }
    }

    fn apply_resolution(&mut self) {
        let (Some(output), mode) = (self.output.clone(), self.selected_res.clone()) else {
            self.display_status = "No display / resolution selected.".to_string();
            return;
        };
        if mode.is_empty() {
            self.display_status = "Select a resolution first.".to_string();
            return;
        }
        match chess_ui::run_cmd_checked("xrandr", &["--output", &output, "--mode", &mode]) {
            Ok(_) => {
                self.current_res = Some(mode.clone());
                self.display_status = format!("{} set to {}.", output, mode);
            }
            Err(e) => self.display_status = format!("xrandr failed: {}", e.trim()),
        }
    }

    fn load_sound(&mut self) {
        self.sound_loaded = true;
        match chess_ui::run_cmd_checked("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]) {
            Ok(out) => {
                // "Volume: front-left: 32768 /  50% / -18.06 dB, ..."
                if let Some(pct) = out
                    .split('%')
                    .next()
                    .and_then(|s| s.split_whitespace().last())
                    .and_then(|v| v.parse::<f32>().ok())
                {
                    self.volume_pct = pct.clamp(0.0, 100.0);
                }
                self.sound_status = "Output device ready.".to_string();
            }
            Err(e) => {
                self.sound_status = format!(
                    "Sound server not available (pactl: {}). PipeWire/PulseAudio may not be running.",
                    e.trim()
                );
                self.sinks.clear();
                return;
            }
        }
        if let Ok(out) = chess_ui::run_cmd_checked("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]) {
            self.muted = out.to_lowercase().contains("yes");
        }
        self.sinks.clear();
        // Full sink list for human descriptions, not just internal names.
        if let Ok(out) = chess_ui::run_cmd_checked("pactl", &["list", "sinks"]) {
            let mut name = String::new();
            for line in out.lines() {
                let t = line.trim();
                if let Some(v) = t.strip_prefix("Name:") {
                    name = v.trim().to_string();
                } else if let Some(v) = t.strip_prefix("Description:") {
                    if !name.is_empty() {
                        self.sinks.push((name.clone(), v.trim().to_string()));
                    }
                }
            }
        }
        if self.sinks.is_empty() {
            if let Ok(out) = chess_ui::run_cmd_checked("pactl", &["list", "short", "sinks"]) {
                for line in out.lines() {
                    let f: Vec<&str> = line.split('\t').collect();
                    if f.len() >= 2 {
                        self.sinks.push((f[1].to_string(), f[1].to_string()));
                    }
                }
            }
        }
    }

    fn apply_volume(&mut self) {
        let arg = format!("{}%", self.volume_pct.round().clamp(0.0, 100.0) as i32);
        match chess_ui::run_cmd_checked("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &arg]) {
            Ok(_) => self.sound_status = format!("Volume set to {}.", arg),
            Err(e) => self.sound_status = format!("Could not set volume: {}", e.trim()),
        }
    }

    fn toggle_mute(&mut self) {
        match chess_ui::run_cmd_checked("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "toggle"]) {
            Ok(_) => {
                self.muted = !self.muted;
                self.sound_status = if self.muted { "Output muted.".into() } else { "Output unmuted.".into() };
            }
            Err(e) => self.sound_status = format!("Could not change mute: {}", e.trim()),
        }
    }

    fn load_power(&mut self) {
        self.power_loaded = true;
        self.batteries.clear();
        self.ac_online = None;
        if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
            let mut names: Vec<String> = entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            names.sort();
            for name in names {
                let base = format!("/sys/class/power_supply/{}", name);
                let kind = read_trim(&format!("{}/type", base)).unwrap_or_default();
                match kind.as_str() {
                    "Battery" => self.batteries.push(Battery {
                        name,
                        capacity: read_trim(&format!("{}/capacity", base))
                            .and_then(|s| s.parse().ok()),
                        status: read_trim(&format!("{}/status", base))
                            .unwrap_or_else(|| "Unknown".to_string()),
                    }),
                    "Mains" | "USB" | "USB_C" => {
                        // Any online supply wins (multiple chargers/ports).
                        let online = read_trim(&format!("{}/online", base))
                            .map(|s| s.trim() == "1")
                            .unwrap_or(false);
                        self.ac_online = Some(self.ac_online.unwrap_or(false) || online);
                    }
                    _ => {}
                }
            }
        }

        self.profiles.clear();
        self.profile.clear();
        if let Ok(out) = chess_ui::run_cmd_checked("powerprofilesctl", &["get"]) {
            self.profile = out.trim().to_string();
        }
        if let Ok(out) = chess_ui::run_cmd_checked("powerprofilesctl", &[]) {
            self.profiles = parse_profiles(&out);
        }
        if self.profiles.is_empty() {
            self.power_status =
                "power-profiles-daemon not available; battery info above is read directly from the kernel."
                    .to_string();
        } else if self.power_status.is_empty() {
            self.power_status = format!("Active profile: {}.", self.profile);
        }
    }

    fn set_profile(&mut self, profile: &str) {
        match chess_ui::run_cmd_checked("powerprofilesctl", &["set", profile]) {
            Ok(_) => {
                self.profile = profile.to_string();
                self.power_status = format!("Power profile set to {}.", profile);
            }
            Err(e) => self.power_status = format!("Could not set profile: {}", e.trim()),
        }
    }

    // --------------------------------------------------------------- pages

    // --------------------------------------------------------------- pages

    fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
        self.appearance_status = if chess_ui::save_dark(dark) {
            format!("{} theme saved for all Elogos apps.", if dark { "Dark" } else { "Light" })
        } else {
            "Theme changed here, but could not be saved (HOME not writable?).".into()
        };
    }

    fn home_ui(&mut self, ui: &mut egui::Ui) {
        // General is a launcher only: hero + one nav list. Device
        // facts live on About, disk/memory on Storage, the Dark Mode
        // switch on Appearance — this page used to repeat all three
        // (kv group + toggle + two overlapping nav groups).
        let dark = self.dark;
        let disk_free = self.sys.disk_total.saturating_sub(self.sys.disk_used);
        let hostname = self.sys.hostname.clone();
        let free = if self.sys.disk_total > 0 { fmt_bytes(disk_free) } else { "unknown".into() };
        let theme = if dark { "Dark" } else { "Light" };
        let mut goto: Option<Page> = None;
        group(ui, dark, None, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(54.0, 54.0), egui::Sense::hover());
                chess_ui::draw_app_icon(ui, rect, "chess-os");
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    let p = pal(dark);
                    ui.label(RichText::new(format!("Elogos OS {}", os_version())).size(19.0).strong().color(p.text));
                    ui.label(RichText::new(format!("{} \u{00b7} {} free \u{00b7} {} theme", hostname, free, theme))
                        .size(12.5).color(p.weak));
                });
            });
        });
        group(ui, dark, None, |ui| {
            if nav_row(ui, dark, "settings-about", "About", &hostname) { goto = Some(Page::About); }
            divider(ui, dark);
            if nav_row(ui, dark, "settings-storage", "Storage", &free) { goto = Some(Page::Storage); }
            divider(ui, dark);
            if nav_row(ui, dark, "settings-appearance", "Appearance", theme) { goto = Some(Page::Appearance); }
            divider(ui, dark);
            if nav_row(ui, dark, "settings-network", "Network", "") { goto = Some(Page::Wifi); }
            divider(ui, dark);
            if nav_row(ui, dark, "settings-display", "Display", "") { goto = Some(Page::Display); }
            divider(ui, dark);
            if nav_row(ui, dark, "settings-sound", "Sound", "") { goto = Some(Page::Sound); }
            divider(ui, dark);
            if nav_row(ui, dark, "settings-wallpaper", "Wallpaper", "") { goto = Some(Page::Wallpaper); }
            divider(ui, dark);
            if nav_row(ui, dark, "settings-dock", "Dock & Notch", "") { goto = Some(Page::Dock); }
            divider(ui, dark);
            if nav_row(ui, dark, "updater", "Software Update", "") { goto = Some(Page::Update); }
        });
        if let Some(page) = goto {
            self.sys = load_sysinfo();
            self.page = page;
        }
    }

    fn page_wifi(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let mut rescan = false;
        let mut connect = false;
        let nets = self.wifi.clone();
        let connected = nets.iter().find(|n| n.in_use).map(|n| n.ssid.clone());
        group(ui, dark, Some("Wi-Fi"), |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(42.0);
                let p = pal(dark);
                ui.label(RichText::new("Status").size(13.5).color(p.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Scan").clicked() { rescan = true; }
                    ui.label(RichText::new(connected.as_deref().unwrap_or("Not connected"))
                        .size(13.5).color(p.weak));
                });
            });
        });
        let mut select: Option<String> = None;
        group(ui, dark, Some("Available Networks"), |ui| {
            let p = pal(dark);
            if nets.is_empty() {
                ui.horizontal(|ui| {
                    ui.set_min_height(42.0);
                    ui.label(RichText::new("No networks to show.").size(13.5).color(p.weak));
                });
            }
            for (i, net) in nets.iter().enumerate() {
                if i > 0 { divider(ui, dark); }
                let selected = self.wifi_selected == net.ssid;
                let (rect, resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 44.0), egui::Sense::click());
                if selected || resp.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::same(7),
                        if selected { p.sel } else { p.hover });
                }
                let icon_rect = Rect::from_center_size(
                    egui::pos2(rect.left() + 16.0, rect.center().y), egui::vec2(24.0, 24.0));
                chess_ui::draw_icon(ui.painter(), icon_rect, Icon::Wifi,
                    if net.in_use { p.accent } else { p.weak }, false);
                let painter = ui.painter();
                painter.text(egui::pos2(rect.left() + 38.0, rect.center().y),
                    Align2::LEFT_CENTER, &net.ssid,
                    FontId::new(13.5, FontFamily::Proportional), p.text);
                let right = if net.in_use {
                    format!("Connected  ·  {}%", net.signal)
                } else {
                    format!("{}  ·  {}%", net.security, net.signal)
                };
                painter.text(egui::pos2(rect.right() - 6.0, rect.center().y),
                    Align2::RIGHT_CENTER, right,
                    FontId::new(13.0, FontFamily::Proportional), p.weak);
                if resp.clicked() {
                    select = Some(net.ssid.clone());
                }
            }
        });
        if let Some(ssid) = select {
            self.wifi_selected = ssid;
        }
        let selected_label = if self.wifi_selected.is_empty() {
            "None selected".to_string()
        } else {
            self.wifi_selected.clone()
        };
        let connecting = self.wifi_rx.is_some();
        let can_connect = !self.wifi_selected.is_empty() && !connecting;
        group(ui, dark, Some("Connect"), |ui| {
            kv_row(ui, dark, "Network", &selected_label);
            divider(ui, dark);
            ui.horizontal(|ui| {
                ui.set_min_height(44.0);
                let p = pal(dark);
                ui.label(RichText::new("Password").size(13.5).color(p.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.wifi_password)
                        .password(true)
                        .hint_text("Leave empty for open networks")
                        .desired_width(250.0));
                });
            });
            divider(ui, dark);
            ui.horizontal(|ui| {
                ui.set_min_height(44.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(can_connect,
                        egui::Button::new(if connecting { "Connecting..." } else { "Connect" })).clicked() {
                        connect = true;
                    }
                });
            });
        });
        status_line(ui, &self.wifi_status.clone());
        footnote(ui, dark, "Wi-Fi networks are managed by NetworkManager (nmcli).");
        if rescan {
            self.load_wifi(true);
        }
        if connect {
            self.connect_wifi();
        }
    }

    fn page_display(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let mut apply_brightness = false;
        let mut apply_resolution = false;
        let mut refresh = false;
        let backlight = self.backlight.clone();
        group(ui, dark, Some("Brightness"), |ui| {
            match &backlight {
                Some(name) => {
                    if slider_row(ui, dark, "Brightness", &mut self.brightness_pct, 1.0..=100.0) {
                        apply_brightness = true;
                    }
                    divider(ui, dark);
                    kv_row(ui, dark, "Backlight device", name);
                }
                None => {
                    ui.add_space(8.0);
                    let p = pal(dark);
                    ui.label(RichText::new("No backlight device found under /sys/class/backlight and brightnessctl is not available.").size(13.5).color(p.text));
                    ui.add_space(4.0);
                    ui.label(RichText::new("On a desktop monitor, brightness is controlled by the monitor itself (DDC/CI).").size(13.0).color(p.weak));
                    ui.add_space(8.0);
                }
            }
        });
        let output = self.output.clone();
        let resolutions = self.resolutions.clone();
        let current = self.current_res.clone();
        group(ui, dark, Some("Resolution"), |ui| {
            match &output {
                Some(name) => {
                    kv_row(ui, dark, "Display", name);
                    divider(ui, dark);
                    if let Some(c) = &current {
                        kv_row(ui, dark, "Current", c);
                        divider(ui, dark);
                    }
                    ui.horizontal(|ui| {
                        ui.set_min_height(46.0);
                        let p = pal(dark);
                        ui.label(RichText::new("Resolution").size(13.5).color(p.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Apply").clicked() { apply_resolution = true; }
                            egui::ComboBox::from_id_salt("resolution")
                                .selected_text(if self.selected_res.is_empty() {
                                    "Select resolution".to_string()
                                } else {
                                    self.selected_res.clone()
                                })
                                .show_ui(ui, |ui| {
                                    for res in &resolutions {
                                        ui.selectable_value(&mut self.selected_res, res.clone(), res.as_str());
                                    }
                                });
                        });
                    });
                }
                None => {
                    ui.add_space(8.0);
                    let p = pal(dark);
                    ui.label(RichText::new("Resolution control unavailable here (no xrandr display).").size(13.5).color(p.text));
                    ui.add_space(4.0);
                    ui.label(RichText::new("On Wayland/KDE, resolution is set in the compositor display settings.").size(13.0).color(p.weak));
                    ui.add_space(8.0);
                }
            }
        });
        if ui.button("Refresh Display Info").clicked() {
            refresh = true;
        }
        ui.add_space(10.0);
        status_line(ui, &self.display_status.clone());
        if apply_brightness {
            self.apply_brightness();
        }
        if apply_resolution {
            self.apply_resolution();
        }
        if refresh {
            self.load_display();
        }
    }

    fn page_sound(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let mut apply_volume = false;
        let mut mute_changed = false;
        let mut refresh = false;
        let sinks = self.sinks.clone();
        let mut muted = self.muted;
        group(ui, dark, Some("Output"), |ui| {
            if slider_row(ui, dark, "Volume", &mut self.volume_pct, 0.0..=100.0) {
                apply_volume = true;
            }
            divider(ui, dark);
            mute_changed = toggle_row(ui, dark, "Mute", &mut muted);
            divider(ui, dark);
            ui.horizontal(|ui| {
                ui.set_min_height(44.0);
                let p = pal(dark);
                ui.label(RichText::new("Output device").size(13.5).color(p.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Refresh").clicked() { refresh = true; }
                });
            });
        });
        let mut use_sink: Option<(String, String)> = None;
        group(ui, dark, Some("Output Devices"), |ui| {
            let p = pal(dark);
            if sinks.is_empty() {
                ui.horizontal(|ui| {
                    ui.set_min_height(42.0);
                    ui.label(RichText::new("No output devices reported by pactl.").size(13.5).color(p.weak));
                });
            }
            for (i, (sink, desc)) in sinks.iter().enumerate() {
                if i > 0 { divider(ui, dark); }
                ui.horizontal(|ui| {
                    ui.set_min_height(44.0);
                    ui.set_max_width(ui.available_width() - 130.0);
                    ui.label(RichText::new(desc).size(13.5).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Use This Output").clicked() {
                            use_sink = Some((sink.clone(), desc.clone()));
                        }
                    });
                });
            }
        });
        status_line(ui, &self.sound_status.clone());
        footnote(ui, dark, "Output volume via PipeWire/PulseAudio (pactl).");
        if let Some((sink, desc)) = use_sink {
            match chess_ui::run_cmd_checked("pactl", &["set-default-sink", &sink]) {
                Ok(_) => {
                    if let Ok(inputs) = chess_ui::run_cmd_checked("pactl", &["list", "short", "sink-inputs"]) {
                        for line in inputs.lines() {
                            if let Some(id) = line.split_whitespace().next() {
                                let _ = chess_ui::run_cmd_checked("pactl", &["move-sink-input", id, &sink]);
                            }
                        }
                    }
                    self.sound_status = format!("Default output: {desc}");
                    refresh = true;
                }
                Err(e) => self.sound_status = format!("Could not switch output: {}", e.trim()),
            }
        }
        if apply_volume {
            self.apply_volume();
        }
        if mute_changed {
            // toggle_mute flips via pactl; keep local state in sync with it.
            self.toggle_mute();
        }
        if refresh {
            self.load_sound();
        }
    }

    fn page_power(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let batteries = self.batteries.clone();
        let ac = self.ac_online;
        group(ui, dark, Some("Battery"), |ui| {
            let p = pal(dark);
            if let Some(online) = ac {
                kv_row(ui, dark, "AC power", if online { "Connected" } else { "Not connected" });
                if !batteries.is_empty() { divider(ui, dark); }
            }
            if batteries.is_empty() {
                ui.horizontal(|ui| {
                    ui.set_min_height(42.0);
                    ui.label(RichText::new("No battery found. This looks like a desktop or virtual machine.")
                        .size(13.5).color(p.text));
                });
            }
            for (i, bat) in batteries.iter().enumerate() {
                if i > 0 { divider(ui, dark); }
                kv_row(ui, dark, &bat.name, &bat.status);
                match bat.capacity {
                    Some(cap) => {
                        ui.horizontal(|ui| {
                            ui.set_min_height(30.0);
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let w = (ui.available_width() - 56.0).max(80.0);
                            ui.allocate_ui(egui::vec2(w, 7.0), |ui| {
                                usage_bar(ui, dark, cap as f32 / 100.0);
                            });
                            ui.label(RichText::new(format!("{}%", cap)).size(13.5).color(p.weak));
                        });
                    }
                    None => {
                        ui.label(RichText::new("Charge level not reported.").size(13.0).color(p.weak));
                        ui.add_space(6.0);
                    }
                }
            }
        });
        let profiles = self.profiles.clone();
        let active = self.profile.clone();
        let mut chosen: Option<String> = None;
        let mut refresh = false;
        group(ui, dark, Some("Power Profile"), |ui| {
            let p = pal(dark);
            if profiles.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("powerprofilesctl is not available on this system.").size(13.5).color(p.text));
                ui.add_space(4.0);
                ui.label(RichText::new("Install power-profiles-daemon to switch between performance, balanced and power-saver.").size(13.0).color(p.weak));
                ui.add_space(8.0);
            } else {
                let labels: Vec<String> = profiles.iter().map(|s| match s.as_str() {
                    "power-saver" => "Power Saver".to_string(),
                    "balanced" => "Balanced".to_string(),
                    "performance" => "Performance".to_string(),
                    other => other.to_string(),
                }).collect();
                let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
                let sel = profiles.iter().position(|x| x == &active).unwrap_or(usize::MAX);
                ui.horizontal(|ui| {
                    ui.set_min_height(46.0);
                    ui.label(RichText::new("Profile").size(13.5).color(p.text));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add_space((ui.available_width() - 340.0).max(0.0));
                        if let Some(i) = segmented(ui, dark, &refs, sel) {
                            chosen = Some(profiles[i].clone());
                        }
                    });
                });
            }
            divider(ui, dark);
            ui.horizontal(|ui| {
                ui.set_min_height(44.0);
                ui.label(RichText::new("Battery info").size(13.5).color(p.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Refresh").clicked() { refresh = true; }
                });
            });
        });
        status_line(ui, &self.power_status.clone());
        footnote(ui, dark, "Battery from the kernel; profiles via power-profiles-daemon when present.");
        if let Some(p) = chosen {
            self.set_profile(&p);
        }
        if refresh {
            self.load_power();
        }
    }

    fn page_appearance(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let mut pick: Option<bool> = None;
        group(ui, dark, Some("Appearance"), |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 28.0;
                for (is_dark, label) in [(false, "Light"), (true, "Dark")] {
                    ui.vertical(|ui| {
                        ui.set_width(168.0);
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(168.0, 104.0), egui::Sense::click());
                        let tp = pal(is_dark);
                        let painter = ui.painter();
                        painter.rect_filled(rect, CornerRadius::same(8), tp.bg);
                        painter.rect_stroke(rect, CornerRadius::same(8),
                            egui::Stroke::new(if dark == is_dark { 2.0_f32 } else { 1.0_f32 },
                                if dark == is_dark { pal(dark).accent } else { pal(dark).border }),
                            egui::StrokeKind::Inside);
                        // Mini window: sidebar strip + content lines.
                        let side = Rect::from_min_size(rect.min, egui::vec2(48.0, rect.height()));
                        painter.rect_filled(side, CornerRadius { nw: 8, ne: 0, sw: 8, se: 0 }, tp.sel);
                        for i in 0..3 {
                            let y = rect.top() + 18.0 + i as f32 * 16.0;
                            let line = Rect::from_min_size(
                                egui::pos2(rect.left() + 62.0, y), egui::vec2(88.0 - i as f32 * 18.0, 7.0));
                            painter.rect_filled(line, CornerRadius::same(3), tp.track);
                        }
                        let card = Rect::from_min_size(
                            egui::pos2(rect.left() + 62.0, rect.top() + 68.0), egui::vec2(92.0, 24.0));
                        painter.rect_filled(card, CornerRadius::same(5), tp.card);
                        painter.rect_stroke(card, CornerRadius::same(5),
                            egui::Stroke::new(0.5_f32, tp.border), egui::StrokeKind::Inside);
                        if resp.clicked() {
                            pick = Some(is_dark);
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_space(52.0);
                            // Radio circle.
                            let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                            let p = pal(dark);
                            if dark == is_dark {
                                ui.painter().circle_filled(r.center(), 8.0, p.accent);
                                ui.painter().circle_filled(r.center(), 3.5, Color32::WHITE);
                            } else {
                                ui.painter().circle_stroke(r.center(), 7.5,
                                    egui::Stroke::new(1.0_f32, p.weak));
                            }
                            ui.label(RichText::new(label).size(13.5).color(p.text));
                        });
                    });
                }
            });
            ui.add_space(12.0);
            divider(ui, dark);
            let mut dark_on = dark;
            if toggle_row(ui, dark, "Dark Mode", &mut dark_on) {
                pick = Some(dark_on);
            }
        });
        group(ui, dark, Some("Liquid Glass"), |ui| {
            let mut liquid = chess_ui::liquid_glass_enabled(ui.ctx());
            if toggle_row(ui, dark, "Liquid glass", &mut liquid) {
                chess_ui::set_liquid_glass(ui.ctx(), liquid);
                self.appearance_status = if liquid {
                    "Liquid glass on — applied here now; other open Elogos apps pick it up on next launch.".into()
                } else {
                    "Liquid glass off — flat look, applied here now.".into()
                };
            }
        });
        footnote(ui, dark, "Rim-lit translucent cards over a solid ground (no see-through window, so nothing ghosts through). Same switch as Welcome > Appearance.");
        group(ui, dark, Some("Accent"), |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(42.0);
                let p = pal(dark);
                let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 8.0, p.accent);
                ui.label(RichText::new("Elogos OS Blue").size(13.5).color(p.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("rgb(10, 132, 255)").size(13.0).color(p.weak));
                });
            });
        });
        footnote(ui, dark, "One accent for selection, usage bars and links; your icons are the only other colour. Hairline dividers, no gradient or glow.");
        status_line(ui, &self.appearance_status.clone());
        if let Some(d) = pick {
            self.set_dark(d);
        }
    }

    fn page_storage(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let sys = &self.sys;
        let disk_free = sys.disk_total.saturating_sub(sys.disk_used);
        let mem_used = sys.mem_total.saturating_sub(sys.mem_avail);
        let mut refresh = false;
        group(ui, dark, Some("Disk"), |ui| {
            let p = pal(dark);
            if sys.disk_total > 0 {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} free", fmt_bytes(disk_free))).size(17.0).strong().color(p.text));
                    ui.label(RichText::new(format!("of {}", fmt_bytes(sys.disk_total))).size(13.5).color(p.weak));
                });
                ui.add_space(10.0);
                usage_bar(ui, dark, sys.disk_used as f32 / sys.disk_total as f32);
                ui.add_space(8.0);
                divider(ui, dark);
                kv_row(ui, dark, "Used", &fmt_bytes(sys.disk_used));
                divider(ui, dark);
                kv_row(ui, dark, "Free", &fmt_bytes(disk_free));
            } else {
                ui.horizontal(|ui| {
                    ui.set_min_height(42.0);
                    ui.label(RichText::new("Disk size not reported on this system.").size(13.5).color(p.text));
                });
            }
        });
        group(ui, dark, Some("Memory"), |ui| {
            let p = pal(dark);
            if sys.mem_total > 0 {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} available", fmt_bytes(sys.mem_avail))).size(17.0).strong().color(p.text));
                    ui.label(RichText::new(format!("of {}", fmt_bytes(sys.mem_total))).size(13.5).color(p.weak));
                });
                ui.add_space(10.0);
                usage_bar(ui, dark, mem_used as f32 / sys.mem_total as f32);
                ui.add_space(8.0);
                divider(ui, dark);
                kv_row(ui, dark, "In use", &fmt_bytes(mem_used));
                divider(ui, dark);
                kv_row(ui, dark, "Available", &fmt_bytes(sys.mem_avail));
            } else {
                ui.horizontal(|ui| {
                    ui.set_min_height(42.0);
                    ui.label(RichText::new("Memory size not reported on this system.").size(13.5).color(p.text));
                });
            }
        });
        if ui.button("Refresh").clicked() {
            refresh = true;
        }
        ui.add_space(10.0);
        footnote(ui, dark, "Disk and memory, read live from this system.");
        if refresh {
            self.sys = load_sysinfo();
        }
    }

    fn page_about(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let p = pal(dark);
        let mut refresh = false;
        let mut copy = false;
        ui.vertical_centered(|ui| {
            ui.add_space(6.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(60.0, 60.0), egui::Sense::hover());
            chess_ui::draw_app_icon(ui, rect, "chess-os");
            ui.add_space(8.0);
            ui.label(RichText::new("Elogos OS").size(23.0).strong().color(p.text));
            ui.label(RichText::new(format!("Version {}", os_version())).size(13.5).color(p.weak));
            ui.add_space(4.0);
            ui.label(RichText::new("A clean, fast desktop with no ads and no telemetry. Your computer, your move.")
                .size(13.0).color(p.weak));
        });
        ui.add_space(20.0);
        let sys = &self.sys;
        let mem_used = sys.mem_total.saturating_sub(sys.mem_avail);
        group(ui, dark, None, |ui| {
            kv_row(ui, dark, "Device name", &sys.hostname.clone());
            divider(ui, dark);
            kv_row(ui, dark, "Kernel", &format!("Linux {}", sys.kernel));
            divider(ui, dark);
            kv_row(ui, dark, "Desktop", &sys.desktop.clone());
            divider(ui, dark);
            kv_row(ui, dark, "Session", &sys.session.clone());
            divider(ui, dark);
            kv_row(ui, dark, "Processor", &format!("{} ({} cores)", sys.cpu, sys.cores));
            divider(ui, dark);
            kv_row(ui, dark, "Memory", &if sys.mem_total > 0 {
                format!("{} used of {}", fmt_bytes(mem_used), fmt_bytes(sys.mem_total))
            } else { "unknown".into() });
            divider(ui, dark);
            kv_row(ui, dark, "Disk ( / )", &if sys.disk_total > 0 {
                format!("{} used of {}", fmt_bytes(sys.disk_used), fmt_bytes(sys.disk_total))
            } else { "unknown".into() });
            divider(ui, dark);
            kv_row(ui, dark, "Uptime", &fmt_uptime(sys.uptime));
        });
        if sys.mem_total > 0 || sys.disk_total > 0 {
            group(ui, dark, Some("Usage"), |ui| {
                if sys.mem_total > 0 {
                    ui.horizontal(|ui| {
                        ui.set_min_height(38.0);
                        ui.allocate_ui_with_layout(egui::vec2(110.0, 38.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| { ui.label(RichText::new("Memory").size(13.5).color(p.text)); });
                        let w = (ui.available_width() - 60.0).max(80.0);
                        ui.allocate_ui(egui::vec2(w, 7.0), |ui| {
                            usage_bar(ui, dark, mem_used as f32 / sys.mem_total as f32);
                        });
                        ui.label(RichText::new(format!("{}%",
                            (mem_used as f32 / sys.mem_total as f32 * 100.0).round() as i32))
                            .size(13.5).color(p.weak));
                    });
                }
                if sys.mem_total > 0 && sys.disk_total > 0 {
                    divider(ui, dark);
                }
                if sys.disk_total > 0 {
                    ui.horizontal(|ui| {
                        ui.set_min_height(38.0);
                        ui.allocate_ui_with_layout(egui::vec2(110.0, 38.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| { ui.label(RichText::new("Disk").size(13.5).color(p.text)); });
                        let w = (ui.available_width() - 60.0).max(80.0);
                        ui.allocate_ui(egui::vec2(w, 7.0), |ui| {
                            usage_bar(ui, dark, sys.disk_used as f32 / sys.disk_total as f32);
                        });
                        ui.label(RichText::new(format!("{}%",
                            (sys.disk_used as f32 / sys.disk_total as f32 * 100.0).round() as i32))
                            .size(13.5).color(p.weak));
                    });
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button("Refresh System Info").clicked() {
                refresh = true;
            }
            if ui.button("Copy System Info").clicked() {
                copy = true;
            }
        });
        ui.add_space(10.0);
        status_line(ui, &self.about_status.clone());
        if refresh {
            self.sys = load_sysinfo();
        }
        if copy {
            let sys = &self.sys;
            let text = format!(
                "Elogos OS {}\nDevice: {}\nKernel: Linux {}\nDesktop: {}\nSession: {}\nProcessor: {} ({} cores)\nMemory: {} used of {}\nDisk (/): {} used of {}\nUptime: {}",
                os_version(),
                sys.hostname,
                sys.kernel,
                sys.desktop,
                sys.session,
                sys.cpu,
                sys.cores,
                fmt_bytes(sys.mem_total.saturating_sub(sys.mem_avail)),
                fmt_bytes(sys.mem_total),
                fmt_bytes(sys.disk_used),
                fmt_bytes(sys.disk_total),
                fmt_uptime(sys.uptime),
            );
            ui.ctx().copy_text(text);
            self.about_status = "System info copied.".into();
        }
    }

    // ------------------------------------------------- v23 extra pages
    // 14 new pages (22 total). Data is loaded once on page entry into
    // extra_rows (section, key, value) so no command runs per frame.
    // Every control drives a real backend (bluetoothctl,
    // plasma-apply-wallpaperimage, kwriteconfig6, timedatectl, xdg)
    // and toggles initialise from the config they write. Preference-
    // only toggles nothing read were removed (agent-6 audit).

    /// Read one key from a KDE config file section, e.g.
    /// kde_config("kdeglobals", "[KDE]", "AnimationDurationFactor").
    /// Toggles initialise from the real config they write, never from
    /// a private preference copy that can disagree with the system.
    fn kde_config(file: &str, section: &str, key: &str) -> Option<String> {
        let home = std::env::var("HOME").ok()?;
        let body = std::fs::read_to_string(
            std::path::PathBuf::from(home).join(".config").join(file)).ok()?;
        let mut in_section = false;
        for line in body.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                in_section = t == section;
            } else if in_section {
                if let Some(v) = t.strip_prefix(key).and_then(|r| r.strip_prefix('=')) {
                    return Some(v.trim().to_string());
                }
            }
        }
        None
    }

    fn rows_group(&self, ui: &mut egui::Ui, dark: bool, section: &str) {
        let rows: Vec<(String, String)> = self.extra_rows.iter()
            .filter(|(s, _, _)| s == section)
            .map(|(_, k, v)| (k.clone(), v.clone())).collect();
        if rows.is_empty() {
            return;
        }
        group(ui, dark, Some(section), |ui| {
            for (i, (k, v)) in rows.iter().enumerate() {
                if i > 0 { divider(ui, dark); }
                kv_row(ui, dark, k, v);
            }
        });
    }

    fn push_row(&mut self, section: &str, key: &str, value: String) {
        self.extra_rows.push((section.to_string(), key.to_string(), value));
    }

    fn cmd_or(&self, cmd: &str, args: &[&str], fallback: &str) -> String {
        match chess_ui::run_cmd_checked(cmd, args) {
            Ok(out) => {
                let t = out.trim().to_string();
                if t.is_empty() { fallback.to_string() } else { t }
            }
            Err(_) => fallback.to_string(),
        }
    }

    fn load_extra(&mut self, page: Page) {
        self.extra_rows.clear();
        self.extra_status.clear();
        self.extra_loaded = Some(page);
        match page {
            Page::Bluetooth => {
                let show = self.cmd_or("bluetoothctl", &["show"], "");
                if show.is_empty() {
                    self.push_row("Bluetooth", "Adapter", "Not found (bluetoothctl unavailable)".into());
                    self.extra_status = "No Bluetooth adapter reported. On the N3060 this needs the adapter powered and bluez running.".into();
                } else {
                    let field = |name: &str| show.lines()
                        .find_map(|l| l.trim().strip_prefix(name))
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|| "unknown".into());
                    self.push_row("Bluetooth", "Adapter", field("Name:"));
                    self.push_row("Bluetooth", "Powered", field("Powered:"));
                    self.push_row("Bluetooth", "Discoverable", field("Discoverable:"));
                    self.push_row("Bluetooth", "Pairable", field("Pairable:"));
                }
                let devices = self.cmd_or("bluetoothctl", &["devices"], "");
                if devices.is_empty() {
                    self.push_row("Devices", "Paired / seen", "None yet — tap Scan".into());
                } else {
                    for line in devices.lines().take(12) {
                        let name = line.splitn(3, ' ').nth(2).unwrap_or(line).to_string();
                        self.push_row("Devices", &name, "seen".into());
                    }
                }
            }
            Page::Wallpaper => {
                let mut files: Vec<String> = Vec::new();
                for dir in ["/usr/share/wallpapers/ChessOS", "/usr/share/wallpapers"] {
                    if let Ok(entries) = std::fs::read_dir(dir) {
                        let mut names: Vec<String> = entries.flatten()
                            .map(|e| e.path().to_string_lossy().to_string())
                            .filter(|p| p.ends_with(".png") || p.ends_with(".jpg"))
                            .collect();
                        names.sort();
                        files.append(&mut names);
                    }
                }
                files.dedup();
                self.wallpapers = files;
                self.push_row("Live Wallpaper", "M7Wall app", "Installed (Nebula Drift)".into());
                self.push_row("Live Wallpaper", "On Wayland", "M7Wall renders on the X11 session; Plasma wallpaper shows here".into());
                if self.wallpapers.is_empty() {
                    self.extra_status = "No wallpaper images found in /usr/share/wallpapers.".into();
                }
            }
            Page::Dock => {
                self.push_row("Dock", "Position", "Bottom, floating, centred".into());
                self.push_row("Dock", "Shell surfaces", "Notch + dock only (no taskbar)".into());
                self.push_row("Notch", "Position", "Top centre, time only".into());
                self.push_row("Notch", "Expand", "Click the notch for controls".into());
            }
            Page::Notifications => {
                self.push_row("Notifications", "History", "Notch > Notifications".into());
                self.push_row("Notifications", "Banners", "Top-right, auto-dismiss".into());
            }
            Page::Battery => {
                self.load_power();
                let mut any = false;
                if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
                    let mut names: Vec<String> = entries.flatten()
                        .map(|e| e.file_name().to_string_lossy().to_string()).collect();
                    names.sort();
                    for name in names {
                        let base = format!("/sys/class/power_supply/{}", name);
                        if read_trim(&format!("{}/type", base)).as_deref() != Some("Battery") {
                            continue;
                        }
                        any = true;
                        let get = |f: &str| read_trim(&format!("{}/{}", base, f));
                        self.push_row("Battery", "Device", name.clone());
                        if let Some(cap) = get("capacity") {
                            self.push_row("Battery", "Charge", format!("{}%", cap));
                        }
                        if let Some(status) = get("status") {
                            self.push_row("Battery", "Status", status);
                        }
                        let full: f64 = get("charge_full").and_then(|s| s.parse().ok()).unwrap_or(0.0);
                        let design: f64 = get("charge_full_design").and_then(|s| s.parse().ok()).unwrap_or(0.0);
                        if full > 0.0 && design > 0.0 {
                            self.push_row("Battery", "Health",
                                format!("{:.0}% of design capacity", full / design * 100.0));
                        }
                        if let Some(cycles) = get("cycle_count") {
                            self.push_row("Battery", "Cycle count", cycles);
                        }
                        if let Some(uv) = get("voltage_now").and_then(|s| s.parse::<f64>().ok()) {
                            self.push_row("Battery", "Voltage", format!("{:.2} V", uv / 1_000_000.0));
                        }
                        if let Some(t) = get("temp").and_then(|s| s.parse::<f64>().ok()) {
                            self.push_row("Battery", "Temperature", format!("{:.1} °C", t / 10.0));
                        }
                        let limit = get("charge_control_end_threshold");
                        self.push_row("Battery", "Charge limit",
                            limit.map(|v| format!("{}%", v))
                                .unwrap_or_else(|| "Not supported by this battery".into()));
                    }
                }
                if !any {
                    self.push_row("Battery", "Battery", "None found (desktop or virtual machine)".into());
                }
                if let Some(online) = self.ac_online {
                    self.push_row("Power Source", "AC adapter",
                        if online { "Connected".into() } else { "Not connected".into() });
                }
            }
            Page::Keyboard => {
                let kb = read_trim("/etc/default/keyboard").unwrap_or_default();
                let field = |name: &str| kb.lines()
                    .find_map(|l| l.strip_prefix(name))
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .unwrap_or_else(|| "not set".into());
                self.push_row("Keyboard", "Layout", field("XKBLAYOUT="));
                self.push_row("Keyboard", "Model", field("XKBMODEL="));
                self.push_row("Keyboard", "Variant", field("XKBVARIANT="));
                let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".into());
                self.push_row("Keyboard", "Session", session);
            }
            Page::Mouse => {
                let input = read_trim(&format!("{}/.config/kcminputrc",
                    std::env::var("HOME").unwrap_or_default())).unwrap_or_default();
                let field = |name: &str| input.lines()
                    .find_map(|l| l.strip_prefix(name))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| "default".into());
                self.push_row("Mouse", "Cursor theme", field("cursorTheme="));
                self.push_row("Mouse", "Cursor size", field("cursorSize="));
            }
            Page::DateTime => {
                let out = self.cmd_or("timedatectl", &["show"], "");
                if out.is_empty() {
                    self.push_row("Date & Time", "timedatectl", "Not available".into());
                } else {
                    let field = |name: &str| out.lines()
                        .find_map(|l| l.strip_prefix(name))
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|| "unknown".into());
                    self.push_row("Date & Time", "Time zone", field("Timezone="));
                    self.push_row("Date & Time", "Automatic time (NTP)", field("NTP="));
                    self.push_row("Date & Time", "NTP synchronized", field("NTPSynchronized="));
                    self.push_row("Date & Time", "Local RTC", field("LocalRTC="));
                }
                let now = self.cmd_or("date", &["+%A %d %B %Y, %H:%M"], "unknown");
                self.push_row("Date & Time", "Now", now);
            }
            Page::Language => {
                self.push_row("Language", "System language (LANG)",
                    std::env::var("LANG").unwrap_or_else(|_| "not set".into()));
                self.push_row("Language", "Region (LC_ALL)",
                    std::env::var("LC_ALL").unwrap_or_else(|_| "follows LANG".into()));
                let locales = self.cmd_or("locale", &["-a"], "");
                let count = locales.lines().filter(|l| !l.trim().is_empty()).count();
                self.push_row("Language", "Installed locales",
                    if count > 0 { format!("{}", count) } else { "unknown".into() });
            }
            Page::Privacy => {
                self.push_row("Privacy", "Telemetry", "None — Elogos OS sends no telemetry".into());
                self.push_row("Privacy", "Ads", "None, anywhere in the system".into());
                self.push_row("Privacy", "Camera / microphone",
                    "Per-app permission; no Elogos master switch".into());
                self.push_row("Privacy", "Location",
                    "No location service in Elogos OS".into());
                let lock = read_trim(&format!("{}/.config/kscreenlockerrc",
                    std::env::var("HOME").unwrap_or_default())).unwrap_or_default();
                let autolock = lock.lines().any(|l| l.trim() == "Autolock=true");
                self.push_row("Screen Lock", "Auto-lock",
                    if autolock { "On".into() } else { "Off (live/installer safe)".into() });
            }
            Page::Users => {
                let me = std::env::var("USER").unwrap_or_else(|_| "unknown".into());
                self.push_row("Users", "Signed in as", me);
                self.push_row("Users", "Device name", self.sys.hostname.clone());
                let groups = self.cmd_or("id", &["-Gn"], "unknown");
                self.push_row("Users", "Your groups", groups);
                if let Ok(passwd) = std::fs::read_to_string("/etc/passwd") {
                    for line in passwd.lines() {
                        let f: Vec<&str> = line.split(':').collect();
                        if f.len() >= 7 {
                            if let Ok(uid) = f[2].parse::<u32>() {
                                if (1000..60000).contains(&uid) {
                                    self.push_row("Accounts", f[0],
                                        format!("uid {} · {}", uid, f[6]));
                                }
                            }
                        }
                    }
                }
            }
            Page::Accessibility => {
                self.push_row("Accessibility", "Animations",
                    "Hyprland-light: popin, fade, genie minimize".into());
                self.push_row("Accessibility", "Text size",
                    "Elogos apps use 13.5px body text".into());
            }
            Page::Apps => {
                let mut names: Vec<String> = Vec::new();
                for dir in ["/usr/share/applications",
                            "/var/lib/flatpak/exports/share/applications"] {
                    if let Ok(entries) = std::fs::read_dir(dir) {
                        for e in entries.flatten() {
                            let p = e.path();
                            if p.extension().map(|x| x == "desktop").unwrap_or(false) {
                                if let Ok(body) = std::fs::read_to_string(&p) {
                                    if let Some(name) = body.lines()
                                        .find_map(|l| l.strip_prefix("Name=")) {
                                        names.push(name.trim().to_string());
                                    }
                                }
                            }
                        }
                    }
                }
                names.sort();
                names.dedup();
                self.push_row("Apps", "Installed apps", format!("{}", names.len()));
                self.push_row("Apps", "Default browser",
                    self.cmd_or("xdg-settings", &["get", "default-web-browser"], "not set"));
                self.push_row("Apps", "Default mail",
                    self.cmd_or("xdg-settings", &["get", "default-url-scheme-handler", "mailto"], "not set"));
                for name in names.iter().take(24) {
                    self.push_row("Installed", name, "app".into());
                }
            }
            Page::Update => {
                self.push_row("Software Update", "Elogos OS", os_version());
                let conf = read_trim("/etc/chess-os/update.conf").unwrap_or_default();
                let field = |name: &str| conf.lines()
                    .find_map(|l| l.strip_prefix(name))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| "not set".into());
                self.push_row("Software Update", "Channel", field("channel="));
                self.push_row("Software Update", "Packages", field("package_repo="));
                self.push_row("Software Update", "Security updates", field("security_updates="));
                self.push_row("Software Update", "Image updates", field("image_repo="));
            }
            _ => {}
        }
    }

    fn run_action(&mut self, action: &str) {
        match action {
            "bt-on" | "bt-off" => {
                let arg = if action == "bt-on" { "on" } else { "off" };
                match chess_ui::run_cmd_checked("bluetoothctl", &["power", arg]) {
                    Ok(_) => self.extra_status = format!("Bluetooth powered {}.", arg),
                    Err(e) => self.extra_status =
                        format!("Could not power Bluetooth {}: {}", arg, e.trim()),
                }
                self.load_extra(Page::Bluetooth);
            }
            "bt-scan" => {
                // Background scan; list refreshes on next entry/Refresh.
                let _ = chess_ui::spawn_cmd("bluetoothctl", &["--timeout", "8", "scan", "on"]);
                self.extra_status = "Scanning for 8 seconds — tap Refresh to see devices.".into();
            }
            "bt-refresh" => self.load_extra(Page::Bluetooth),
            "open-kcm-notifications" => { let _ = chess_ui::spawn_cmd("systemsettings", &["kcm_notifications"]); }
            "open-kcm-keyboard" => { let _ = chess_ui::spawn_cmd("systemsettings", &["kcm_keyboard"]); }
            "open-kcm-mouse" => { let _ = chess_ui::spawn_cmd("systemsettings", &["kcm_mouse"]); }
            "open-kcm-translations" => { let _ = chess_ui::spawn_cmd("systemsettings", &["kcm_translations"]); }
            "open-updater" => { let _ = chess_ui::spawn_cmd("chess-updater", &[]); }
            "ntp-on" | "ntp-off" => {
                let arg = if action == "ntp-on" { "true" } else { "false" };
                match chess_ui::run_cmd_checked("timedatectl", &["set-ntp", arg]) {
                    Ok(_) => self.extra_status = format!("Automatic time {}.", if arg == "true" { "on" } else { "off" }),
                    Err(e) => self.extra_status =
                        format!("timedatectl needs admin rights here: {}", e.trim()),
                }
                self.load_extra(Page::DateTime);
            }
            "update-check" => {
                let out = self.cmd_or("apt", &["list", "--upgradable"], "");
                let count = out.lines().filter(|l| l.contains('/')).count();
                self.extra_status = if count == 0 {
                    "No package updates in the current lists. Open Software Updater to refresh lists.".into()
                } else {
                    format!("{} package update(s) available. Open Software Updater to install.", count)
                };
            }
            _ => {
                if let Some(path) = action.strip_prefix("wallpaper:") {
                    match chess_ui::run_cmd_checked("plasma-apply-wallpaperimage", &[path]) {
                        Ok(_) => self.extra_status = format!("Wallpaper applied: {}", path),
                        Err(e) => self.extra_status = format!(
                            "Could not apply wallpaper (plasma-apply-wallpaperimage: {}).",
                            e.trim()),
                    }
                }
            }
        }
    }

    fn action_button(&self, ui: &mut egui::Ui, label: &str, action: &str, pending: &mut Option<String>) {
        if ui.button(label).clicked() {
            *pending = Some(action.to_string());
        }
    }

    fn page_extra(&mut self, ui: &mut egui::Ui, page: Page) {
        let dark = self.dark;
        let mut pending: Option<String> = None;
        match page {
            Page::Bluetooth => {
                let powered = self.extra_rows.iter()
                    .any(|(_, k, v)| k == "Powered" && v == "yes");
                let has_adapter = !self.extra_rows.iter()
                    .any(|(_, k, v)| k == "Adapter" && v.starts_with("Not found"));
                let mut on = powered;
                let mut changed = false;
                if has_adapter {
                    group(ui, dark, Some("Bluetooth"), |ui| {
                        changed = toggle_row(ui, dark, "Bluetooth", &mut on);
                    });
                }
                if changed {
                    pending = Some(if on { "bt-on".into() } else { "bt-off".into() });
                }
                self.rows_group(ui, dark, "Bluetooth");
                self.rows_group(ui, dark, "Devices");
                ui.horizontal(|ui| {
                    self.action_button(ui, "Scan for Devices", "bt-scan", &mut pending);
                    self.action_button(ui, "Refresh", "bt-refresh", &mut pending);
                });
                ui.add_space(10.0);
                footnote(ui, dark, "Bluetooth via bluez (bluetoothctl). Pairing a new device may ask for a PIN on the device.");
            }
            Page::Wallpaper => {
                let files = self.wallpapers.clone();
                group(ui, dark, Some("Wallpaper"), |ui| {
                    let p = pal(dark);
                    if files.is_empty() {
                        ui.horizontal(|ui| {
                            ui.set_min_height(42.0);
                            ui.label(RichText::new("No wallpaper images found.").size(13.5).color(p.weak));
                        });
                    }
                    for (i, path) in files.iter().enumerate() {
                        if i > 0 { divider(ui, dark); }
                        let name = path.rsplit('/').next().unwrap_or(path).to_string();
                        ui.horizontal(|ui| {
                            ui.set_min_height(44.0);
                            ui.label(RichText::new(&name).size(13.5).color(p.text));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Apply").clicked() {
                                    pending = Some(format!("wallpaper:{}", path));
                                }
                            });
                        });
                    }
                });
                self.rows_group(ui, dark, "Live Wallpaper");
                footnote(ui, dark, "Apply uses plasma-apply-wallpaperimage. M7Wall live wallpaper renders on the X11 session (KWin Wayland has no layer-shell).");
            }
            Page::Dock => {
                let mut magnify = Self::kde_config(
                    "plasma-org.kde.plasma.desktop-appletsrc",
                    "[Containments][2][Applets][50][Configuration][General]",
                    "magnify").map(|v| v == "true").unwrap_or(true);
                let mut mag_changed = false;
                group(ui, dark, Some("Dock"), |ui| {
                    mag_changed = toggle_row(ui, dark, "Magnification", &mut magnify);
                    divider(ui, dark);
                    let sizes = ["48", "52", "56"];
                    let current = Self::kde_config(
                        "plasma-org.kde.plasma.desktop-appletsrc",
                        "[Containments][2][Applets][50][Configuration][General]",
                        "iconSize").unwrap_or_else(|| "52".into());
                    let sel = sizes.iter().position(|s| *s == current).unwrap_or(1);
                    ui.horizontal(|ui| {
                        ui.set_min_height(46.0);
                        let p = pal(dark);
                        ui.label(RichText::new("Icon size").size(13.5).color(p.text));
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add_space((ui.available_width() - 270.0).max(0.0));
                            if let Some(i) = segmented(ui, dark, &sizes, sel) {
                                pending = Some(format!("dock-size:{}", sizes[i]));
                            }
                        });
                    });
                });
                if mag_changed {
                    pending = Some(format!("dock-magnify:{}", magnify));
                }
                self.rows_group(ui, dark, "Dock");
                self.rows_group(ui, dark, "Notch");
                footnote(ui, dark, "Magnification and icon size are written to the dock configuration and apply after re-login. Dock bounce, labels and the notch expand animation are always on.");
            }
            Page::Notifications => {
                self.rows_group(ui, dark, "Notifications");
                ui.horizontal(|ui| {
                    self.action_button(ui, "Open KDE Notification Settings", "open-kcm-notifications", &mut pending);
                });
                ui.add_space(10.0);
                footnote(ui, dark, "Do Not Disturb, banner behaviour and notification sounds are KDE Plasma's; the button opens its real settings.");
            }
            Page::Battery => {
                self.rows_group(ui, dark, "Battery");
                self.rows_group(ui, dark, "Power Source");
                footnote(ui, dark, "Health, cycles and temperature are read live from the kernel. Power profile (including Power Saver) lives on the Power page.");
            }
            Page::Keyboard => {
                self.rows_group(ui, dark, "Keyboard");
                ui.horizontal(|ui| {
                    self.action_button(ui, "Open KDE Keyboard Settings", "open-kcm-keyboard", &mut pending);
                });
                ui.add_space(10.0);
                footnote(ui, dark, "Layout above is the system XKB layout. Layout switching, key repeat and Caps Lock options are KDE's — the button opens its real settings.");
            }
            Page::Mouse => {
                self.rows_group(ui, dark, "Mouse");
                ui.horizontal(|ui| {
                    self.action_button(ui, "Open KDE Mouse Settings", "open-kcm-mouse", &mut pending);
                });
                ui.add_space(10.0);
                footnote(ui, dark, "Pointer speed, natural scrolling and tap to click are per-device KDE/libinput settings — the button opens its real settings.");
            }
            Page::DateTime => {
                self.rows_group(ui, dark, "Date & Time");
                let ntp_on = self.extra_rows.iter()
                    .any(|(_, k, v)| k == "Automatic time (NTP)" && v == "yes");
                let mut on = ntp_on;
                let mut changed = false;
                group(ui, dark, Some("Automatic"), |ui| {
                    changed = toggle_row(ui, dark, "Set time automatically", &mut on);
                });
                if changed {
                    pending = Some(if on { "ntp-on".into() } else { "ntp-off".into() });
                }
                footnote(ui, dark, "Time zone and NTP come from systemd (timedatectl). Changing them may ask for admin rights. The notch clock uses 24-hour time.");
            }
            Page::Language => {
                self.rows_group(ui, dark, "Language");
                ui.horizontal(|ui| {
                    self.action_button(ui, "Open KDE Language Settings", "open-kcm-translations", &mut pending);
                });
                ui.add_space(10.0);
                footnote(ui, dark, "Elogos OS ships in English. Adding a language is KDE's translations settings.");
            }
            Page::Privacy => {
                self.rows_group(ui, dark, "Privacy");
                let mut autolock = Self::kde_config("kscreenlockerrc", "[Daemon]", "Autolock")
                    .map(|v| v == "true").unwrap_or(false);
                let mut changed = false;
                group(ui, dark, Some("Screen Lock"), |ui| {
                    changed = toggle_row(ui, dark, "Auto-lock screen", &mut autolock);
                });
                if changed {
                    pending = Some(format!("autolock:{}", autolock));
                }
                footnote(ui, dark, "Auto-lock writes kscreenlockerrc and applies at next login. It ships off so a live install never locks mid-way.");
            }
            Page::Users => {
                self.rows_group(ui, dark, "Users");
                self.rows_group(ui, dark, "Accounts");
                footnote(ui, dark, "One account across the desktop. Adding users needs admin rights (useradd / KDE Users settings).");
            }
            Page::Accessibility => {
                self.rows_group(ui, dark, "Accessibility");
                let mut reduce = Self::kde_config("kdeglobals", "[KDE]", "AnimationDurationFactor")
                    .map(|v| v == "0").unwrap_or(false);
                let mut changed = false;
                group(ui, dark, Some("Motion"), |ui| {
                    changed = toggle_row(ui, dark, "Reduce motion", &mut reduce);
                });
                if changed {
                    pending = Some(format!("reduce-motion:{}", reduce));
                }
                footnote(ui, dark, "Reduce motion sets KDE AnimationDurationFactor (0 = instant, 0.8 = Elogos default) and applies after re-login.");
            }
            Page::Apps => {
                self.rows_group(ui, dark, "Apps");
                self.rows_group(ui, dark, "Installed");
                footnote(ui, dark, "First 24 installed apps shown. Defaults come from xdg-settings.");
            }
            Page::Update => {
                self.rows_group(ui, dark, "Software Update");
                ui.horizontal(|ui| {
                    self.action_button(ui, "Check for Updates", "update-check", &mut pending);
                    self.action_button(ui, "Open Software Updater", "open-updater", &mut pending);
                });
                ui.add_space(10.0);
                footnote(ui, dark, "Security updates install automatically. Image/OSTree updates start when a Elogos OS image repo is hosted — no placeholder URL is shipped.");
            }
            _ => {}
        }
        status_line(ui, &self.extra_status.clone());
        if let Some(action) = pending {
            self.handle_pending(&action);
        }
    }

    fn handle_pending(&mut self, action: &str) {
        if let Some(v) = action.strip_prefix("dock-magnify:") {
            let on = v == "true";
            let r = chess_ui::run_cmd_checked("kwriteconfig6", &[
                "--file", "plasma-org.kde.plasma.desktop-appletsrc",
                "--group", "Containments", "--group", "2",
                "--group", "Applets", "--group", "50",
                "--group", "Configuration", "--group", "General",
                "--key", "magnify", if on { "true" } else { "false" }]);
            self.extra_status = match r {
                Ok(_) => format!("Dock magnification {} — applies after re-login.", if on { "on" } else { "off" }),
                Err(e) => format!("Could not write dock config (kwriteconfig6: {}).", e.trim()),
            };
        } else if let Some(size) = action.strip_prefix("dock-size:") {
            let r = chess_ui::run_cmd_checked("kwriteconfig6", &[
                "--file", "plasma-org.kde.plasma.desktop-appletsrc",
                "--group", "Containments", "--group", "2",
                "--group", "Applets", "--group", "50",
                "--group", "Configuration", "--group", "General",
                "--key", "iconSize", size]);
            self.extra_status = match r {
                Ok(_) => format!("Dock icon size {}px — applies after re-login.", size),
                Err(e) => format!("Could not write config (kwriteconfig6: {}).", e.trim()),
            };
        } else if let Some(v) = action.strip_prefix("autolock:") {
            let on = v == "true";
            let r = chess_ui::run_cmd_checked("kwriteconfig6", &[
                "--file", "kscreenlockerrc", "--group", "Daemon",
                "--key", "Autolock", if on { "true" } else { "false" }]);
            self.extra_status = match r {
                Ok(_) => format!("Auto-lock {} — applies at next login.", if on { "on" } else { "off" }),
                Err(e) => format!("Could not write config (kwriteconfig6: {}).", e.trim()),
            };
            self.load_extra(Page::Privacy);
        } else if let Some(v) = action.strip_prefix("reduce-motion:") {
            let reduce = v == "true";
            let r = chess_ui::run_cmd_checked("kwriteconfig6", &[
                "--file", "kdeglobals", "--group", "KDE",
                "--key", "AnimationDurationFactor", if reduce { "0" } else { "0.8" }]);
            self.extra_status = match r {
                Ok(_) => if reduce {
                    "Reduce motion on — animations instant after re-login.".into()
                } else {
                    "Reduce motion off — Elogos animation speed after re-login.".into()
                },
                Err(e) => format!("Could not write config (kwriteconfig6: {}).", e.trim()),
            };
        } else {
            self.run_action(action);
        }
    }

    /// Classic sidebar: search on top, profile below it, then grouped
    /// icon + label rows (Heitik's settings-* icons).
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let p = pal(dark);
        // (page, label, icon, keywords); groups separated like macOS.
        let groups: [&[(Page, &str, &str, &str)]; 5] = [
            &[
                (Page::Wifi, "Network", "settings-network", "wifi wireless network internet"),
                (Page::Bluetooth, "Bluetooth", "settings-bluetooth", "bluetooth pair device wireless"),
            ],
            &[
                (Page::Home, "General", "settings", "general elogos os device"),
                (Page::Appearance, "Appearance", "settings-appearance", "theme dark light appearance colour color"),
                (Page::Wallpaper, "Wallpaper", "settings-wallpaper", "wallpaper background live m7wall nebula"),
                (Page::Dock, "Dock & Notch", "settings-dock", "dock notch magnification icon size taskbar"),
                (Page::Display, "Display", "settings-display", "brightness resolution display screen monitor"),
                (Page::Sound, "Sound", "settings-sound", "volume audio speaker sound output mute"),
                (Page::Notifications, "Notifications", "settings-notifications", "notifications banners do not disturb dnd alerts"),
            ],
            &[
                (Page::Power, "Power", "settings-power", "power profile charging saver performance"),
                (Page::Battery, "Battery", "settings-battery", "battery health cycles charge percent"),
                (Page::Storage, "Storage", "settings-storage", "storage disk memory space"),
            ],
            &[
                (Page::Keyboard, "Keyboard", "settings-keyboard", "keyboard layout typing repeat caps"),
                (Page::Mouse, "Mouse & Trackpad", "settings-mouse", "mouse trackpad pointer scroll cursor"),
                (Page::DateTime, "Date & Time", "settings-date-time", "date time clock timezone ntp automatic"),
                (Page::Language, "Language", "settings-language", "language locale region english"),
            ],
            &[
                (Page::Privacy, "Privacy & Security", "settings-privacy", "privacy security lock telemetry camera microphone"),
                (Page::Users, "Users", "settings-users", "users accounts login admin"),
                (Page::Accessibility, "Accessibility", "settings-accessibility", "accessibility motion text size reduce"),
                (Page::Apps, "Apps", "settings-apps", "apps applications installed default browser"),
                (Page::Update, "Software Update", "updater", "update upgrade software version security"),
                (Page::About, "About", "settings-about", "about device system version"),
            ],
        ];
        egui::ScrollArea::vertical().id_salt("settings-sidebar-scroll")
            .auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(14.0);
            // Search field.
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                egui::Frame::new()
                    .fill(p.input)
                    .stroke(egui::Stroke::new(0.5_f32, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin { left: 8, right: 6, top: 2, bottom: 2 })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let (r, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::hover());
                            chess_ui::draw_icon(ui.painter(), r, Icon::Search, p.weak, false);
                            let resp = ui.add(egui::TextEdit::singleline(&mut self.search)
                                .frame(false)
                                .hint_text("Search")
                                .desired_width(202.0));
                            if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) {
                                resp.request_focus();
                            }
                            if !self.search.is_empty()
                                && ui.add(egui::Button::new(RichText::new("\u{00d7}").size(14.0).color(p.weak))
                                    .frame(false)).clicked() {
                                self.search.clear();
                            }
                        });
                    });
            });
            ui.add_space(12.0);
            // Profile row (real local user + hostname; opens About).
            let user_raw = std::env::var("USER").unwrap_or_default();
            let user = if user_raw.is_empty() || user_raw == "root" || user_raw == "chess" {
                "Elogos User".to_string()
            } else {
                let mut c = user_raw.chars();
                match c.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
                    None => "Elogos User".to_string(),
                }
            };
            let initial = user.chars().next().unwrap_or('C').to_string();
            let mut goto: Option<Page> = None;
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let (rect, resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width() - 8.0, 56.0), egui::Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::same(8), p.hover);
                }
                let center = egui::pos2(rect.left() + 28.0, rect.center().y);
                ui.painter().circle_filled(center, 20.0, p.accent);
                ui.painter().text(center, Align2::CENTER_CENTER, &initial,
                    FontId::new(17.0, FontFamily::Proportional), Color32::WHITE);
                let painter = ui.painter();
                painter.text(egui::pos2(rect.left() + 58.0, rect.center().y - 10.0),
                    Align2::LEFT_CENTER, &user,
                    FontId::new(14.0, FontFamily::Proportional), p.text);
                painter.text(egui::pos2(rect.left() + 58.0, rect.center().y + 11.0),
                    Align2::LEFT_CENTER, format!("{} \u{00b7} Elogos OS", self.sys.hostname),
                    FontId::new(12.0, FontFamily::Proportional), p.weak);
                if resp.clicked() {
                    goto = Some(Page::About);
                }
            });
            ui.add_space(14.0);
            let q = self.search.trim().to_lowercase().replace('-', "");
            let mut shown = 0usize;
            for (gi, items) in groups.iter().enumerate() {
                let visible: Vec<_> = items.iter().filter(|(_, label, _, keywords)| {
                    q.is_empty() || label.to_lowercase().contains(&q) || keywords.contains(&q)
                }).collect();
                if visible.is_empty() {
                    continue;
                }
                if gi > 0 && shown > 0 {
                    ui.add_space(14.0);
                }
                for (page, label, icon, _) in visible {
                    shown += 1;
                    let selected = self.page == *page;
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        let (rect, resp) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width() - 8.0, 34.0), egui::Sense::click());
                        if selected {
                            ui.painter().rect_filled(rect, CornerRadius::same(7), p.sel);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, CornerRadius::same(7), p.hover);
                        }
                        let icon_rect = Rect::from_center_size(
                            egui::pos2(rect.left() + 21.0, rect.center().y), egui::vec2(26.0, 26.0));
                        chess_ui::draw_app_icon(ui, icon_rect, icon);
                        ui.painter().text(
                            egui::pos2(rect.left() + 42.0, rect.center().y),
                            Align2::LEFT_CENTER, *label,
                            FontId::new(13.5, FontFamily::Proportional), p.text);
                        if resp.clicked() {
                            goto = Some(*page);
                        }
                    });
                    ui.add_space(1.0);
                }
            }
            if shown == 0 {
                ui.add_space(18.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No Results").size(14.0).strong().color(p.text));
                    ui.label(RichText::new(format!("No settings match \u{201c}{}\u{201d}.", self.search.trim()))
                        .size(12.5).color(p.weak));
                });
            }
            ui.add_space(16.0);
            if let Some(page) = goto {
                if matches!(page, Page::Storage | Page::About | Page::Home) {
                    self.sys = load_sysinfo();
                }
                self.page = page;
            }
        });
    }

    fn page_shell(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let p = pal(dark);
        let title = match self.page {
            Page::Wifi => "Network",
            Page::Bluetooth => "Bluetooth",
            Page::Display => "Display",
            Page::Sound => "Sound",
            Page::Power => "Power",
            Page::Appearance => "Appearance",
            Page::Storage => "Storage",
            Page::About => "About",
            Page::Home => "General",
            Page::Wallpaper => "Wallpaper",
            Page::Dock => "Dock & Notch",
            Page::Notifications => "Notifications",
            Page::Battery => "Battery",
            Page::Keyboard => "Keyboard",
            Page::Mouse => "Mouse & Trackpad",
            Page::DateTime => "Date & Time",
            Page::Language => "Language",
            Page::Privacy => "Privacy & Security",
            Page::Users => "Users",
            Page::Accessibility => "Accessibility",
            Page::Apps => "Apps",
            Page::Update => "Software Update",
        };
        let subtitle = match self.page {
            Page::Wifi => "Wi-Fi networks and connection",
            Page::Bluetooth => "Paired devices and adapter",
            Page::Display => "Brightness and resolution",
            Page::Sound => "Output volume and devices",
            Page::Power => "Battery and power profile",
            Page::Appearance => "Theme, liquid glass and accent",
            Page::Storage => "Disk and memory use",
            Page::About => "Device and Elogos OS version",
            Page::Home => "Your device at a glance",
            Page::Wallpaper => "Desktop and live wallpaper",
            Page::Dock => "Dock size, magnification and notch",
            Page::Notifications => "Banners and Do Not Disturb",
            Page::Battery => "Health, cycles and charge",
            Page::Keyboard => "Layout and typing",
            Page::Mouse => "Pointer and scrolling",
            Page::DateTime => "Clock, time zone and automatic time",
            Page::Language => "System language and region",
            Page::Privacy => "Telemetry, permissions and screen lock",
            Page::Users => "Accounts on this device",
            Page::Accessibility => "Motion",
            Page::Apps => "Installed apps and defaults (browser: Firefox)",
            Page::Update => "Elogos OS and security updates",
        };
        ui.add_space(14.0);
        ui.label(RichText::new(title).size(24.0).strong().color(p.text));
        ui.label(RichText::new(subtitle).size(13.0).color(p.weak));
        ui.add_space(14.0);
        match self.page {
            Page::Wifi => self.page_wifi(ui),
            Page::Display => self.page_display(ui),
            Page::Sound => self.page_sound(ui),
            Page::Power => self.page_power(ui),
            Page::Appearance => self.page_appearance(ui),
            Page::Storage => self.page_storage(ui),
            Page::About => self.page_about(ui),
            Page::Home => self.home_ui(ui),
            extra_page => self.page_extra(ui, extra_page),
        }
        ui.add_space(20.0);
    }
}

impl eframe::App for SettingsApp {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        // Opaque clear: with a transparent clear, translucent cards
        // and the page fade composited over the desktop behind the
        // window (ghosting). Glass tint lives in the palette now,
        // over Settings' own opaque ground.
        if self.dark {
            Color32::from_rgb(28, 28, 34).to_normalized_gamma_f32()
        } else {
            Color32::from_rgb(242, 242, 245).to_normalized_gamma_f32()
        }
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        LIQUID.store(chess_ui::liquid_glass_enabled(ctx),
            std::sync::atomic::Ordering::Relaxed);
        apply_theme(ctx, self.dark);
        self.shot.tick(ctx);
        let p = pal(self.dark);

        self.poll_wifi(ctx);
        // Load each page's backend data on entry (not only first visit,
        // so battery/volume/network state is not stale on return).
        let entered = self.page != self.prev_page;
        if entered {
            self.page_changed_at = std::time::Instant::now();
        }
        if self.page.is_extra() && (entered || self.extra_loaded != Some(self.page)) {
            let page = self.page;
            self.load_extra(page);
        }
        // v27: no auto-maximise. v23-v26 maximising covered the dock
        // and notch and made the glass sidebar sit over other windows
        // (unreadable). 1080x680 default is full-size but leaves the
        // dock/notch visible; user can still maximise manually.
        self.maximized_sent = true;
        let _ = self.maximize_frames;
        match self.page {
            Page::Wifi if !self.wifi_loaded || entered => self.load_wifi(false),
            Page::Display if !self.display_loaded || entered => self.load_display(),
            Page::Sound if !self.sound_loaded || entered => self.load_sound(),
            Page::Power if !self.power_loaded || entered => self.load_power(),
            _ => {}
        }
        self.prev_page = self.page;
        // Escape goes back to General.
        if self.page != Page::Home
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && ctx.memory(|m| m.focused().is_none())
        {
            self.page = Page::Home;
        }

        egui::SidePanel::left("settings-sidebar")
            .exact_width(284.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(p.sidebar)
                .stroke(egui::Stroke::new(1.0_f32, p.border))
                .inner_margin(egui::Margin::same(0)))
            .show(ctx, |ui| {
                self.sidebar(ui);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg)
                .inner_margin(egui::Margin { left: 36, right: 36, top: 0, bottom: 0 }))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("settings-page")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(700.0);
                        // Page transition: 180ms fade + 10px rise.
                        let t = (self.page_changed_at.elapsed().as_secs_f32() / 0.18)
                            .clamp(0.0, 1.0);
                        let eased = 1.0 - (1.0 - t) * (1.0 - t);
                        if t < 1.0 {
                            ui.ctx().request_repaint();
                            ui.set_opacity(eased);
                            ui.add_space((1.0 - eased) * 10.0);
                        }
                        self.page_shell(ui);
                    });
            });
    }
}

fn selftest() -> i32 {
    let sys = load_sysinfo();
    println!("kernel: {}", sys.kernel);
    println!("cpu: {} ({} cores)", sys.cpu, sys.cores);
    println!("memory: {} total", fmt_bytes(sys.mem_total));
    println!("disk: {} total", fmt_bytes(sys.disk_total));

    // Connected AP first, then a stronger not-connected AP, same SSID:
    // the connected entry must survive dedupe.
    let nets = parse_wifi("*:HomeNet:40:WPA2\n:HomeNet:82:WPA2\n:Cafe\\:Free:55:--\n::55:WPA2\n");
    if nets.len() != 2 || !nets[0].in_use || nets[0].ssid != "HomeNet"
        || nets[1].ssid != "Cafe:Free" || nets[1].security != "Open"
    {
        println!("FAIL: wifi dedupe/parse wrong");
        return 1;
    }

    let (output, modes, current) = parse_xrandr(
        "HDMI-1 connected 1920x1080+1920+0 521mm x 293mm\n   1920x1080     60.00\neDP-1 connected primary 1366x768+0+0 344mm x 194mm\n   1366x768     60.00*+\n   1280x720      60.00\nDP-1 disconnected\n",
    );
    if output.as_deref() != Some("eDP-1") || modes.len() != 2 || current.as_deref() != Some("1366x768") {
        println!("FAIL: xrandr primary parse wrong: {:?} {:?} {:?}", output, modes, current);
        return 1;
    }
    let profiles = parse_profiles(
        "* balanced:\n    CpuDriver: intel_pstate\n    PlatformDriver: placeholder\n  performance:\n    CpuDriver: intel_pstate\n  power-saver:\n",
    );
    if profiles != vec!["balanced".to_string(), "performance".to_string(), "power-saver".to_string()] {
        println!("FAIL: power profile parse wrong: {:?}", profiles);
        return 1;
    }
    println!("pages: 22 (8 original + 14 v23)");
    println!("PASS");
    0
}

fn main() {
    let usage = "Usage: chess-settings\n  --selftest  run built-in checks";
    let cli = chess_ui::parse_cli("chess-settings", env!("CARGO_PKG_VERSION"), usage);
    chess_ui::reject_positional("chess-settings", usage, &cli);
    if cli.selftest {
        std::process::exit(selftest());
    }
    if let Err(e) = run_app("Settings", [1080.0, 680.0], SettingsApp::new()) {
        eprintln!("Settings failed to start: {}", e);
        std::process::exit(1);
    }
}
