//! Elogos OS shared theme — flat near-black WinRust-style look.
//! Solid #101010, hairline borders, flat cards, drawn vector icons.
//! No gradient, no glow, no blur: cheap on HD 400 / Celeron, readable.

use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Margin, Rect, RichText, Stroke,
    TextStyle, Visuals,
};

pub const ACCENT: Color32 = Color32::from_rgb(64, 156, 255);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(37, 110, 220);
pub const ACCENT2: Color32 = Color32::from_rgb(94, 220, 190);

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    // Ctrl+Q quits every Elogos app (standard desktop shortcut).
    if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q)) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    apply_flat_theme(ctx, dark);
}

/// Cap glibc malloc arenas before any GL/driver threads start.
/// Measured v11 (Xvfb, software GL): Welcome idle RSS 124.0 -> 116.8 MB
/// with MALLOC_ARENA_MAX=2; on the 4 GB target every arena is RAM the
/// user cannot use. mallopt is glibc; failure is ignored (musl etc.).
pub fn trim_malloc_arenas() {
    #[cfg(target_os = "linux")]
    unsafe {
        extern "C" { fn mallopt(param: i32, value: i32) -> i32; }
        const M_TRIM_THRESHOLD: i32 = -1;
        const M_ARENA_MAX: i32 = -8;
        mallopt(M_ARENA_MAX, 2);
        mallopt(M_TRIM_THRESHOLD, 64 * 1024);
    }
}

/// Shared light/dark choice for every Elogos app, persisted to
/// ~/.config/chess-os/theme ("dark"/"light"). Settings -> Appearance
/// and every app header toggle write it; all apps read it at start,
/// so the choice really is system-wide for Elogos apps.
pub fn load_dark() -> bool {
    let Some(home) = std::env::var_os("HOME") else { return true };
    let path = std::path::PathBuf::from(home).join(".config/chess-os/theme");
    !matches!(std::fs::read_to_string(path).ok().as_deref().map(str::trim), Some("light"))
}
pub fn save_dark(dark: bool) -> bool {
    let Some(home) = std::env::var_os("HOME") else { return false };
    let dir = std::path::PathBuf::from(home).join(".config/chess-os");
    std::fs::create_dir_all(&dir).is_ok()
        && std::fs::write(dir.join("theme"), if dark { "dark\n" } else { "light\n" }).is_ok()
}

/// Flat card frame (v5: formerly glass; solid fill, hairline, no shadow/glow).
pub fn glass_frame(ui: &egui::Ui) -> egui::Frame {
    if liquid_glass_enabled(ui.ctx()) {
        liquid_glass_frame(ui.visuals().dark_mode)
    } else {
        flat_card_frame(ui.visuals().dark_mode)
    }
}

pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let glass = liquid_glass_enabled(ui.ctx());
    let dark = ui.visuals().dark_mode;
    let resp = glass_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    if glass {
        paint_glass_rim(ui.painter(), resp.response.rect, dark);
    }
    resp.inner
}

// =====================================================================
// Liquid glass (opt-in preview, original egui implementation)
//
// Heitik asked to use al1h3n/liquid-rust. That library is wgpu-only:
// it needs a wgpu device/queue plus the app content rendered into a
// texture it can refract. Elogos apps are eframe/glow (OpenGL), so
// using it for real means switching all 9 apps to the wgpu backend
// and a render-to-texture pipeline — heavier, and HD 400 has no
// usable Vulkan, so wgpu would fall back to its GL backend anyway.
// It also cannot plug into KWin (the desktop glass is KWin's own
// blur/translucency effects). See liquid-glass/LIQUID-GLASS.md.
//
// This is the feasible subset, with zero new dependencies and no
// per-frame cost beyond a few dozen static shapes: translucent
// rim-lit cards (bright top specular edge, diagonal sheen, soft
// shadow, large squircle-ish radius) over a painted colour backdrop,
// so the translucency is actually visible. No backdrop blur or
// refraction — egui/glow cannot sample what is behind a card.
// Default OFF: the v5 flat look is unchanged until the user turns
// "Liquid glass" on in Welcome -> Appearance (persisted to
// ~/.config/chess-os/liquid-glass, shared by every Elogos app that
// uses card()/glass_frame()). CHESS_LIQUID_GLASS=1/0 overrides the
// file (screenshot proofs / testing).
// =====================================================================

pub fn load_liquid_glass() -> bool {
    if let Ok(v) = std::env::var("CHESS_LIQUID_GLASS") {
        return matches!(v.trim(), "1" | "on" | "true");
    }
    // v25: liquid glass is the Elogos OS look, default ON. Only an
    // explicit "off" (Welcome > Appearance) turns it off.
    let Some(home) = std::env::var_os("HOME") else { return true };
    let path = std::path::PathBuf::from(home).join(".config/chess-os/liquid-glass");
    !matches!(std::fs::read_to_string(path).ok().as_deref().map(str::trim), Some("off"))
}
pub fn save_liquid_glass(on: bool) -> bool {
    let Some(home) = std::env::var_os("HOME") else { return false };
    let dir = std::path::PathBuf::from(home).join(".config/chess-os");
    std::fs::create_dir_all(&dir).is_ok()
        && std::fs::write(dir.join("liquid-glass"), if on { "on\n" } else { "off\n" }).is_ok()
}

/// Cached in egui temp data so card() does not read the file per card
/// per frame. set_liquid_glass updates the cache immediately.
pub fn liquid_glass_enabled(ctx: &egui::Context) -> bool {
    let cached: Option<bool> = ctx.data_mut(|d| d.get_temp(egui::Id::new("chess-liquid-glass")));
    match cached {
        Some(v) => v,
        None => {
            let v = load_liquid_glass();
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("chess-liquid-glass"), v));
            v
        }
    }
}
pub fn set_liquid_glass(ctx: &egui::Context, on: bool) -> bool {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("chess-liquid-glass"), on));
    save_liquid_glass(on)
}

/// Translucent glass card: tinted see-through fill, bright rim,
/// large radius, soft drop shadow.
pub fn liquid_glass_frame(dark: bool) -> egui::Frame {
    // v25 real glass: translucent fill (wallpaper/KWin blur shows
    // through the transparent window), bright rim, squircle radius.
    // Alpha kept high enough that text stays readable over nebula.
    egui::Frame::new()
        .fill(if dark { rgba(44, 50, 70, 242) } else { rgba(255, 255, 255, 244) })
        .stroke(Stroke::new(1.0_f32, if dark { rgba(255, 255, 255, 92) } else { rgba(255, 255, 255, 170) }))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(14))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 12,
            spread: 0,
            color: rgba(0, 0, 0, if dark { 90 } else { 45 }),
        })
}

/// Specular rim + sheen painted over a glass card after its content:
/// a bright top edge fading at the corners and a faint diagonal
/// light wash in the top-left. Static shapes only.
fn paint_glass_rim(p: &egui::Painter, rect: Rect, dark: bool) {
    // Specular top lip + faint diagonal sheen, clipped by radius approx.
    let lip = Rect::from_min_max(
        egui::pos2(rect.left() + 18.0, rect.top() + 1.0),
        egui::pos2(rect.right() - 18.0, rect.top() + 2.2));
    p.rect_filled(lip, CornerRadius::same(1),
        rgba(255, 255, 255, if dark { 150 } else { 200 }));
    let sheen = Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, rect.top() + 3.0),
        egui::pos2(rect.right() - 2.0, rect.top() + (rect.height() * 0.42).min(46.0)));
    p.rect_filled(sheen, CornerRadius { nw: 15, ne: 15, sw: 6, se: 6 },
        rgba(255, 255, 255, if dark { 16 } else { 34 }));
    let caustic = Rect::from_min_max(
        egui::pos2(rect.left() + 24.0, rect.bottom() - 2.2),
        egui::pos2(rect.right() - 24.0, rect.bottom() - 1.0));
    p.rect_filled(caustic, CornerRadius::same(1),
        rgba(190, 220, 255, if dark { 70 } else { 90 }));
}

/// Colour backdrop for glass to sit over: deep ground plus soft
/// layered colour blobs (concentric alpha circles = cheap fake blur,
/// painted once per frame as ~24 static shapes, no animation, no
/// repaint loop). Call before the scroll/content area.
pub fn paint_liquid_backdrop(ui: &egui::Ui, rect: Rect, dark: bool) {
    // v25: translucent tint only - the real wallpaper (blurred by
    // KWin behind the transparent window) is the backdrop. Two soft
    // low-alpha glows echo the nebula; no rainbow, no solid fill.
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::ZERO,
        if dark { rgba(14, 16, 28, 246) } else { rgba(238, 242, 250, 246) });
    if dark {
        for (cx, cy, r, col) in [
            (0.16f32, 0.10f32, 0.42f32, rgba(96, 60, 190, 26)),
            (0.88, 0.92, 0.46, rgba(30, 90, 200, 24)),
        ] {
            let c = egui::pos2(rect.left() + rect.width() * cx,
                               rect.top() + rect.height() * cy);
            let rad = rect.width().max(rect.height()) * r;
            for i in (1..=5).rev() {
                p.circle_filled(c, rad * i as f32 / 5.0, col);
            }
        }
    }
}

pub fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(15.0).strong());
}

/// Left-aligned full-width row (egui's SelectableLabel centres its text,
/// which made file/process lists look wrong in v1). Paints a rounded
/// accent pill when selected, a faint pill on hover.
pub fn row_label(ui: &mut egui::Ui, selected: bool, text: &str, height: f32, weak: bool, indent: f32) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let dark = ui.visuals().dark_mode;
    let f = flat(dark);
    if selected {
        ui.painter().rect_filled(rect, CornerRadius::same(6), f.selected);
        let bar = Rect::from_min_max(rect.left_top(), egui::pos2(rect.left() + 3.0, rect.bottom()));
        ui.painter().rect_filled(bar, CornerRadius::same(2), f.accent);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), f.hover);
    }
    let color = if selected {
        f.text
    } else if weak {
        ui.visuals().weak_text_color.unwrap_or(ui.visuals().widgets.noninteractive.fg_stroke.color)
    } else {
        ui.visuals().widgets.noninteractive.fg_stroke.color
    };
    let font = FontId::new(14.0, FontFamily::Proportional);
    ui.painter().text(
        egui::pos2(rect.left() + 12.0 + indent, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        color,
    );
    resp
}

/// Drawn folder/file mark (yellow folder / document sheet, as File Manager).
pub fn file_mark(ui: &mut egui::Ui, is_dir: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 18.0), egui::Sense::hover());
    if is_dir { draw_folder(ui.painter(), rect); } else { draw_file(ui.painter(), rect, "", ui.visuals().dark_mode); }
}

/// Fixed-width left-aligned table header cell (allocate_ui_with_layout
/// shrinks to content, which misaligned v2-first-pass headers).
pub fn header_cell(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 28.0), egui::Sense::click());
    let color = ui.visuals().weak_text_color.unwrap_or(Color32::GRAY);
    ui.painter().text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::new(14.5, FontFamily::Proportional),
        color,
    );
    resp
}


/// Heitik's own liquid-glass icons (his 150-icon set), embedded at
/// 128px. Every Elogos app header and every Settings row uses the
/// matching icon from this set — no drawn-glyph tiles.
fn app_icon_bytes(name: &str) -> &'static [u8] {
    match name {
        "archive-manager" => include_bytes!("../assets/archive-manager.png").as_slice(),
        "browser" => include_bytes!("../assets/browser.png").as_slice(),
        "calculator" => include_bytes!("../assets/calculator.png").as_slice(),
        "calendar" => include_bytes!("../assets/calendar.png").as_slice(),
        "chess-os" | "elogos-os" => include_bytes!("../assets/elogos-os.png").as_slice(),
        "clock" => include_bytes!("../assets/clock.png").as_slice(),
        "disk-manager" => include_bytes!("../assets/disk-manager.png").as_slice(),
        "files" => include_bytes!("../assets/files.png").as_slice(),
        "image-viewer" => include_bytes!("../assets/image-viewer.png").as_slice(),
        "media-player" => include_bytes!("../assets/media-player.png").as_slice(),
        "notes" => include_bytes!("../assets/notes.png").as_slice(),
        "paint" => include_bytes!("../assets/paint.png").as_slice(),
        "pdf-viewer" => include_bytes!("../assets/pdf-viewer.png").as_slice(),
        "settings" => include_bytes!("../assets/settings.png").as_slice(),
        "settings-about" => include_bytes!("../assets/settings-about.png").as_slice(),
        "settings-accessibility" => include_bytes!("../assets/settings-accessibility.png").as_slice(),
        "settings-appearance" => include_bytes!("../assets/settings-appearance.png").as_slice(),
        "settings-backup" => include_bytes!("../assets/settings-backup.png").as_slice(),
        "settings-battery" => include_bytes!("../assets/settings-battery.png").as_slice(),
        "settings-bluetooth" => include_bytes!("../assets/settings-bluetooth.png").as_slice(),
        "settings-apps" => include_bytes!("../assets/settings-apps.png").as_slice(),
        "settings-date-time" => include_bytes!("../assets/settings-date-time.png").as_slice(),
        "settings-dock" => include_bytes!("../assets/settings-dock.png").as_slice(),
        "settings-display" => include_bytes!("../assets/settings-display.png").as_slice(),
        "settings-keyboard" => include_bytes!("../assets/settings-keyboard.png").as_slice(),
        "settings-language" => include_bytes!("../assets/settings-language.png").as_slice(),
        "settings-mouse" => include_bytes!("../assets/settings-mouse.png").as_slice(),
        "settings-network" => include_bytes!("../assets/settings-network.png").as_slice(),
        "settings-notifications" => include_bytes!("../assets/settings-notifications.png").as_slice(),
        "settings-power" => include_bytes!("../assets/settings-power.png").as_slice(),
        "settings-printer" => include_bytes!("../assets/settings-printer.png").as_slice(),
        "settings-privacy" => include_bytes!("../assets/settings-privacy.png").as_slice(),
        "settings-sound" => include_bytes!("../assets/settings-sound.png").as_slice(),
        "settings-storage" => include_bytes!("../assets/settings-storage.png").as_slice(),
        "settings-users" => include_bytes!("../assets/settings-users.png").as_slice(),
        "settings-wallpaper" => include_bytes!("../assets/settings-wallpaper.png").as_slice(),
        "task-manager" => include_bytes!("../assets/task-manager.png").as_slice(),
        "terminal" => include_bytes!("../assets/terminal.png").as_slice(),
        "text-editor" => include_bytes!("../assets/text-editor.png").as_slice(),
        "updater" => include_bytes!("../assets/updater.png").as_slice(),
        "welcome" => include_bytes!("../assets/welcome.png").as_slice(),
        _ => include_bytes!("../assets/elogos-os.png").as_slice(),
    }
}

/// Cached texture for one of Heitik's icons, by asset name
/// (e.g. "settings", "files", "settings-display").
pub fn app_icon(ctx: &egui::Context, name: &str) -> egui::TextureHandle {
    let id = egui::Id::new(("chess-app-icon", name));
    if let Some(tex) = ctx.data_mut(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return tex;
    }
    let bytes = app_icon_bytes(name);
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let image = (|| -> Option<egui::ColorImage> {
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let (w, h) = (info.width as usize, info.height as usize);
        let rgba: Vec<u8> = match info.color_type {
            png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
            png::ColorType::Rgb => buf[..w * h * 3].chunks_exact(3)
                .flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
            _ => return None,
        };
        Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba))
    })().unwrap_or_else(|| egui::ColorImage::new([1, 1], vec![Color32::TRANSPARENT]));
    let tex = ctx.load_texture(format!("chess-icon-{name}"), image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// Draw one of Heitik's icons into `rect`.
pub fn draw_app_icon(ui: &egui::Ui, rect: Rect, name: &str) {
    let tex = app_icon(ui.ctx(), name);
    ui.painter().image(tex.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
}

pub fn title_bar(ui: &mut egui::Ui, title: &str, dark: &mut bool) {
    flat_header(ui, title, "Elogos OS", "elogos-os", dark);
}

/// Classic app header: Heitik's own app icon, title + weak subtitle,
/// hairline below, Light/Dark toggle on the right. Solid surface,
/// no gradient, no glow, no emoji.
pub fn flat_header(ui: &mut egui::Ui, title: &str, subtitle: &str, icon: &str, dark: &mut bool) {
    let f = flat(*dark);
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
        draw_app_icon(ui, rect, icon);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(20.0).strong().color(f.text));
            ui.label(RichText::new(subtitle).size(12.0).color(f.weak));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if *dark { "Light" } else { "Dark" };
            if ui.button(RichText::new(label).size(13.0)).on_hover_text("Theme for all Elogos apps").clicked() { *dark = !*dark; save_dark(*dark); }
        });
    });
    ui.add_space(8.0);
    let r = ui.available_rect_before_wrap();
    ui.painter().line_segment([egui::pos2(r.left(), r.top()), egui::pos2(r.right(), r.top())], Stroke::new(1.0_f32, f.border));
    ui.add_space(10.0);
}

/// Flat bottom status bar (File Manager pattern): hairline on top,
/// weak 12px text left, optional right-aligned text.
pub fn flat_status_bar(ui: &mut egui::Ui, left: &str, right: &str, dark: bool) {
    let f = flat(dark);
    let r = ui.available_rect_before_wrap();
    ui.painter().line_segment([egui::pos2(r.left(), r.top()), egui::pos2(r.right(), r.top())], Stroke::new(1.0_f32, f.border));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(left).size(12.0).color(f.weak));
        if !right.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(right).size(12.0).color(f.weak));
            });
        }
    });
}

pub fn fmt_bytes(n: u64) -> String {
    const U: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 5 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} B", n)
    } else if v >= 1023.95 && i < 5 {
        format!("1.0 {}", U[i + 1])
    } else {
        format!("{:.1} {}", v, U[i])
    }
}

pub fn run_cmd(cmd: &str, args: &[&str]) -> Result<String, String> {
    match std::process::Command::new(cmd).args(args).output() {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout).to_string();
            if o.status.success() || !s.is_empty() {
                Ok(s)
            } else {
                Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
            }
        }
        Err(e) => Err(format!("{}: {}", cmd, e)),
    }
}

/// Like run_cmd but a non-zero exit is always an error (for actions
/// like mount/kill/set-volume where "printed something" is not success).
pub fn run_cmd_checked(cmd: &str, args: &[&str]) -> Result<String, String> {
    match std::process::Command::new(cmd).args(args).output() {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).to_string()),
        Ok(o) => {
            let e = String::from_utf8_lossy(&o.stderr).trim().to_string();
            Err(if e.is_empty() { format!("{} exited with {}", cmd, o.status) } else { e })
        }
        Err(e) => Err(format!("{}: {}", cmd, e)),
    }
}

pub fn spawn_cmd(cmd: &str, args: &[&str]) -> Result<(), String> {
    let mut child = std::process::Command::new(cmd)
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("{}: {}", cmd, e))?;
    // Reap the child on a side thread; dropping a Child without wait()
    // leaves a zombie for every file opened until this app exits.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// A relative path starting with '-' would be parsed as an option by
/// most CLI tools (unzip, ffplay, gio, ...). Prefixing "./" keeps it a
/// path for every tool, including ones without a "--" separator.
pub fn safe_path_arg(path: &str) -> String {
    if path.starts_with('-') {
        format!("./{}", path)
    } else {
        path.to_string()
    }
}

/// Parsed command line shared by every Elogos app.
pub struct Cli {
    pub positional: Vec<String>,
    pub selftest: bool,
}

/// Handle --help/--version/--selftest/-- uniformly. Unknown options are
/// an error (exit 2) instead of being silently treated as a file path
/// or ignored while the GUI launches.
pub fn parse_cli(name: &str, version: &str, usage: &str) -> Cli {
    let mut positional = Vec::new();
    let mut selftest = false;
    let mut literal = false;
    for arg in std::env::args().skip(1) {
        if literal {
            positional.push(arg);
        } else if arg == "--" {
            literal = true;
        } else if arg == "--selftest" {
            selftest = true;
        } else if arg == "-h" || arg == "--help" {
            println!("{name} {version}\n{usage}");
            std::process::exit(0);
        } else if arg == "-V" || arg == "--version" {
            println!("{name} {version}");
            std::process::exit(0);
        } else if arg.starts_with('-') && arg.len() > 1 {
            eprintln!("{name}: unknown option {arg}\n{usage}");
            std::process::exit(2);
        } else {
            positional.push(arg);
        }
    }
    Cli { positional, selftest }
}

/// Reject positional arguments for apps that take none.
pub fn reject_positional(name: &str, usage: &str, cli: &Cli) {
    if let Some(extra) = cli.positional.first() {
        eprintln!("{name}: unexpected argument {extra}\n{usage}");
        std::process::exit(2);
    }
}

/// Screenshot harness: CHESS_SCREENSHOT=/path.png captures after ~1s and exits.
/// Used for real running-app screenshots in tests.
pub struct Shot {
    frames: u32,
    path: Option<String>,
}
impl Shot {
    pub fn new() -> Self {
        Self { frames: 0, path: std::env::var("CHESS_SCREENSHOT").ok() }
    }
    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.path.is_none() {
            return;
        }
        self.frames += 1;
        ctx.request_repaint();
        if self.frames == 40 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let mut done = false;
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Screenshot { image, .. } = e {
                    if let Some(p) = &self.path {
                        if let Some(parent) = std::path::Path::new(p).parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let [w, h] = image.size;
                        let mut buf = Vec::with_capacity(w * h * 4);
                        for px in &image.pixels {
                            buf.extend_from_slice(&[px.r(), px.g(), px.b(), px.a()]);
                        }
                        if let Ok(f) = std::fs::File::create(p) {
                            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
                            enc.set_color(png::ColorType::Rgba);
                            enc.set_depth(png::BitDepth::Eight);
                            if let Ok(mut wr) = enc.write_header() {
                                let _ = wr.write_image_data(&buf);
                            }
                        }
                    }
                    done = true;
                }
            }
        });
        if done || self.frames > 300 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// Window clear colour: fully transparent in liquid-glass mode so
/// KWin blur + wallpaper show through translucent panels; opaque
/// theme colour otherwise. Apps return this from clear_color().
pub fn glass_clear_color(dark: bool) -> [f32; 4] {
    if load_liquid_glass() {
        [0.0, 0.0, 0.0, 0.0]
    } else if dark {
        Color32::from_rgb(30, 30, 32).to_normalized_gamma_f32()
    } else {
        Color32::from_rgb(246, 246, 248).to_normalized_gamma_f32()
    }
}

pub fn run_app<A: eframe::App + 'static>(title: &str, size: [f32; 2], app: A) -> eframe::Result<()> {
    trim_malloc_arenas();
    // CHESS_WINDOW=1280x800 forces the window size (screenshot proofs).
    let size = std::env::var("CHESS_WINDOW")
        .ok()
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            let (w, h) = (w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?);
            if w.is_finite() && h.is_finite() && w >= 320.0 && h >= 240.0 {
                Some([w.min(7680.0), h.min(4320.0)])
            } else {
                None
            }
        })
        .unwrap_or(size);
    // Wayland app_id / X11 class matching the .desktop file, so the
    // taskbar groups the window with its launcher icon.
    let app_id = match title {
        "Software Updater" => "chess-updater".to_string(),
        "Disk Manager" => "chess-disk-manager".to_string(),
        other => format!("chess-{}", other.to_lowercase().replace(' ', "-")),
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_app_id(app_id)
            .with_inner_size(size)
            .with_transparent(true)
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(title, opts, Box::new(|cc| {
        apply_theme(&cc.egui_ctx, true);
        Ok(Box::new(app))
    }))
}

// =====================================================================
// Flat theme (v4 proof: File Manager + Settings)
//
// Design inspiration: the WinRust project's published screenshots
// (MIT/Apache-2.0; see NOTICE.md at the repo root). WinRust is a
// Win32-only Windows shell replacement, so none of its code can run on
// Linux — this is an original egui implementation of a similar flat,
// near-black layout language: solid #101010 background (no gradient,
// no glow), flat panels, thin dividers, small outline icons drawn as
// vector shapes, and colourful rounded-square tiles in Settings.
// =====================================================================

/// Flat palette. Dark values sampled to sit next to the reference
/// screenshots: near-black ground, one step lighter cards, hairlines.
pub struct Flat {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub selected: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub bar_track: Color32,
}

pub fn flat(dark: bool) -> Flat {
    if dark {
        Flat {
            bg: Color32::from_rgb(30, 30, 32),
            sidebar: Color32::from_rgb(38, 38, 40),
            card: Color32::from_rgb(44, 44, 46),
            card_hover: Color32::from_rgb(52, 52, 54),
            selected: Color32::from_rgb(10, 132, 255),
            hover: Color32::from_rgb(50, 50, 52),
            border: Color32::from_rgb(58, 58, 60),
            text: Color32::from_rgb(242, 242, 242),
            weak: Color32::from_rgb(160, 160, 160),
            faint: Color32::from_rgb(120, 120, 120),
            accent: Color32::from_rgb(10, 132, 255),
            bar_track: Color32::from_rgb(58, 58, 58),
        }
    } else {
        Flat {
            bg: Color32::from_rgb(246, 246, 248),
            sidebar: Color32::from_rgb(236, 236, 238),
            card: Color32::from_rgb(255, 255, 255),
            card_hover: Color32::from_rgb(250, 250, 250),
            selected: Color32::from_rgb(222, 235, 250),
            hover: Color32::from_rgb(232, 232, 232),
            border: Color32::from_rgb(220, 220, 220),
            text: Color32::from_rgb(27, 27, 27),
            weak: Color32::from_rgb(97, 97, 97),
            faint: Color32::from_rgb(140, 140, 140),
            accent: Color32::from_rgb(0, 122, 255),
            bar_track: Color32::from_rgb(214, 214, 214),
        }
    }
}

pub fn apply_flat_theme(ctx: &egui::Context, dark: bool) {
    // Apps call this every frame; rebuilding Visuals+Style each time is
    // wasted CPU on a Celeron. Only re-apply when the mode changes.
    let liquid = liquid_glass_enabled(ctx);
    let cached: Option<(bool, bool)> = ctx.data_mut(|d| d.get_temp(egui::Id::new("chess-theme-dark")));
    if cached == Some((dark, liquid)) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("chess-theme-dark"), (dark, liquid)));
    let f = flat(dark);
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    if liquid {
        // Translucent window/panels: KWin blur frosts the wallpaper
        // behind. v29: alpha 242-248 (was 208-222). At 208 the Archive
        // Manager over Paint was see-through enough to read the app
        // behind it (v28 screenshot); glass rim/blur hint stays, text
        // and content behind no longer show through.
        v.panel_fill = if dark { rgba(20, 22, 34, 255) } else { rgba(242, 244, 250, 255) };
        v.window_fill = if dark { rgba(18, 20, 32, 255) } else { rgba(248, 249, 252, 255) };
        v.extreme_bg_color = if dark { rgba(10, 11, 18, 248) } else { rgba(255, 255, 255, 248) };
        v.faint_bg_color = if dark { rgba(255, 255, 255, 22) } else { rgba(255, 255, 255, 90) };
        v.code_bg_color = v.panel_fill;
    } else {
        v.panel_fill = f.bg;
        v.window_fill = if dark { Color32::from_rgb(28, 28, 28) } else { Color32::WHITE };
    }
    if !liquid {
        v.extreme_bg_color = if dark { Color32::from_rgb(12, 12, 12) } else { Color32::WHITE };
        v.faint_bg_color = f.hover;
        v.code_bg_color = f.bg;
    }
    v.weak_text_color = Some(f.weak);
    v.widgets.noninteractive.bg_fill = f.bg;
    v.widgets.noninteractive.weak_bg_fill = f.bg;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, f.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, f.border);
    v.widgets.inactive.bg_fill = if dark { Color32::from_rgb(38, 38, 38) } else { Color32::WHITE };
    v.widgets.inactive.weak_bg_fill = f.card;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, f.text);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, f.border);
    v.widgets.hovered.bg_fill = if dark { Color32::from_rgb(48, 48, 48) } else { Color32::from_rgb(240, 240, 240) };
    v.widgets.hovered.weak_bg_fill = f.card_hover;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, f.text);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, f.border);
    v.widgets.active.bg_fill = if dark { Color32::from_rgb(56, 56, 56) } else { Color32::from_rgb(226, 238, 252) };
    v.widgets.active.weak_bg_fill = v.widgets.active.bg_fill;
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, f.text);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, f.border);
    v.widgets.open.bg_fill = v.widgets.hovered.bg_fill;
    v.widgets.open.weak_bg_fill = f.card_hover;
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, f.text);
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, f.border);
    if liquid {
        v.widgets.noninteractive.bg_fill = if dark { rgba(255,255,255,14) } else { rgba(255,255,255,80) };
        v.widgets.noninteractive.weak_bg_fill = v.widgets.noninteractive.bg_fill;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, if dark { rgba(255,255,255,64) } else { rgba(120,130,150,90) });
        v.widgets.inactive.bg_fill = if dark { rgba(255,255,255,26) } else { rgba(255,255,255,120) };
        v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, if dark { rgba(255,255,255,80) } else { rgba(120,130,150,110) });
        v.widgets.hovered.bg_fill = if dark { rgba(255,255,255,44) } else { rgba(255,255,255,165) };
        v.widgets.hovered.weak_bg_fill = v.widgets.hovered.bg_fill;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, if dark { rgba(255,255,255,120) } else { rgba(90,110,140,140) });
        v.widgets.active.bg_fill = if dark { rgba(64,140,255,90) } else { rgba(0,122,255,55) };
        v.widgets.active.weak_bg_fill = v.widgets.active.bg_fill;
        v.widgets.open.bg_fill = v.widgets.hovered.bg_fill;
        v.widgets.open.weak_bg_fill = v.widgets.hovered.bg_fill;
        v.window_stroke = Stroke::new(1.0_f32, if dark { rgba(255,255,255,80) } else { rgba(120,130,150,110) });
    }
    v.selection.bg_fill = rgba(0, 103, 192, 210);
    v.selection.stroke = Stroke::new(1.0_f32, rgba(160, 210, 255, 200));
    v.hyperlink_color = f.accent;
    v.warn_fg_color = Color32::from_rgb(255, 176, 92);
    v.error_fg_color = Color32::from_rgb(255, 120, 120);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(if liquid { 10 } else { 6 });
        w.expansion = 0.0;
    }
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    if !liquid { v.window_stroke = Stroke::new(1.0_f32, f.border); }
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: rgba(0, 0, 0, 110) };
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size = egui::vec2(36.0, 32.0);
    style.spacing.icon_width = 18.0;
    style.spacing.icon_spacing = 6.0;
    style.spacing.slider_width = 240.0;
    style.spacing.slider_rail_height = 4.0;
    style.spacing.combo_width = 190.0;
    style.spacing.text_edit_width = 280.0;
    style.spacing.indent = 18.0;
    style.spacing.window_margin = Margin::same(14);
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.scroll.bar_width = 10.0;
    style.spacing.scroll.handle_min_length = 36.0;
    style.wrap_mode = Some(egui::TextWrapMode::Wrap);
    ctx.set_style(style);
}

/// Flat card frame for Settings pages (no glass, no shadow).
pub fn flat_card_frame(dark: bool) -> egui::Frame {
    let f = flat(dark);
    egui::Frame::new()
        .fill(if dark { Color32::from_rgb(30, 30, 30) } else { Color32::WHITE })
        .stroke(Stroke::new(1.0_f32, f.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
}

// ------------------------------------------------------------- icons
// Small outline icons drawn as vector shapes (no emoji, no icon font,
// no image assets). Coordinates are in a 24x24 box scaled to `rect`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Back,
    Forward,
    Up,
    Refresh,
    Cut,
    Copy,
    Paste,
    Rename,
    Delete,
    Search,
    Grid,
    List,
    Dots,
    Plus,
    Close,
    Home,
    Desktop,
    Download,
    Document,
    Picture,
    Music,
    Video,
    Trash,
    Pc,
    Drive,
    Folder,
    ChevronRight,
    ChevronDown,
    Monitor,
    Speaker,
    Bolt,
    Globe,
    Brush,
    Gear,
    Info,
    Storage,
    Wifi,
    Check,
    Activity,
    Archive,
    Play,
    Pause,
    Next,
    Prev,
    Eject,
    Usb,
}

fn arc_pts(center: egui::Pos2, r: f32, a0: f32, a1: f32, n: usize) -> Vec<egui::Pos2> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * (i as f32 / n as f32);
            egui::pos2(center.x + r * a.cos(), center.y + r * a.sin())
        })
        .collect()
}

/// Draw `icon` inside `rect` (assumed roughly square) in `color`.
/// `filled` switches tile glyphs to solid white shapes.
pub fn draw_icon(p: &egui::Painter, rect: Rect, icon: Icon, color: Color32, filled: bool) {
    let s = rect.width() / 24.0;
    let o = rect.min;
    let pt = |x: f32, y: f32| egui::pos2(o.x + x * s, o.y + y * s);
    let w = (1.6 * s).clamp(1.1, 2.6);
    let st = Stroke::new(w, color);
    let line = |a: (f32, f32), b: (f32, f32)| p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], st);
    let poly = |pts: &[(f32, f32)], close: bool| {
        let mut v: Vec<egui::Pos2> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
        if close {
            if let Some(first) = v.first().copied() {
                v.push(first);
            }
        }
        p.add(egui::Shape::line(v, st));
    };
    let fill_poly = |pts: &[(f32, f32)]| {
        let v: Vec<egui::Pos2> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
        p.add(egui::Shape::convex_polygon(v, color, Stroke::NONE));
    };
    let rrect = |x0: f32, y0: f32, x1: f32, y1: f32, _r: f32| {
        Rect::from_min_max(pt(x0, y0), pt(x1, y1))
    };
    match icon {
        Icon::Back => poly(&[(15.0, 5.0), (8.0, 12.0), (15.0, 19.0)], false),
        Icon::Forward => poly(&[(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)], false),
        Icon::Up => {
            line((12.0, 19.0), (12.0, 6.0));
            poly(&[(6.0, 11.0), (12.0, 5.0), (18.0, 11.0)], false);
        }
        Icon::Refresh => {
            let c = pt(12.0, 12.0);
            p.add(egui::Shape::line(arc_pts(c, 7.0 * s, -0.4, 4.6, 24), st));
            poly(&[(18.6, 4.2), (18.9, 9.4), (13.8, 8.6)], false);
        }
        Icon::Cut => {
            p.circle_stroke(pt(6.5, 6.5), 2.8 * s, st);
            p.circle_stroke(pt(6.5, 17.5), 2.8 * s, st);
            line((8.8, 8.4), (20.0, 19.0));
            line((8.8, 15.6), (20.0, 5.0));
        }
        Icon::Copy => {
            p.rect_stroke(rrect(9.0, 9.0, 20.0, 20.0, 2.0), CornerRadius::same((2.0 * s) as u8), st, egui::StrokeKind::Inside);
            poly(&[(5.0, 15.0), (5.0, 6.0), (6.0, 4.5), (15.0, 4.5)], false);
        }
        Icon::Paste => {
            p.rect_stroke(rrect(6.0, 5.0, 18.0, 20.0, 2.0), CornerRadius::same((2.0 * s) as u8), st, egui::StrokeKind::Inside);
            p.rect_filled(rrect(9.5, 3.0, 14.5, 7.0, 1.5), CornerRadius::same((1.5 * s) as u8), color);
        }
        Icon::Rename => {
            poly(&[(4.0, 20.0), (5.2, 15.2), (16.8, 3.6), (20.4, 7.2), (8.8, 18.8)], true);
            line((14.6, 5.8), (18.2, 9.4));
        }
        Icon::Delete | Icon::Trash => {
            line((4.5, 6.5), (19.5, 6.5));
            poly(&[(9.0, 6.5), (9.6, 3.8), (14.4, 3.8), (15.0, 6.5)], false);
            poly(&[(6.2, 6.5), (7.2, 20.0), (16.8, 20.0), (17.8, 6.5)], false);
            line((10.0, 10.0), (10.4, 16.5));
            line((14.0, 10.0), (13.6, 16.5));
        }
        Icon::Search => {
            p.circle_stroke(pt(10.5, 10.5), 6.0 * s, st);
            line((15.2, 15.2), (20.5, 20.5));
        }
        Icon::Grid => {
            for (x, y) in [(4.5, 4.5), (13.5, 4.5), (4.5, 13.5), (13.5, 13.5)] {
                p.rect_stroke(rrect(x, y, x + 6.0, y + 6.0, 1.2), CornerRadius::same(1), st, egui::StrokeKind::Inside);
            }
        }
        Icon::List => {
            for y in [6.0, 12.0, 18.0] {
                p.circle_filled(pt(5.0, y), 1.3 * s, color);
                line((9.0, y), (20.0, y));
            }
        }
        Icon::Dots => {
            for x in [5.0, 12.0, 19.0] {
                p.circle_filled(pt(x, 12.0), 1.5 * s, color);
            }
        }
        Icon::Plus => {
            line((12.0, 5.0), (12.0, 19.0));
            line((5.0, 12.0), (19.0, 12.0));
        }
        Icon::Close => {
            line((6.0, 6.0), (18.0, 18.0));
            line((18.0, 6.0), (6.0, 18.0));
        }
        Icon::Home => {
            poly(&[(4.0, 11.0), (12.0, 4.0), (20.0, 11.0)], false);
            poly(&[(6.5, 9.5), (6.5, 20.0), (17.5, 20.0), (17.5, 9.5)], false);
            poly(&[(10.0, 20.0), (10.0, 14.5), (14.0, 14.5), (14.0, 20.0)], false);
        }
        Icon::Desktop | Icon::Monitor => {
            if filled {
                p.rect_filled(rrect(3.5, 5.0, 20.5, 16.5, 2.0), CornerRadius::same((2.0 * s) as u8), color);
                p.rect_filled(rrect(10.8, 17.8, 13.2, 19.6, 0.5), CornerRadius::same(1), color);
                p.rect_filled(rrect(7.5, 19.6, 16.5, 21.0, 0.7), CornerRadius::same(1), color);
            } else {
                p.rect_stroke(rrect(3.5, 5.0, 20.5, 16.5, 2.0), CornerRadius::same((2.0 * s) as u8), st, egui::StrokeKind::Inside);
                line((12.0, 16.5), (12.0, 19.5));
                line((8.0, 20.5), (16.0, 20.5));
            }
        }
        Icon::Download => {
            line((12.0, 4.0), (12.0, 15.0));
            poly(&[(6.5, 10.0), (12.0, 15.8), (17.5, 10.0)], false);
            poly(&[(5.0, 17.5), (5.0, 20.0), (19.0, 20.0), (19.0, 17.5)], false);
        }
        Icon::Document => {
            poly(&[(7.0, 3.5), (14.5, 3.5), (18.0, 7.0), (18.0, 20.5), (7.0, 20.5)], true);
            poly(&[(14.5, 3.5), (14.5, 7.0), (18.0, 7.0)], false);
            line((9.8, 12.0), (15.2, 12.0));
            line((9.8, 15.5), (15.2, 15.5));
        }
        Icon::Picture => {
            p.rect_stroke(rrect(3.5, 5.0, 20.5, 19.0, 2.0), CornerRadius::same((2.0 * s) as u8), st, egui::StrokeKind::Inside);
            p.circle_stroke(pt(8.5, 9.5), 1.8 * s, st);
            poly(&[(4.5, 18.0), (10.0, 12.5), (14.0, 16.0), (16.5, 13.8), (19.5, 17.0)], false);
        }
        Icon::Music => {
            line((9.5, 18.5), (9.5, 6.0));
            line((18.5, 16.5), (18.5, 4.0));
            poly(&[(9.5, 6.0), (18.5, 4.0), (18.5, 7.2), (9.5, 9.2)], true);
            p.circle_stroke(pt(6.8, 18.5), 2.7 * s, st);
            p.circle_stroke(pt(15.8, 16.5), 2.7 * s, st);
        }
        Icon::Video => {
            p.rect_stroke(rrect(3.0, 6.5, 15.5, 17.5, 2.0), CornerRadius::same((2.0 * s) as u8), st, egui::StrokeKind::Inside);
            poly(&[(15.5, 10.5), (21.0, 7.5), (21.0, 16.5), (15.5, 13.5)], true);
        }
        Icon::Pc => {
            p.rect_stroke(rrect(4.0, 4.5, 20.0, 15.5, 2.0), CornerRadius::same((2.0 * s) as u8), st, egui::StrokeKind::Inside);
            line((12.0, 15.5), (12.0, 18.5));
            line((7.5, 20.0), (16.5, 20.0));
            p.circle_filled(pt(12.0, 10.0), 1.4 * s, color);
        }
        Icon::Drive => {
            // Stacked drive platters.
            for (i, y) in [6.0, 11.0, 16.0].iter().enumerate() {
                let r = rrect(4.0, *y, 20.0, y + 3.6, 1.8);
                if filled {
                    p.rect_filled(r, CornerRadius::same((1.8 * s) as u8), color);
                } else {
                    p.rect_stroke(r, CornerRadius::same((1.8 * s) as u8), st, egui::StrokeKind::Inside);
                    if i == 0 {
                        p.circle_filled(pt(16.8, y + 1.8), 0.9 * s, color);
                    }
                }
            }
        }
        Icon::Storage => {
            // Database cylinder: top ellipse, sides, two band arcs.
            let sw = if filled { 2.3 * s } else { w };
            let sst = Stroke::new(sw, color);
            let ell = |cy: f32, a0: f32, a1: f32| -> Vec<egui::Pos2> {
                (0..=24)
                    .map(|i| {
                        let a = a0 + (a1 - a0) * (i as f32 / 24.0);
                        pt(12.0 + 7.5 * a.cos(), cy + 2.8 * a.sin())
                    })
                    .collect()
            };
            p.add(egui::Shape::line(ell(6.0, 0.0, std::f32::consts::TAU), sst));
            line((4.5, 6.0), (4.5, 18.0));
            line((19.5, 6.0), (19.5, 18.0));
            p.add(egui::Shape::line(ell(12.0, 0.15, std::f32::consts::PI - 0.15), sst));
            p.add(egui::Shape::line(ell(18.0, 0.0, std::f32::consts::PI), sst));
        }
        Icon::Folder => {
            poly(&[(3.5, 19.0), (3.5, 6.5), (9.5, 6.5), (11.5, 9.0), (20.5, 9.0), (20.5, 19.0)], true);
        }
        Icon::ChevronRight => poly(&[(9.5, 5.5), (15.5, 12.0), (9.5, 18.5)], false),
        Icon::ChevronDown => poly(&[(5.5, 9.5), (12.0, 15.5), (18.5, 9.5)], false),
        Icon::Speaker => {
            if filled {
                fill_poly(&[(4.0, 9.5), (8.0, 9.5), (14.0, 4.5), (14.0, 19.5), (8.0, 14.5), (4.0, 14.5)]);
            } else {
                poly(&[(4.0, 9.5), (8.0, 9.5), (14.0, 4.5), (14.0, 19.5), (8.0, 14.5), (4.0, 14.5)], true);
            }
            let c = pt(15.5, 12.0);
            p.add(egui::Shape::line(arc_pts(c, 3.2 * s, -1.0, 1.0, 12), st));
            p.add(egui::Shape::line(arc_pts(c, 5.6 * s, -1.0, 1.0, 14), st));
        }
        Icon::Bolt => {
            let pts = [(13.2, 2.8), (5.6, 13.4), (10.8, 13.4), (9.6, 21.2), (18.2, 10.2), (12.8, 10.2)];
            if filled {
                fill_poly(&pts);
            } else {
                poly(&pts, true);
            }
        }
        Icon::Globe => {
            p.circle_stroke(pt(12.0, 12.0), 8.2 * s, st);
            // Meridian ellipse + equator.
            let ell: Vec<egui::Pos2> = (0..=28)
                .map(|i| {
                    let a = i as f32 / 28.0 * std::f32::consts::TAU;
                    pt(12.0 + 3.8 * a.cos(), 12.0 + 8.2 * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(ell, st));
            line((4.2, 9.2), (19.8, 9.2));
            line((4.2, 14.8), (19.8, 14.8));
        }
        Icon::Wifi => {
            let c = pt(12.0, 17.5);
            for r in [4.5, 8.0, 11.5] {
                p.add(egui::Shape::line(arc_pts(c, r * s, -2.35, -0.79, 18), st));
            }
            p.circle_filled(pt(12.0, 18.2), 1.7 * s, color);
        }
        Icon::Gear => {
            let c = pt(12.0, 12.0);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (dx, dy) = (a.cos(), a.sin());
                p.line_segment(
                    [egui::pos2(c.x + dx * 6.4 * s, c.y + dy * 6.4 * s),
                     egui::pos2(c.x + dx * 9.2 * s, c.y + dy * 9.2 * s)],
                    Stroke::new((2.6 * s).clamp(1.6, 3.4), color));
            }
            p.circle_stroke(c, 6.2 * s, st);
            p.circle_stroke(c, 2.4 * s, st);
        }
        Icon::Brush => {
            // Paint brush diagonal: handle + ferrule + tip.
            if filled {
                fill_poly(&[(17.8, 3.2), (20.8, 6.2), (12.6, 14.4), (9.6, 11.4)]);
                fill_poly(&[(9.2, 11.8), (12.2, 14.8), (8.6, 15.4), (5.4, 18.6), (3.4, 20.6), (5.0, 16.2), (8.4, 12.6)]);
            } else {
                poly(&[(17.8, 3.2), (20.8, 6.2), (12.6, 14.4), (9.6, 11.4)], true);
                poly(&[(9.2, 11.8), (12.2, 14.8), (8.6, 15.4), (4.2, 19.8), (8.4, 12.6)], true);
            }
        }
        Icon::Info => {
            if filled {
                p.circle_stroke(pt(12.0, 12.0), 8.4 * s, Stroke::new(2.2 * s, color));
            } else {
                p.circle_stroke(pt(12.0, 12.0), 8.4 * s, st);
            }
            p.circle_filled(pt(12.0, 8.2), 1.5 * s, color);
            line((12.0, 11.4), (12.0, 16.4));
        }
        Icon::Check => poly(&[(5.0, 12.5), (10.0, 17.5), (19.0, 6.5)], false),
        Icon::Activity => poly(&[(3.0, 12.0), (8.0, 12.0), (11.0, 5.0), (14.5, 19.0), (17.0, 12.0), (21.0, 12.0)], false),
        Icon::Archive => {
            p.rect_stroke(rrect(4.0, 5.0, 20.0, 9.5, 1.5), CornerRadius::same(2), st, egui::StrokeKind::Inside);
            poly(&[(5.5, 9.5), (5.5, 20.0), (18.5, 20.0), (18.5, 9.5)], false);
            line((10.0, 13.5), (14.0, 13.5));
        }
        Icon::Play => {
            if filled { fill_poly(&[(8.0, 5.0), (19.0, 12.0), (8.0, 19.0)]); }
            else { poly(&[(8.0, 5.0), (19.0, 12.0), (8.0, 19.0)], true); }
        }
        Icon::Pause => {
            if filled {
                p.rect_filled(rrect(7.0, 5.0, 10.5, 19.0, 1.0), CornerRadius::same(1), color);
                p.rect_filled(rrect(13.5, 5.0, 17.0, 19.0, 1.0), CornerRadius::same(1), color);
            } else { line((8.5, 5.0), (8.5, 19.0)); line((15.5, 5.0), (15.5, 19.0)); }
        }
        Icon::Next => {
            if filled { fill_poly(&[(6.0, 5.0), (15.0, 12.0), (6.0, 19.0)]); p.rect_filled(rrect(16.5, 5.0, 19.0, 19.0, 1.0), CornerRadius::same(1), color); }
            else { poly(&[(6.0, 5.0), (15.0, 12.0), (6.0, 19.0)], true); line((17.5, 5.0), (17.5, 19.0)); }
        }
        Icon::Prev => {
            if filled { fill_poly(&[(18.0, 5.0), (9.0, 12.0), (18.0, 19.0)]); p.rect_filled(rrect(5.0, 5.0, 7.5, 19.0, 1.0), CornerRadius::same(1), color); }
            else { poly(&[(18.0, 5.0), (9.0, 12.0), (18.0, 19.0)], true); line((6.5, 5.0), (6.5, 19.0)); }
        }
        Icon::Eject => {
            if filled { fill_poly(&[(12.0, 5.0), (19.0, 14.0), (5.0, 14.0)]); p.rect_filled(rrect(5.0, 16.5, 19.0, 19.0, 1.0), CornerRadius::same(1), color); }
            else { poly(&[(12.0, 5.0), (19.0, 14.0), (5.0, 14.0)], true); line((5.0, 18.0), (19.0, 18.0)); }
        }
        Icon::Usb => {
            p.rect_stroke(rrect(9.0, 3.0, 15.0, 8.0, 1.0), CornerRadius::same(1), st, egui::StrokeKind::Inside);
            line((12.0, 8.0), (12.0, 20.0));
            poly(&[(12.0, 13.0), (7.0, 10.0), (7.0, 7.0)], false);
            p.circle_stroke(pt(7.0, 6.0), 1.4 * s, st);
            poly(&[(12.0, 16.0), (17.0, 13.5), (17.0, 11.0)], false);
            p.rect_filled(rrect(15.6, 8.6, 18.4, 11.0, 0.5), CornerRadius::same(1), color);
        }
    }
}

/// Yellow folder (reference explorer style) drawn in `rect` (~20x16).
pub fn draw_folder(p: &egui::Painter, rect: Rect) {
    let back = Color32::from_rgb(232, 168, 32);
    let front = Color32::from_rgb(247, 201, 72);
    let tab = Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.04, rect.top() + rect.height() * 0.10),
        egui::pos2(rect.left() + rect.width() * 0.46, rect.top() + rect.height() * 0.34),
    );
    p.rect_filled(tab, CornerRadius { nw: 3, ne: 4, sw: 0, se: 0 }, back);
    let body = Rect::from_min_max(
        egui::pos2(rect.left(), rect.top() + rect.height() * 0.24),
        egui::pos2(rect.right(), rect.bottom()),
    );
    p.rect_filled(body, CornerRadius::same(3), back);
    // Front face, slightly lower and lighter, gives the open-folder read.
    let face = Rect::from_min_max(
        egui::pos2(rect.left(), rect.top() + rect.height() * 0.36),
        egui::pos2(rect.right(), rect.bottom()),
    );
    p.rect_filled(face, CornerRadius::same(3), front);
    let shine = Rect::from_min_max(face.left_top(), egui::pos2(face.right(), face.top() + 2.5));
    p.rect_filled(shine, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, rgba(255, 255, 255, 90));
}

/// Document sheet with folded corner; `ext` picks the label colour.
pub fn draw_file(p: &egui::Painter, rect: Rect, ext: &str, dark: bool) {
    let sheet = Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.22, rect.top()),
        egui::pos2(rect.right() - rect.width() * 0.22, rect.bottom()),
    );
    let fill = if dark { Color32::from_rgb(238, 240, 244) } else { Color32::WHITE };
    p.rect_filled(sheet, CornerRadius::same(2), fill);
    p.rect_stroke(sheet, CornerRadius::same(2), Stroke::new(1.0_f32, rgba(120, 130, 145, 170)), egui::StrokeKind::Inside);
    // Folded corner.
    let fold = sheet.width() * 0.34;
    let tri = vec![
        egui::pos2(sheet.right() - fold, sheet.top()),
        egui::pos2(sheet.right(), sheet.top() + fold),
        egui::pos2(sheet.right() - fold, sheet.top() + fold),
    ];
    p.add(egui::Shape::convex_polygon(tri, Color32::from_rgb(196, 204, 216), Stroke::NONE));
    let label = match ext.to_ascii_lowercase().as_str() {
        "md" | "txt" | "rs" | "toml" | "json" | "sh" => Color32::from_rgb(47, 128, 237),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => Color32::from_rgb(39, 174, 96),
        "mp3" | "wav" | "flac" | "ogg" => Color32::from_rgb(155, 81, 224),
        "mp4" | "mkv" | "webm" | "mov" => Color32::from_rgb(235, 87, 87),
        "zip" | "tar" | "gz" | "xz" | "deb" => Color32::from_rgb(242, 153, 74),
        "pdf" => Color32::from_rgb(220, 53, 53),
        _ => Color32::from_rgb(140, 150, 165),
    };
    // Text lines in the label colour, like a tiny document preview.
    for i in 0..3 {
        let y = sheet.top() + sheet.height() * (0.42 + 0.18 * i as f32);
        let x1 = if i == 2 { sheet.right() - sheet.width() * 0.38 } else { sheet.right() - sheet.width() * 0.18 };
        p.line_segment(
            [egui::pos2(sheet.left() + sheet.width() * 0.18, y), egui::pos2(x1, y)],
            Stroke::new(1.6_f32, label),
        );
    }
}
