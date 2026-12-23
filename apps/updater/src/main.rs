//! Elogos OS Software Updater — apt package updates today, OSTree image
//! updates when an image deployment is present. The update check runs on a
//! background thread so the GUI never freezes. No ads, no telemetry.

use chess_ui::{apply_theme, flat_header, run_app, run_cmd, Icon, Shot, ACCENT, ACCENT2};
use egui::RichText;
use std::path::PathBuf;
use std::sync::mpsc;

// ---------------------------------------------------------------- helpers

fn card(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    chess_ui::card(ui, |ui| {
        ui.label(RichText::new(title).strong().size(17.5));
        ui.add_space(6.0);
        body(ui);
    });
    ui.add_space(8.0);
}

fn now_stamp() -> String {
    match run_cmd("date", &["+%Y-%m-%d %H:%M"]) {
        Ok(s) if !s.trim().is_empty() => s.trim().to_string(),
        _ => "unknown time".to_string(),
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn config_path() -> Option<PathBuf> {
    home_dir().map(|h| h.join(".config").join("chess-os").join("updater.conf"))
}

fn history_path() -> Option<PathBuf> {
    home_dir().map(|h| {
        h.join(".local").join("share").join("chess-os").join("updater-history.log")
    })
}

// ------------------------------------------------------------------ model

#[derive(Clone, Copy, PartialEq, Debug)]
enum Channel {
    Stable,
    Beta,
}

impl Channel {
    fn as_str(&self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
        }
    }
    fn parse(s: &str) -> Channel {
        if s.trim().eq_ignore_ascii_case("beta") {
            Channel::Beta
        } else {
            Channel::Stable
        }
    }
    fn label(&self) -> &'static str {
        match self {
            Channel::Stable => "Stable",
            Channel::Beta => "Beta",
        }
    }
}

/// Parse `apt list --upgradable` output into display lines.
/// Lines look like: `firefox/noble-updates 128.0 amd64 [upgradable from: 127.0]`
fn parse_upgradable(output: &str) -> Vec<String> {
    let mut pkgs = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("Listing") {
            continue;
        }
        let mut parts = line.split_whitespace();
        let name_suite = match parts.next() {
            Some(n) if n.contains('/') => n,
            _ => continue,
        };
        let name = name_suite.split('/').next().unwrap_or(name_suite);
        let version = parts.next().unwrap_or("");
        let from = line
            .split("[upgradable from:")
            .nth(1)
            .map(|s| s.trim().trim_end_matches(']').trim().to_string());
        pkgs.push(match from {
            Some(old) if !old.is_empty() => format!("{}  {}  ->  {}", name, old, version),
            _ => format!("{}  {}", name, version),
        });
    }
    pkgs
}

fn security_count(output: &str) -> usize {
    // Only the suite part of "name/suite ..." counts; a warning line or
    // version string merely containing "-security" is not a security update.
    output
        .lines()
        .filter(|l| {
            l.split_whitespace()
                .next()
                .map(|first| first.contains("-security"))
                .unwrap_or(false)
        })
        .count()
}
fn apt_lists_age() -> String {
    // When package lists were last refreshed (apt update), if known.
    for path in ["/var/lib/apt/periodic/update-success-stamp", "/var/lib/apt/lists"] {
        if let Ok(md) = std::fs::metadata(path) {
            if let Ok(t) = md.modified() {
                if let Ok(age) = t.elapsed() {
                    let d = age.as_secs() / 86400;
                    return if d == 0 { "Package lists refreshed today.".into() }
                        else { format!("Package lists last refreshed {d} day(s) ago — results may be stale; run apt update in a terminal for fresh lists.") };
                }
            }
        }
    }
    "Package-list age unknown.".into()
}

struct CheckResult {
    packages: Vec<String>,
    /// Some(text) when OSTree answered, None when it is not present.
    ostree: Option<String>,
    error: Option<String>,
    checked_at: String,
    security: usize,
}

fn run_check() -> CheckResult {
    // Checked: `apt list` failing after printing "Listing..." to stdout
    // used to look like a successful check with 0 updates ("up to date").
    let (packages, error, security) = match chess_ui::run_cmd_checked("apt", &["list", "--upgradable"]) {
        Ok(out) => (parse_upgradable(&out), None, security_count(&out)),
        Err(e) => (Vec::new(), Some(format!("apt check failed: {}", e.trim())), 0),
    };
    let ostree = match chess_ui::run_cmd_checked("ostree", &["status"]) {
        Ok(out) => {
            let text = out.trim().to_string();
            Some(if text.is_empty() {
                "OSTree is present but reported no deployments.".to_string()
            } else {
                text
            })
        }
        // Distinguish "ostree not installed" from "installed but failed":
        // the latter must not be reported as "no OSTree deployment".
        Err(e) if e.contains("No such file") || e.contains("not found") => None,
        Err(e) => Some(format!("OSTree is present but `ostree status` failed: {}", e.trim())),
    };
    CheckResult { packages, ostree, error, checked_at: now_stamp(), security }
}

// -------------------------------------------------------------------- app

struct UpdaterApp {
    dark: bool,
    shot: Shot,
    channel: Channel,
    auto_check: bool,
    last_check: String,

    checking: bool,
    check_rx: Option<mpsc::Receiver<CheckResult>>,
    packages: Vec<String>,
    ostree: Option<String>,
    ostree_probed: bool,
    status: String,

    confirm_install: bool,
    history: Vec<String>,
    security: usize,
    pkg_search: String,
    install_child: Option<std::process::Child>,
}

impl UpdaterApp {
    fn new() -> Self {
        let mut app = UpdaterApp {
            dark: chess_ui::load_dark(),
            shot: Shot::new(),
            channel: Channel::Stable,
            auto_check: false,
            last_check: "never".to_string(),
            checking: false,
            check_rx: None,
            packages: Vec::new(),
            ostree: None,
            ostree_probed: false,
            status: "Press \"Check for updates\" to see what is available.".to_string(),
            confirm_install: false,
            history: Vec::new(),
            security: 0,
            pkg_search: String::new(),
            install_child: None,
        };
        app.load_config();
        app.load_history();
        if app.auto_check {
            app.start_check();
        }
        app
    }

    fn load_config(&mut self) {
        let Some(path) = config_path() else { return };
        let Ok(text) = std::fs::read_to_string(&path) else { return };
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                match key.trim() {
                    "channel" => self.channel = Channel::parse(value),
                    "auto_check" => {
                        self.auto_check = matches!(value.trim(), "true" | "1" | "yes")
                    }
                    "last_check" => {
                        let v = value.trim();
                        if !v.is_empty() {
                            self.last_check = v.to_string();
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn save_config(&mut self) {
        let Some(path) = config_path() else {
            self.status = "Could not save settings: HOME is not set.".to_string();
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = format!(
            "# Elogos OS Software Updater\nchannel={}\nauto_check={}\nlast_check={}\n",
            self.channel.as_str(),
            self.auto_check,
            self.last_check
        );
        // Write-then-rename so a crash mid-write cannot truncate the config.
        let tmp = path.with_extension("conf.tmp");
        let result = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(e) = result {
            self.status = format!("Could not save settings to {}: {}", path.display(), e);
        }
    }

    fn load_history(&mut self) {
        if let Some(path) = history_path() {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let lines: Vec<String> =
                    text.lines().map(|l| l.to_string()).filter(|l| !l.trim().is_empty()).collect();
                let start = lines.len().saturating_sub(100);
                self.history = lines[start..].to_vec();
            }
        }
    }

    fn log(&mut self, message: &str) {
        let entry = format!("[{}] {}", now_stamp(), message);
        self.history.push(entry.clone());
        if self.history.len() > 200 {
            self.history.drain(0..self.history.len() - 200);
        }
        if let Some(path) = history_path() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            use std::io::Write;
            // Cap the on-disk log too (memory was capped at 200, file was not).
            let too_big = std::fs::metadata(&path).map(|m| m.len() > 256 * 1024).unwrap_or(false);
            if too_big {
                let _ = std::fs::write(&path, self.history.join("\n") + "\n");
            } else if let Ok(mut f) =
                std::fs::OpenOptions::new().create(true).append(true).open(&path)
            {
                let _ = writeln!(f, "{}", entry);
            }
        }
    }

    fn start_check(&mut self) {
        if self.checking || self.install_child.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<CheckResult>();
        self.check_rx = Some(rx);
        self.checking = true;
        self.status = "Checking for updates...".to_string();
        std::thread::spawn(move || {
            let _ = tx.send(run_check());
        });
    }

    fn poll_check(&mut self, ctx: &egui::Context) {
        if !self.checking {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(150));
        let Some(rx) = &self.check_rx else {
            self.checking = false;
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.checking = false;
                self.check_rx = None;
                self.last_check = result.checked_at;
                self.packages = result.packages;
                self.security = result.security;
                self.ostree = result.ostree;
                self.ostree_probed = true;
                match result.error {
                    Some(e) => {
                        self.status = e.clone();
                        self.log(&format!("Update check failed: {}", e));
                    }
                    None => {
                        self.status = if self.packages.is_empty() {
                            "Elogos OS is up to date. No package updates available.".to_string()
                        } else {
                            format!("{} package update(s) available{}.", self.packages.len(),
                                if self.security > 0 { format!(" ({} security)", self.security) } else { String::new() })
                        };
                        self.log(&format!(
                            "Checked for updates ({} channel): {} package update(s).",
                            self.channel.label(),
                            self.packages.len()
                        ));
                    }
                }
                self.save_config();
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.checking = false;
                self.check_rx = None;
                self.status = "Update check stopped unexpectedly. Try again.".to_string();
            }
        }
    }

    fn install_updates(&mut self) {
        if self.install_child.is_some() {
            self.status = "An install is already running.".to_string();
            return;
        }
        // pkexec shows the system authentication dialog; apt runs as root.
        // full-upgrade (not upgrade) so kernel/dependency updates are not
        // silently held back forever; apt-get update first so the install
        // is not limited to stale lists; noninteractive + stdin closed so
        // a conffile prompt cannot hang the install with no terminal.
        // Output goes to a log file instead of /dev/null so failures have
        // a reason the user can read.
        let log_path = history_path().map(|p| p.with_file_name("updater-install.log"));
        let (stdout, stderr) = match &log_path {
            Some(path) => {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                match std::fs::File::create(path) {
                    Ok(f) => {
                        let err = f.try_clone().unwrap_or_else(|_| {
                            std::fs::File::create("/dev/null").expect("dev null")
                        });
                        (std::process::Stdio::from(f), std::process::Stdio::from(err))
                    }
                    Err(_) => (std::process::Stdio::null(), std::process::Stdio::null()),
                }
            }
            None => (std::process::Stdio::null(), std::process::Stdio::null()),
        };
        match std::process::Command::new("pkexec")
            .args([
                "sh",
                "-c",
                "apt-get update && DEBIAN_FRONTEND=noninteractive apt-get -y -o Dpkg::Options::=--force-confold full-upgrade",
            ])
            .stdin(std::process::Stdio::null())
            .stdout(stdout)
            .stderr(stderr)
            .spawn()
        {
            Ok(child) => {
                self.install_child = Some(child);
                self.status =
                    "Installing updates. Approve the authentication dialog if it appears; \
                     then check again to confirm everything is up to date."
                        .to_string();
                self.log(&format!(
                    "Install started: pkexec apt-get update + full-upgrade ({} package(s) listed).",
                    self.packages.len()
                ));
            }
            Err(e) => {
                self.status = format!(
                    "Could not start the installer ({}). pkexec/polkit may not be available.",
                    e
                );
                self.log("Install could not start: pkexec unavailable.");
            }
        }
    }
}

impl eframe::App for UpdaterApp {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { chess_ui::glass_clear_color(self.dark) }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(ctx, self.dark);
        self.shot.tick(ctx);
        self.poll_check(ctx);
        if let Some(child) = &mut self.install_child {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.install_child = None;
                    if status.success() {
                        self.status = "Install finished. Checking again to confirm…".into();
                        self.log("Install finished successfully.");
                        self.start_check();
                    } else {
                        let tail = history_path()
                            .map(|p| p.with_file_name("updater-install.log"))
                            .and_then(|p| std::fs::read_to_string(p).ok())
                            .map(|text| {
                                let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
                                let start = lines.len().saturating_sub(3);
                                lines[start..].join(" | ")
                            })
                            .filter(|t| !t.is_empty())
                            .map(|t| format!(" Last output: {t}"))
                            .unwrap_or_default();
                        self.status = format!(
                            "Install did not complete ({status}).{tail} Check again or run apt in a terminal."
                        );
                        self.log(&format!("Install ended with {status}."));
                    }
                }
                Ok(None) => {}
                Err(_) => { self.install_child = None; }
            }
        }

        egui::TopBottomPanel::top("updater-title").show(ctx, |ui| {
            flat_header(ui, "Software Updater", "Elogos OS \u{00b7} apt updates, no ads, no telemetry", "updater", &mut self.dark);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt("updater-page").show(ui, |ui| {
                ui.add_space(6.0);
                ui.heading("Elogos OS updates");
                ui.label(
                    RichText::new("Package updates via apt; whole-system image updates via OSTree when a Elogos OS image deployment is present.")
                        .weak(),
                );
                ui.add_space(6.0);

                // ------------------------------------------------ channel
                let mut channel_changed = false;
                let mut auto_changed = false;
                card(ui, "Update channel", |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .radio_value(&mut self.channel, Channel::Stable, "Stable")
                            .changed()
                        {
                            channel_changed = true;
                        }
                        if ui
                            .radio_value(&mut self.channel, Channel::Beta, "Beta")
                            .changed()
                        {
                            channel_changed = true;
                        }
                    });
                    ui.label(
                        RichText::new(match self.channel {
                            Channel::Stable => {
                                "Stable: tested Elogos OS releases. Recommended for everyday use."
                            }
                            Channel::Beta => {
                                "Beta: earlier Elogos OS builds. Newer features, less testing — expect rough edges."
                            }
                        })
                        .weak(),
                    );
                    ui.label(
                        RichText::new("The channel is recorded now and applies to Elogos OS image updates; apt packages always come from your configured repositories.")
                            .small()
                            .weak(),
                    );
                    ui.add_space(4.0);
                    if ui
                        .checkbox(&mut self.auto_check, "Check for updates automatically when this app opens")
                        .changed()
                    {
                        auto_changed = true;
                    }
                    ui.label(
                        RichText::new("Saved to ~/.config/chess-os/updater.conf. Checking only reads package lists — nothing is installed without you.")
                            .small()
                            .weak(),
                    );
                });
                if channel_changed {
                    self.save_config();
                    self.log(&format!("Update channel set to {}.", self.channel.label()));
                }
                if auto_changed {
                    self.save_config();
                    self.log(if self.auto_check {
                        "Automatic update check turned on."
                    } else {
                        "Automatic update check turned off."
                    });
                }

                // -------------------------------------------------- check
                let mut do_check = false;
                let mut do_install = false;
                let packages = self.packages.clone();
                let checking = self.checking || self.install_child.is_some();
                card(ui, "Available updates", |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!checking, egui::Button::new("Check for updates"))
                            .clicked()
                        {
                            do_check = true;
                        }
                        if checking {
                            ui.spinner();
                            ui.label("Checking...");
                        }
                        ui.label(
                            RichText::new(format!("Last checked: {}", self.last_check))
                                .small()
                                .weak(),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(self.status.as_str()).color(ACCENT2));
                    ui.label(RichText::new(apt_lists_age()).small().weak());
                    ui.add_space(4.0);
                    if packages.is_empty() {
                        ui.label(
                            RichText::new("No updates listed. Run a check to refresh this list.")
                                .weak(),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!("{} package(s) can be upgraded:", packages.len()))
                                .strong(),
                        );
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.pkg_search).hint_text("Filter packages").desired_width(260.0));
                            if ui.button("Copy list").clicked() {
                                ui.ctx().copy_text(packages.join("\n"));
                            }
                        });
                        let q = self.pkg_search.to_lowercase();
                        egui::ScrollArea::vertical()
                            .id_salt("updater-packages")
                            .max_height(220.0)
                            .show(ui, |ui| {
                                for pkg in packages.iter().filter(|p| q.is_empty() || p.to_lowercase().contains(&q)) {
                                    ui.label(RichText::new(pkg.as_str()).monospace().small());
                                }
                            });
                    }
                    ui.add_space(6.0);
                    if ui
                        .add_enabled(
                            !checking && !packages.is_empty(),
                            egui::Button::new("Install updates"),
                        )
                        .clicked()
                    {
                        do_install = true;
                    }
                    ui.label(
                        RichText::new("Install runs pkexec apt-get update + full-upgrade and asks for your password. Save your work first.")
                            .small()
                            .weak(),
                    );
                });
                if do_check {
                    self.start_check();
                }
                if do_install {
                    self.confirm_install = true;
                }

                // ------------------------------------------------- ostree
                let ostree = self.ostree.clone();
                let probed = self.ostree_probed;
                card(ui, "System image (OSTree)", |ui| match (&ostree, probed) {
                    (Some(text), _) => {
                        ui.label("OSTree deployment found. Image updates follow your selected channel and apply on reboot:");
                        egui::ScrollArea::vertical()
                            .id_salt("updater-ostree")
                            .max_height(140.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new(text.as_str()).monospace().small());
                            });
                    }
                    (None, true) => {
                        ui.label("No OSTree deployment on this install — package updates above are the active path.");
                        ui.label(
                            RichText::new("Image-update ready: when Elogos OS is installed as an OSTree image, this panel shows the deployment and whole-system updates arrive as atomic images with rollback, following the Stable/Beta channel.")
                                .weak(),
                        );
                    }
                    (None, false) => {
                        ui.label(
                            RichText::new("Run \"Check for updates\" to probe for an OSTree image deployment.")
                                .weak(),
                        );
                    }
                });

                // ------------------------------------------------ history
                let history = self.history.clone();
                card(ui, "Update history", |ui| {
                    if history.is_empty() {
                        ui.label(RichText::new("Nothing yet. Checks and installs will be logged here.").weak());
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("updater-history")
                            .max_height(160.0)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                for entry in &history {
                                    ui.label(RichText::new(entry.as_str()).monospace().small());
                                }
                            });
                    }
                });

                card(ui, "Privacy", |ui| {
                    ui.colored_label(ACCENT, "No ads. No telemetry.");
                    ui.label(
                        RichText::new("The updater only talks to your configured package repositories (and the Elogos OS image remote on image installs). It sends no usage data, ever.")
                            .weak(),
                    );
                });
            });
        });

        // -------------------------------------------- install confirmation
        if self.confirm_install {
            let count = self.packages.len();
            let mut confirmed = false;
            let mut cancelled = false;
            egui::Window::new("Install updates?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!(
                        "Install {} package update(s) now?\n\nThis runs pkexec apt-get update + full-upgrade and will ask for your password. Save your work first; some updates may need a restart to take effect.",
                        count
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Install").clicked() {
                            confirmed = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancelled = true;
                        }
                    });
                });
            if confirmed {
                self.confirm_install = false;
                self.install_updates();
            } else if cancelled {
                self.confirm_install = false;
                self.status = "Install cancelled. No changes were made.".to_string();
            }
        }
    }
}

fn selftest() -> i32 {
    let sample = "Listing... Done\n\
         firefox/noble-updates 128.0 amd64 [upgradable from: 127.0]\n\
         linux-image-generic/noble-security 6.8.0-45 amd64 [upgradable from: 6.8.0-44]\n\
         some-warning-line about -security\n";
    let pkgs = parse_upgradable(sample);
    if pkgs.len() != 2 || !pkgs[0].contains("firefox") || !pkgs[0].contains("127.0") || !pkgs[0].contains("128.0") {
        println!("FAIL: apt parse wrong: {:?}", pkgs);
        return 1;
    }
    if security_count(sample) != 1 {
        println!("FAIL: security_count wrong");
        return 1;
    }
    if Channel::parse("beta") != Channel::Beta
        || Channel::parse("stable") != Channel::Stable
        || Channel::parse("garbage") != Channel::Stable
    {
        println!("FAIL: channel parse wrong");
        return 1;
    }
    if let Some(path) = config_path() {
        println!("config: {}", path.display());
        if !path.ends_with("updater.conf") {
            println!("FAIL: config path wrong");
            return 1;
        }
    }
    println!("PASS");
    0
}

fn main() {
    let usage = "Usage: chess-updater\n  --selftest  run built-in checks";
    let cli = chess_ui::parse_cli("chess-updater", env!("CARGO_PKG_VERSION"), usage);
    chess_ui::reject_positional("chess-updater", usage, &cli);
    if cli.selftest {
        std::process::exit(selftest());
    }
    if let Err(e) = run_app("Software Updater", [880.0, 680.0], UpdaterApp::new()) {
        eprintln!("Software Updater failed to start: {}", e);
        std::process::exit(1);
    }
}
