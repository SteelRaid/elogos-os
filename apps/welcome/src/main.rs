//! Elogos Welcome — first-run app for Elogos OS.
//! Branding, quick links to the Elogos apps, one-click setup for
//! Windows apps (Wine + Bottles), Android apps (Waydroid) and the
//! ClamAV antivirus, theme choice, and a "show on startup" toggle.
//!
//! Startup behaviour: the package ships
//! /etc/xdg/autostart/chess-welcome.desktop running
//! `chess-welcome --autostart`. With --autostart the app exits
//! silently when ~/.config/chess-os/welcome-done exists (the user
//! unticked "Show on startup"); launched by hand it always opens.
//!
//! Setup buttons run the shipped scripts (installed by this package
//! to /usr/share/chess-os/scripts/) in a terminal with --apply, so
//! the user sees the install and types their sudo password there.
//! The scripts use sudo internally and write user config (flatpak,
//! xdg-mime), so they must NOT run as root via pkexec.

use chess_ui::{apply_theme, flat, flat_status_bar, run_app, spawn_cmd, Icon, Shot};
use egui::{Color32, CornerRadius, RichText};
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ paths

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/chess-os"))
}
fn welcome_done_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("welcome-done"))
}
/// "Show on startup" is on while the welcome-done marker is absent.
fn show_on_startup() -> bool {
    welcome_done_path().map(|p| !p.exists()).unwrap_or(true)
}
fn set_show_on_startup(show: bool) -> Result<(), String> {
    let path = welcome_done_path().ok_or("HOME is not set")?;
    if show {
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {}", path.display(), e)),
        }
    } else {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
        }
        std::fs::write(&path, "welcome done\n").map_err(|e| format!("{}: {}", path.display(), e))
    }
}

/// Where a shipped setup script may live, best first. The chess-welcome
/// package installs them to /usr/share/chess-os/scripts/; the os-pack
/// and repo-relative entries cover ISO layouts and dev checkouts.
fn script_candidates(name: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = std::env::var_os("CHESS_OS_SCRIPTS") {
        out.push(PathBuf::from(dir).join(name));
    }
    out.push(PathBuf::from("/usr/share/chess-os/scripts").join(name));
    out.push(PathBuf::from("/usr/lib/chess-os").join(name));
    out.push(PathBuf::from("/opt/chess-os/scripts").join(name));
    if let Some(home) = std::env::var_os("HOME") {
        out.push(PathBuf::from(&home).join("os-pack").join(name));
    }
    out.push(PathBuf::from("os-pack").join(name));
    out.push(PathBuf::from("scripts").join(name));
    out
}
fn find_script(name: &str) -> Option<PathBuf> {
    script_candidates(name).into_iter().find(|p| p.is_file())
}

/// First executable with this name on PATH.
fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let cand = dir.join(name);
        if is_executable(&cand) {
            return Some(cand);
        }
    }
    None
}
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}
fn first_on_path(names: &[&str]) -> Option<String> {
    names.iter().find(|n| which(n).is_some()).map(|n| n.to_string())
}

/// Installer launch command, matching chess-install.desktop
/// (Exec=pkexec calamares). None when Calamares is absent — the
/// installed system removes it, so the Install CTA hides there.
fn install_command(pkexec: bool, calamares: bool) -> Option<(&'static str, &'static [&'static str])> {
    match (pkexec, calamares) {
        (true, true) => Some(("pkexec", &["calamares"])),
        (false, true) => Some(("calamares", &[])),
        _ => None,
    }
}

const TERMINALS: &[&str] = &[
    "chess-suite-terminal",
    "goose-terminal",
    "konsole",
    "gnome-terminal",
    "foot",
    "alacritty",
    "kitty",
    "xterm",
];

/// Command that runs `script --apply` in a terminal and keeps the
/// window open afterwards so the result (or error) stays readable.
/// Terminals disagree on the "run this" flag: gnome-terminal wants
/// `--`, the rest accept `-e`.
fn terminal_command(terminal: &str, script: &Path) -> (String, Vec<String>) {
    let inner = format!(
        "bash {} --apply; echo; echo 'Setup finished. Press Enter to close.'; read _",
        shell_quote(&script.to_string_lossy())
    );
    let args = if terminal == "gnome-terminal" {
        vec!["--".into(), "bash".into(), "-c".into(), inner]
    } else {
        vec!["-e".into(), "bash".into(), "-c".into(), inner]
    };
    (terminal.to_string(), args)
}
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

// -------------------------------------------------------------------- app

struct SetupItem {
    title: &'static str,
    desc: &'static str,
    script: &'static str,
    icon: Icon,
    tile: Color32,
    /// Binary whose presence means "already set up".
    probe: &'static str,
}

const SETUP: &[SetupItem] = &[
    SetupItem {
        title: "Windows apps",
        desc: "Wine + Bottles, so .exe programs can run. The shipped script also sets up Android apps in the same run.",
        script: "windows-android-setup.sh",
        icon: Icon::Pc,
        tile: Color32::from_rgb(0, 120, 215),
        probe: "wine",
    },
    SetupItem {
        title: "Android apps",
        desc: "Waydroid, so .apk apps can run (Wayland session). The shipped script also sets up Windows apps in the same run.",
        script: "windows-android-setup.sh",
        icon: Icon::Globe,
        tile: Color32::from_rgb(34, 181, 115),
        probe: "waydroid",
    },
    SetupItem {
        title: "Antivirus",
        desc: "ClamAV with a weekly scan. No ads, no resident daemon eating RAM.",
        script: "antivirus.sh",
        icon: Icon::Check,
        tile: Color32::from_rgb(147, 99, 220),
        probe: "clamscan",
    },
];

/// Window size, budgeted for the 1280x800 target screen with the
/// FluidWin notch on top and the liquid-glass dock at the bottom:
/// 800 - 32 (notch) - 88 (dock + margin) - 32 (KWin title bar)
/// = 648 inner height, so the window never slides under either.
/// 920 wide leaves 180 px each side on 1280. The layout below is
/// compact enough that hero + Install card + all six Get-started
/// cards are fully visible in this height (live session, the
/// tallest case); Optional setup / Appearance scroll below.
const WINDOW_W: f32 = 920.0;
const WINDOW_H: f32 = 648.0;

struct Welcome {
    dark: bool,
    liquid: bool,
    shot: Shot,
    show_startup: bool,
    status: String,
    status_err: bool,
    /// (installed, script_found) per SETUP item, probed once — the old
    /// code stat'ed PATH + 7 script dirs per item on EVERY frame.
    probes: Vec<(bool, bool)>,
    ram_line: String,
    /// Calamares present (live session): show the Install CTA.
    installer: Option<(&'static str, &'static [&'static str])>,
}

fn probe_all() -> Vec<(bool, bool)> {
    SETUP.iter().map(|i| (which(i.probe).is_some(), find_script(i.script).is_some())).collect()
}
/// Real RAM from /proc/meminfo, e.g. "3.8 GB RAM · 2.1 GB available".
fn ram_line() -> String {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else { return String::new() };
    let kb = |key: &str| text.lines().find_map(|l| l.strip_prefix(key))
        .and_then(|r| r.trim().trim_end_matches("kB").trim().parse::<u64>().ok());
    match (kb("MemTotal:"), kb("MemAvailable:")) {
        (Some(t), Some(a)) => format!("{} RAM · {} available", chess_ui::fmt_bytes(t * 1024), chess_ui::fmt_bytes(a * 1024)),
        _ => String::new(),
    }
}

impl Welcome {
    fn new() -> Self {
        Self {
            dark: chess_ui::load_dark(),
            liquid: chess_ui::load_liquid_glass(),
            shot: Shot::new(),
            show_startup: show_on_startup(),
            status: String::new(),
            status_err: false,
            probes: probe_all(),
            ram_line: ram_line(),
            installer: install_command(which("pkexec").is_some(), which("calamares").is_some()),
        }
    }

    fn set_status(&mut self, msg: String, err: bool) {
        self.status = msg;
        self.status_err = err;
    }

    fn launch(&mut self, label: &str, candidates: &[&str]) {
        match first_on_path(candidates) {
            Some(bin) => match spawn_cmd(&bin, &[]) {
                Ok(()) => self.set_status(format!("Opening {}…", label), false),
                Err(e) => self.set_status(format!("Could not open {}: {}", label, e), true),
            },
            None => self.set_status(
                format!("{} is not installed yet (looked for {}).", label, candidates.join(", ")),
                true,
            ),
        }
    }

    fn run_setup(&mut self, item: &SetupItem) {
        let Some(script) = find_script(item.script) else {
            self.set_status(
                format!(
                    "Setup script {} not found (expected in /usr/share/chess-os/scripts/).",
                    item.script
                ),
                true,
            );
            return;
        };
        let Some(term) = first_on_path(TERMINALS) else {
            self.set_status(
                "No terminal found to run the setup in. Install a terminal, then try again.".into(),
                true,
            );
            return;
        };
        let (cmd, args) = terminal_command(&term, &script);
        let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        match spawn_cmd(&cmd, &arg_refs) {
            Ok(()) => self.set_status(
                format!("{} setup opened in {} — follow it there; it asks for your password.", item.title, term),
                false,
            ),
            Err(e) => self.set_status(format!("Could not start {} setup: {}", item.title, e), true),
        }
    }
}

impl Welcome {
    fn launch_install(&mut self) {
        let Some((cmd, args)) = self.installer else { return };
        match spawn_cmd(cmd, args) {
            Ok(()) => self.set_status("Opening the Elogos OS installer…".into(), false),
            Err(e) => self.set_status(format!("Could not open the installer: {}", e), true),
        }
    }

    /// "Show on startup" opt-out. Rendered directly under the hero
    /// so it is visible on the first screen without scrolling (it
    /// used to sit below quick links, setup and appearance).
    fn startup_opt_out(&mut self, ui: &mut egui::Ui) {
        let mut show = self.show_startup;
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut show, "Show on startup").changed() {
                match set_show_on_startup(show) {
                    Ok(()) => {
                        self.show_startup = show;
                        self.set_status(
                            if show {
                                "Welcome will show on startup.".into()
                            } else {
                                "Welcome won't show on startup. Open it any time from the app menu.".into()
                            },
                            false,
                        );
                    }
                    Err(e) => self.set_status(format!("Could not save that choice: {}", e), true),
                }
            }
            ui.label(
                RichText::new("Untick to stop Welcome opening at login.")
                    .size(12.0)
                    .weak(),
            );
        });
    }
}

impl eframe::App for Welcome {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        chess_ui::glass_clear_color(self.dark)
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(ctx, self.dark);
        self.shot.tick(ctx);
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            self.probes = probe_all();
            self.ram_line = ram_line();
            self.set_status("Status refreshed.".into(), false);
        }
        let f = flat(self.dark);

        let status_frame = egui::Frame::side_top_panel(&ctx.style())
            .inner_margin(egui::Margin { left: 16, right: 16, top: 8, bottom: 10 });
        egui::TopBottomPanel::bottom("welcome_status")
            .frame(status_frame)
            .show(ctx, |ui| {
            let right = if self.show_startup {
                "Shows on startup"
            } else {
                "Won't show on startup"
            };
            if self.status.is_empty() {
                flat_status_bar(ui, "Elogos OS · no ads, no telemetry", right, self.dark);
            } else {
                let color = if self.status_err {
                    Color32::from_rgb(255, 120, 120)
                } else {
                    f.accent
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&self.status).size(12.5).color(color));
                });
            }
        });

        let central_frame = egui::Frame::central_panel(&ctx.style())
            .inner_margin(egui::Margin::ZERO);
        egui::CentralPanel::default().frame(central_frame).show(ctx, |ui| {
            if self.liquid {
                // Colour backdrop first, so the translucent glass
                // cards have something to show through.
                let bg = ui.max_rect();
                chess_ui::paint_liquid_backdrop(ui, bg, self.dark);
            }
            // Non-floating scrollbar: it allocates its own space
            // instead of floating over (clipping) the right edge
            // of the cards and the Light/Dark button.
            ui.spacing_mut().scroll.floating = false;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
              // One gutter for all content, so no card touches the
              // window edge or the scrollbar; bottom margin keeps
              // the last row clear of the scroll-area edge.
              egui::Frame::new()
                .inner_margin(egui::Margin { left: 16, right: 16, top: 6, bottom: 18 })
                .show(ui, |ui| {
                ui.set_width(ui.available_width());
                // Hero is the header: KWin already draws the window
                // title bar, so no second in-app title bar here.
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(68.0, 68.0), egui::Sense::hover());
                    chess_ui::draw_app_icon(ui, rect, "elogos-os");
                    ui.add_space(12.0);
                    // Reserve the Light/Dark button's width so the
                    // hero text wraps instead of pushing it under
                    // the scrollbar. RAM line lives by Refresh
                    // status below, not in the hero (height).
                    let hero_text_w = (ui.available_width() - 84.0).max(200.0);
                    ui.vertical(|ui| {
                        ui.set_width(hero_text_w);
                        ui.label(RichText::new("Welcome to Elogos OS").size(28.0).strong().color(f.text));
                        ui.label(
                            RichText::new("Light. Fast. Yours. No ads, no telemetry — your computer, your move.")
                                .size(13.5)
                                .color(f.weak),
                        );
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for chip in ["Liquid glass", "No ads", "Fast on 4 GB", "v31"] {
                                egui::Frame::new()
                                    .fill(f.card)
                                    .stroke(egui::Stroke::new(0.5_f32, f.border))
                                    .corner_radius(CornerRadius::same(20))
                                    .inner_margin(egui::Margin { left: 10, right: 10, top: 3, bottom: 3 })
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(chip).size(11.5).color(f.accent));
                                    });
                            }
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        let label = if self.dark { "Light" } else { "Dark" };
                        if ui.button(RichText::new(label).size(13.0))
                            .on_hover_text("Theme for all Elogos apps").clicked() {
                            self.dark = !self.dark;
                            chess_ui::save_dark(self.dark);
                        }
                    });
                });
                ui.add_space(8.0);
                self.startup_opt_out(ui);
                ui.add_space(10.0);

                // ------------------------------------------- install CTA
                // Live session only: Calamares is removed on install,
                // so this card never shows on an installed system.
                if self.installer.is_some() {
                    let clicked = chess_ui::card(ui, |ui| {
                        // Button inline on the right, not a second
                        // row: one row tall, nothing cut at the
                        // bottom of the first screen.
                        let mut clicked = false;
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(44.0, 44.0),
                                egui::Sense::hover(),
                            );
                            chess_ui::draw_app_icon(ui, rect, "elogos-os");
                            ui.add_space(4.0);
                            let text_w = (ui.available_width() - 132.0).max(180.0);
                            ui.vertical(|ui| {
                                ui.set_width(text_w);
                                ui.label(
                                    RichText::new("Install Elogos OS")
                                        .size(16.0)
                                        .strong()
                                        .color(f.text),
                                );
                                ui.label(
                                    RichText::new("You are running the live session. Install Elogos OS on this computer to keep your files and settings.")
                                        .size(12.5)
                                        .color(f.weak),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                clicked = ui
                                    .button(RichText::new("Install…").size(14.0).strong())
                                    .on_hover_text("Install Elogos OS on this computer")
                                    .clicked();
                            });
                        });
                        clicked
                    });
                    if clicked {
                        self.launch_install();
                    }
                    ui.add_space(12.0);
                }

                // ------------------------------------------- quick links
                chess_ui::section_title(ui, "Get started");
                ui.add_space(4.0);
                let links: [(&str, &str, &str, &[&str]); 6] = [
                    ("Files", "Browse your folders", "files", &["chess-suite-files"]),
                    ("Firefox", "Browse the web", "browser", &["firefox"]),
                    ("Settings", "Wi-Fi, display, sound, power", "settings", &["chess-settings"]),
                    ("Terminal", "Command line", "terminal", TERMINALS),
                    ("Software Updater", "Keep Elogos OS up to date", "updater", &["chess-updater"]),
                    ("Disk Manager", "Drives and storage", "disk-manager", &["chess-disk-manager"]),
                ];
                // Two columns at the 1280x800 size; one column on
                // a narrow window, where two would squeeze the
                // label/button and clip the card contents.
                let cols_n = if ui.available_width() < 720.0 { 1 } else { 2 };
                ui.columns(cols_n, |cols| {
                    for (i, (label, desc, icon, bins)) in links.iter().enumerate() {
                        let ui = &mut cols[i % cols_n];
                        // "Open" inline on the right (the card title
                        // already names the app): each row is one
                        // card tall, so all six fit the first
                        // screen instead of row two being cut in
                        // half at the scroll-area edge.
                        let clicked = chess_ui::card(ui, |ui| {
                            let mut clicked = false;
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(40.0, 40.0),
                                    egui::Sense::hover(),
                                );
                                chess_ui::draw_app_icon(ui, rect, icon);
                                ui.add_space(2.0);
                                let text_w = (ui.available_width() - 88.0).max(120.0);
                                ui.vertical(|ui| {
                                    ui.set_width(text_w);
                                    ui.label(RichText::new(*label).size(15.0).strong());
                                    ui.label(RichText::new(*desc).size(12.5).weak());
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        clicked = ui
                                            .button("Open")
                                            .on_hover_text(format!("Open {}", label))
                                            .clicked();
                                    },
                                );
                            });
                            clicked
                        });
                        if clicked {
                            self.launch(label, bins);
                        }
                        ui.add_space(8.0);
                    }
                });

                // ---------------------------------------------- setup
                ui.add_space(4.0);
                chess_ui::section_title(ui, "Optional setup");
                ui.label(
                    RichText::new("Each button runs the shipped Elogos OS script in a terminal, so you see exactly what it installs.")
                        .size(12.5)
                        .weak(),
                );
                ui.add_space(4.0);
                for (idx, item) in SETUP.iter().enumerate() {
                    let (installed, script_found) = self.probes.get(idx).copied().unwrap_or((false, false));
                    let clicked = chess_ui::card(ui, |ui| {
                        // Button inline on the right, text width
                        // reserved first so the description wraps
                        // inside the card instead of running under
                        // the button / past the card edge.
                        let mut clicked = false;
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, CornerRadius::same(9), item.tile);
                            chess_ui::draw_icon(
                                ui.painter(),
                                rect.shrink(8.0),
                                item.icon,
                                Color32::WHITE,
                                true,
                            );
                            ui.add_space(2.0);
                            let text_w = (ui.available_width() - 124.0).max(160.0);
                            ui.vertical(|ui| {
                                ui.set_width(text_w);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(item.title).size(15.0).strong());
                                    let (txt, col) = if installed {
                                        ("Installed", Color32::from_rgb(94, 220, 160))
                                    } else if script_found {
                                        ("Not set up yet", f.weak)
                                    } else {
                                        ("Script missing", Color32::from_rgb(255, 176, 92))
                                    };
                                    ui.label(RichText::new(txt).size(12.0).color(col));
                                });
                                ui.label(RichText::new(item.desc).size(12.5).weak());
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    clicked = ui
                                        .add_enabled(
                                            script_found,
                                            egui::Button::new(if installed {
                                                "Run again"
                                            } else {
                                                "Set up"
                                            }),
                                        )
                                        .on_hover_text(if installed {
                                            format!("Run {} setup again", item.title)
                                        } else {
                                            format!("Set up {}", item.title)
                                        })
                                        .clicked();
                                },
                            );
                        });
                        clicked
                    });
                    if clicked {
                        self.run_setup(item);
                    }
                    ui.add_space(8.0);
                }

                // ------------------------------------------- appearance
                chess_ui::section_title(ui, "Appearance");
                ui.add_space(4.0);
                chess_ui::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Theme for all Elogos apps:");
                        if ui.selectable_label(self.dark, "Dark").clicked() && !self.dark {
                            self.dark = true;
                            chess_ui::save_dark(true);
                        }
                        if ui.selectable_label(!self.dark, "Light").clicked() && self.dark {
                            self.dark = false;
                            chess_ui::save_dark(false);
                        }
                    });
                    ui.add_space(6.0);
                    let mut liquid = self.liquid;
                    if ui.checkbox(&mut liquid, "Liquid glass").changed() {
                        self.liquid = liquid;
                        let saved = chess_ui::set_liquid_glass(ctx, liquid);
                        self.set_status(
                            if liquid {
                                "Liquid glass on — translucent cards in Elogos apps. Turn it off here any time.".into()
                            } else {
                                "Liquid glass off — back to the flat look.".into()
                            },
                            !saved,
                        );
                    }
                    ui.label(
                        RichText::new("Translucent rim-lit glass over your wallpaper, frosted by KWin blur. Applies to Welcome, Settings and Elogos apps using shared cards.")
                            .size(12.0)
                            .weak(),
                    );
                });
                ui.add_space(12.0);

                // "Show on startup" opt-out lives under the hero
                // (first screen), not down here below the scroll.
                ui.horizontal(|ui| {
                    if ui.button("Refresh status (F5)").clicked() {
                        self.probes = probe_all();
                        self.ram_line = ram_line();
                        self.set_status("Status refreshed.".into(), false);
                    }
                    if !self.ram_line.is_empty() {
                        ui.label(RichText::new(&self.ram_line).size(12.5).weak());
                    }
                });
                ui.add_space(6.0);
                if ui.button("Done").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                }); // gutter frame
            }); // scroll area
        }); // central panel
    }
}

// ---------------------------------------------------------------- selftest

fn selftest() -> Result<(), String> {
    // welcome-done roundtrip in a temp HOME.
    let tmp = std::env::temp_dir().join(format!("chess-welcome-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let old_home = std::env::var_os("HOME");
    std::env::set_var("HOME", &tmp);
    let check = (|| -> Result<(), String> {
        if !show_on_startup() {
            return Err("fresh HOME must show on startup".into());
        }
        set_show_on_startup(false)?;
        if show_on_startup() {
            return Err("welcome-done written but still showing".into());
        }
        let marker = tmp.join(".config/chess-os/welcome-done");
        if !marker.is_file() {
            return Err("marker not at ~/.config/chess-os/welcome-done".into());
        }
        set_show_on_startup(true)?;
        if !show_on_startup() || marker.exists() {
            return Err("re-enabling must remove the marker".into());
        }
        set_show_on_startup(true)?; // idempotent
        // Liquid glass choice roundtrip (v25: default on).
        if !chess_ui::load_liquid_glass() {
            return Err("liquid glass must default on".into());
        }
        if !chess_ui::save_liquid_glass(true) || !chess_ui::load_liquid_glass() {
            return Err("liquid glass on not persisted".into());
        }
        if !chess_ui::save_liquid_glass(false) || chess_ui::load_liquid_glass() {
            return Err("liquid glass off not persisted".into());
        }
        Ok(())
    })();
    match old_home {
        Some(h) => std::env::set_var("HOME", h),
        None => std::env::remove_var("HOME"),
    }
    let _ = std::fs::remove_dir_all(&tmp);
    check?;

    // Script lookup honours CHESS_OS_SCRIPTS and finds real files only.
    let dir = std::env::temp_dir().join(format!("chess-welcome-scripts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("antivirus.sh"), "#!/bin/bash\n").map_err(|e| e.to_string())?;
    std::env::set_var("CHESS_OS_SCRIPTS", &dir);
    let found = find_script("antivirus.sh");
    let missing = find_script("no-such-script.sh");
    std::env::remove_var("CHESS_OS_SCRIPTS");
    let _ = std::fs::remove_dir_all(&dir);
    if found.as_deref() != Some(dir.join("antivirus.sh").as_path()) {
        return Err(format!("script lookup wrong: {:?}", found));
    }
    if missing.is_some() {
        return Err("missing script reported found".into());
    }

    // Terminal command shapes + quoting.
    let (cmd, args) = terminal_command("konsole", Path::new("/usr/share/chess-os/scripts/antivirus.sh"));
    if cmd != "konsole" || args[0] != "-e" || !args[3].contains("--apply") {
        return Err(format!("konsole command wrong: {} {:?}", cmd, args));
    }
    let (_, args) = terminal_command("gnome-terminal", Path::new("/tmp/a'b.sh"));
    if args[0] != "--" || !args[3].contains("'\\''") {
        return Err(format!("gnome-terminal command/quoting wrong: {:?}", args));
    }
    if shell_quote("plain") != "'plain'" {
        return Err("shell_quote wrong".into());
    }
    // Install CTA command: pkexec calamares on live, hidden installed.
    if install_command(true, true) != Some(("pkexec", &["calamares"][..]))
        || install_command(false, true) != Some(("calamares", &[][..]))
        || install_command(true, false).is_some()
        || install_command(false, false).is_some()
    {
        return Err("install_command wrong".into());
    }
    // 1280x800 fit: notch (32) + dock (88) + title bar (32) +
    // window height must stay inside 800, width inside 1280.
    if WINDOW_H + 32.0 + 88.0 + 32.0 > 800.0 || WINDOW_W > 1280.0 - 2.0 * 160.0 {
        return Err(format!("window {}x{} does not fit 1280x800 with notch+dock", WINDOW_W, WINDOW_H));
    }
    // which(): a shell must exist on any Elogos OS system.
    if which("sh").is_none() || which("chess-no-such-binary-xyz").is_some() {
        return Err("which() wrong".into());
    }
    println!(
        "welcome-done roundtrip ok, script lookup ok, terminal={:?}",
        first_on_path(TERMINALS)
    );
    Ok(())
}

fn main() {
    let usage = "Usage: chess-welcome [--autostart]\n  --autostart  exit silently if the user unticked \"Show on startup\"\n  --selftest   run built-in checks";
    // parse_cli rejects unknown options; --autostart is ours, so it is
    // handled here first and stripped before the shared parser runs.
    let autostart = std::env::args().any(|a| a == "--autostart");
    if autostart && !show_on_startup() {
        return;
    }
    let args: Vec<String> = std::env::args().filter(|a| a != "--autostart").collect();
    // Re-run the shared parser over the filtered argv by temporarily
    // presenting it through a manual equivalent: parse_cli reads
    // env::args, so only call it when nothing was stripped.
    let selftest_flag = if autostart {
        for arg in args.iter().skip(1) {
            match arg.as_str() {
                "--selftest" => {}
                "-h" | "--help" => {
                    println!("chess-welcome {}\n{}", env!("CARGO_PKG_VERSION"), usage);
                    return;
                }
                "-V" | "--version" => {
                    println!("chess-welcome {}", env!("CARGO_PKG_VERSION"));
                    return;
                }
                other => {
                    eprintln!("chess-welcome: unexpected argument {}\n{}", other, usage);
                    std::process::exit(2);
                }
            }
        }
        args.iter().any(|a| a == "--selftest")
    } else {
        let cli = chess_ui::parse_cli("chess-welcome", env!("CARGO_PKG_VERSION"), usage);
        chess_ui::reject_positional("chess-welcome", usage, &cli);
        cli.selftest
    };
    if selftest_flag {
        match selftest() {
            Ok(()) => println!("PASS"),
            Err(e) => {
                eprintln!("FAIL: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(e) = run_app("Welcome", [WINDOW_W, WINDOW_H], Welcome::new()) {
        eprintln!("Welcome: {}", e);
        std::process::exit(1);
    }
}
