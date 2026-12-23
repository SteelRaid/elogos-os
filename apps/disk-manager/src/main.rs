//! Elogos OS Disk / USB Manager — devices from lsblk, usage from df,
//! mount / unmount / eject via udisksctl. USB devices are highlighted.
//! No serde: `lsblk -P` KEY="value" pairs are parsed by hand.

use chess_ui::{apply_theme, flat_header, fmt_bytes, run_app, run_cmd, safe_path_arg, spawn_cmd, Icon, Shot, ACCENT, ACCENT2};
use egui::RichText;
use std::collections::HashMap;

// ---------------------------------------------------------------- helpers

fn card(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    chess_ui::card(ui, |ui| {
        ui.label(RichText::new(title).strong().size(17.5));
        ui.add_space(6.0);
        body(ui);
    });
    ui.add_space(8.0);
}

// ------------------------------------------------------------------ model

#[derive(Clone, Debug)]
struct Device {
    name: String,
    path: String,
    size: String,
    kind: String, // disk, part, loop, rom, ...
    fstype: String,
    mountpoint: String,
    model: String,
    tran: String, // usb, sata, nvme, ...
    removable: bool,
    label: String,
}

impl Device {
    fn is_usb(&self) -> bool {
        self.tran.eq_ignore_ascii_case("usb") || (self.removable && self.kind == "disk")
    }
    fn is_mounted(&self) -> bool {
        !self.mountpoint.is_empty()
    }
}

/// Is `part` a partition of `disk`? sda->sda1, nvme0n1->nvme0n1p1,
/// mmcblk0->mmcblk0p1. A plain prefix test also matched sda->sdab1,
/// which would unmount another disk's partitions during eject.
fn is_partition_of(part: &str, disk: &str) -> bool {
    let Some(rest) = part.strip_prefix(disk) else { return false };
    if rest.is_empty() {
        return false;
    }
    if disk.chars().last().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        // nvme0n1p1 / mmcblk0p1: 'p' separator then digits.
        rest.len() > 1
            && rest.starts_with('p')
            && rest[1..].chars().all(|c| c.is_ascii_digit())
    } else {
        rest.chars().all(|c| c.is_ascii_digit())
    }
}

/// Mount points that must never be unmounted from here (the running system).
fn is_system_mount(mountpoint: &str) -> bool {
    matches!(mountpoint, "/" | "/boot" | "/boot/efi" | "/home" | "/usr" | "/var" | "/etc")
        || mountpoint.starts_with("/boot/")
}

/// Parse one `lsblk -P` line: NAME="sda1" SIZE="10G" MODEL="SanDisk Ultra" ...
/// Values may contain spaces and escaped quotes.
fn parse_pairs(line: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let bytes: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        while i < bytes.len() && bytes[i] != '=' && !bytes[i].is_whitespace() {
            i += 1;
        }
        let key: String = bytes[start..i].iter().collect();
        if i >= bytes.len() || bytes[i] != '=' {
            // Not a KEY= token; skip to next whitespace.
            while i < bytes.len() && !bytes[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        i += 1; // '='
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == '"' {
            i += 1;
            while i < bytes.len() && bytes[i] != '"' {
                if bytes[i] == '\\' && i + 1 < bytes.len() {
                    i += 1;
                }
                value.push(bytes[i]);
                i += 1;
            }
            if i < bytes.len() {
                i += 1; // closing quote
            }
        } else {
            while i < bytes.len() && !bytes[i].is_whitespace() {
                value.push(bytes[i]);
                i += 1;
            }
        }
        if !key.is_empty() {
            pairs.push((key, value));
        }
    }
    pairs
}

fn parse_lsblk(output: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    for line in output.lines() {
        let pairs = parse_pairs(line);
        if pairs.is_empty() {
            continue;
        }
        let get = |key: &str| -> String {
            pairs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.trim().to_string())
                .unwrap_or_default()
        };
        let name = get("NAME");
        if name.is_empty() {
            continue;
        }
        let path = {
            let p = get("PATH");
            if p.is_empty() {
                format!("/dev/{}", name)
            } else {
                p
            }
        };
        devices.push(Device {
            name,
            path,
            size: get("SIZE"),
            kind: get("TYPE"),
            fstype: get("FSTYPE"),
            mountpoint: get("MOUNTPOINT"),
            model: get("MODEL"),
            tran: get("TRAN"),
            removable: get("RM") == "1",
            label: get("LABEL"),
        });
    }
    devices
}

/// mountpoint -> (total bytes, used bytes) from df.
fn load_usage() -> HashMap<String, (u64, u64)> {
    let mut map = HashMap::new();
    if let Ok(out) = run_cmd("df", &["-B1", "--output=target,size,used"]) {
        for line in out.lines().skip(1) {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 3 {
                continue;
            }
            // Target may contain spaces; size/used are always the last two.
            let (size_s, used_s) = (fields[fields.len() - 2], fields[fields.len() - 1]);
            let target = fields[..fields.len() - 2].join(" ");
            if let (Ok(size), Ok(used)) = (size_s.parse::<u64>(), used_s.parse::<u64>()) {
                if size > 0 {
                    // Bind mounts repeat a target; keep the first report.
                    map.entry(target).or_insert((size, used));
                }
            }
        }
    }
    map
}

#[derive(Clone, Copy, PartialEq)]
enum ConfirmKind {
    Unmount,
    Eject,
}

enum Action {
    Select(Device),
    Mount(Device),
    AskUnmount(Device),
    AskEject(Device),
    Open(Device),
    Smart(Device),
}

// -------------------------------------------------------------------- app

struct DiskApp {
    dark: bool,
    shot: Shot,
    devices: Vec<Device>,
    usage: HashMap<String, (u64, u64)>,
    hidden_count: usize,
    selected: Option<String>, // device path
    status: String,
    confirm: Option<(ConfirmKind, Device)>,
    smart_available: bool,
    smart_output: String,
    last_refresh: std::time::Instant,
}

impl DiskApp {
    fn new() -> Self {
        let mut app = DiskApp {
            dark: chess_ui::load_dark(),
            shot: Shot::new(),
            devices: Vec::new(),
            usage: HashMap::new(),
            hidden_count: 0,
            selected: None,
            status: String::new(),
            confirm: None,
            smart_available: chess_ui::run_cmd_checked("which", &["smartctl"]).is_ok(),
            smart_output: String::new(),
            last_refresh: std::time::Instant::now(),
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        self.last_refresh = std::time::Instant::now();
        match run_cmd(
            "lsblk",
            &["-P", "-o", "NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL,PATH,TRAN,RM,LABEL"],
        ) {
            Ok(out) => {
                let all = parse_lsblk(&out);
                // Show disks, partitions and mapped volumes (crypt/lvm/raid:
                // a LUKS/LVM root otherwise vanished from the list entirely).
                // Loop/rom noise stays hidden (snap/swap loops cluttered it).
                let shown = |d: &Device| matches!(d.kind.as_str(), "disk" | "part" | "crypt" | "lvm" | "raid");
                self.hidden_count = all.iter().filter(|d| !shown(d)).count();
                self.devices = all.into_iter().filter(shown).collect();
                if let Some(sel) = &self.selected {
                    if !self.devices.iter().any(|d| &d.path == sel) {
                        self.selected = None;
                    }
                }
                if self.status.is_empty() {
                    self.status = format!("{} device(s) listed.", self.devices.len());
                }
            }
            Err(e) => {
                self.devices.clear();
                self.status = format!("Could not list devices (lsblk: {}).", e.trim());
            }
        }
        self.usage = load_usage();
    }

    fn do_mount(&mut self, dev: &Device) {
        match chess_ui::run_cmd_checked("udisksctl", &["mount", "-b", &dev.path]) {
            Ok(out) => {
                let msg = out.trim();
                self.status = if msg.is_empty() {
                    format!("Mounted {}.", dev.path)
                } else {
                    msg.to_string()
                };
            }
            Err(e) => {
                self.status = format!(
                    "Could not mount {}: {} (udisks2 may not be running)",
                    dev.path,
                    e.trim()
                )
            }
        }
        self.refresh();
    }

    fn do_unmount(&mut self, dev: &Device) {
        match chess_ui::run_cmd_checked("udisksctl", &["unmount", "-b", &dev.path]) {
            Ok(out) => {
                let msg = out.trim();
                self.status = if msg.is_empty() {
                    format!("Unmounted {}. Safe to remove.", dev.path)
                } else {
                    msg.to_string()
                };
            }
            Err(e) => {
                self.status = format!(
                    "Could not unmount {}: {} — close any files open from it and try again.",
                    dev.path,
                    e.trim()
                )
            }
        }
        self.refresh();
    }

    fn do_eject(&mut self, dev: &Device) {
        // Power-off fails while partitions are mounted; unmount them first.
        // Proper partition-of matching (sda must not match sdab1) and a
        // failed unmount aborts the eject instead of powering off anyway.
        let parts: Vec<Device> = self.devices.iter()
            .filter(|d| d.kind == "part" && d.is_mounted() && !is_system_mount(&d.mountpoint)
                && is_partition_of(&d.name, &dev.name))
            .cloned().collect();
        for part in &parts {
            if let Err(e) = chess_ui::run_cmd_checked("udisksctl", &["unmount", "-b", &part.path]) {
                self.status = format!(
                    "Eject cancelled: could not unmount {} ({}). Close files open from it and try again.",
                    part.path,
                    e.trim()
                );
                self.refresh();
                return;
            }
        }
        match chess_ui::run_cmd_checked("udisksctl", &["power-off", "-b", &dev.path]) {
            Ok(_) => {
                self.status = format!("{} powered off. Safe to unplug.", dev.path);
                if self.selected.as_deref() == Some(dev.path.as_str()) {
                    self.selected = None;
                }
            }
            Err(e) => {
                self.status = format!(
                    "Could not eject {}: {} — unmount its partitions first.",
                    dev.path,
                    e.trim()
                )
            }
        }
        self.refresh();
    }

    fn do_open(&mut self, dev: &Device) {
        if dev.mountpoint.is_empty() {
            self.status = format!("{} is not mounted yet — mount it first.", dev.path);
            return;
        }
        match spawn_cmd("xdg-open", &[&safe_path_arg(&dev.mountpoint)]) {
            Ok(()) => self.status = format!("Opened {} in the file manager.", dev.mountpoint),
            Err(e) => self.status = format!("Could not open {}: {}", dev.mountpoint, e.trim()),
        }
    }

    fn do_smart(&mut self, dev: &Device) {
        // smartctl exit status is a bitmask and a FAILING disk still prints
        // a full report to stdout, so neither lenient nor checked run_cmd
        // alone tells the truth. Read both streams and the verdict text.
        match std::process::Command::new("smartctl").args(["-H", &dev.path]).output() {
            Ok(o) => {
                let text = format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&o.stdout).trim(),
                    String::from_utf8_lossy(&o.stderr).trim()
                )
                .trim()
                .to_string();
                self.smart_output = format!("SMART health for {}:\n{}", dev.path, text);
                self.status = if text.contains("FAILED") {
                    format!("SMART health for {}: FAILED — back up this drive now.", dev.path)
                } else if text.contains("PASSED") {
                    format!("SMART health for {}: PASSED.", dev.path)
                } else if o.status.success() {
                    format!("SMART health read for {}.", dev.path)
                } else {
                    "SMART check could not read this drive — see details below. Reading SMART usually needs administrator rights, and many USB enclosures do not pass it through.".to_string()
                };
            }
            Err(e) => {
                self.smart_output = format!("SMART check for {} failed to start: {}", dev.path, e);
                self.status = "SMART check failed — see details below.".to_string();
            }
        }
    }

    fn handle(&mut self, action: Action) {
        match action {
            Action::Select(dev) => self.selected = Some(dev.path),
            Action::Mount(dev) => {
                self.selected = Some(dev.path.clone());
                self.do_mount(&dev);
            }
            Action::AskUnmount(dev) => self.confirm = Some((ConfirmKind::Unmount, dev)),
            Action::AskEject(dev) => self.confirm = Some((ConfirmKind::Eject, dev)),
            Action::Open(dev) => self.do_open(&dev),
            Action::Smart(dev) => {
                self.selected = Some(dev.path.clone());
                self.do_smart(&dev);
            }
        }
    }
}

impl eframe::App for DiskApp {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { chess_ui::glass_clear_color(self.dark) }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(ctx, self.dark);
        self.shot.tick(ctx);
        // Notice USB drives being plugged/unplugged without a manual refresh.
        ctx.request_repaint_after(std::time::Duration::from_secs(4));
        if self.last_refresh.elapsed() >= std::time::Duration::from_secs(4) && self.confirm.is_none() {
            self.refresh();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) && self.confirm.is_none() {
            self.refresh();
            self.status = "Refreshed.".to_string();
        }

        egui::TopBottomPanel::top("disk-title").show(ctx, |ui| {
            flat_header(ui, "Disk Manager", "Elogos OS \u{00b7} disks, USB drives, mount and eject", "disk-manager", &mut self.dark);
        });

        let mut action: Option<Action> = None;
        let mut refresh = false;

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt("disk-page").show(ui, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.heading("Disks and USB drives");
                    if ui.button("Refresh").clicked() {
                        refresh = true;
                    }
                });
                let disks = self.devices.iter().filter(|d| d.kind == "disk").count();
                let parts = self.devices.iter().filter(|d| d.kind == "part").count();
                let usb = self.devices.iter().filter(|d| d.is_usb() && d.kind == "disk").count();
                let mounted = self.devices.iter().filter(|d| d.is_mounted()).count();
                ui.label(
                    RichText::new(format!(
                        "{} disk(s), {} partition(s), {} USB drive(s), {} mounted{}",
                        disks,
                        parts,
                        usb,
                        mounted,
                        if self.hidden_count > 0 {
                            format!(" ({} loop/virtual device(s) hidden)", self.hidden_count)
                        } else {
                            String::new()
                        }
                    ))
                    .weak(),
                );
                if !self.status.is_empty() {
                    ui.label(RichText::new(self.status.as_str()).small().color(ACCENT2));
                }
                ui.add_space(6.0);

                if self.devices.is_empty() {
                    card(ui, "No devices", |ui| {
                        ui.label("No disks were reported by lsblk. Press Refresh, or check that util-linux is installed.");
                    });
                }

                let devices = self.devices.clone();
                let usage = self.usage.clone();
                let selected = self.selected.clone();
                let smart_available = self.smart_available;

                for dev in &devices {
                    let is_selected = selected.as_deref() == Some(dev.path.as_str());
                    chess_ui::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            if dev.kind != "disk" {
                                ui.add_space(24.0);
                            }
                            let title = if !dev.label.is_empty() {
                                format!("{}  ({})", dev.label, dev.name)
                            } else if dev.kind == "disk" && !dev.model.is_empty() {
                                format!("{}  {}", dev.name, dev.model)
                            } else {
                                dev.name.clone()
                            };
                            if ui
                                .selectable_label(
                                    is_selected,
                                    RichText::new(title).strong().size(16.5),
                                )
                                .clicked()
                            {
                                action = Some(Action::Select(dev.clone()));
                            }
                            if dev.is_usb() {
                                ui.colored_label(ACCENT, RichText::new("USB").strong());
                            }
                            if dev.mountpoint == "/" {
                                ui.colored_label(ACCENT2, RichText::new("System").strong());
                            }
                            ui.label(
                                RichText::new(format!(
                                    "{}  {}  {}",
                                    dev.path,
                                    dev.size,
                                    if dev.fstype.is_empty() {
                                        "no filesystem"
                                    } else {
                                        dev.fstype.as_str()
                                    }
                                ))
                                .small()
                                .weak(),
                            );
                        });

                        ui.horizontal(|ui| {
                            if dev.kind != "disk" {
                                ui.add_space(24.0);
                            }
                            if dev.is_mounted() {
                                ui.label(
                                    RichText::new(format!("Mounted at {}", dev.mountpoint))
                                        .small(),
                                );
                            } else if dev.kind != "disk" {
                                ui.label(RichText::new("Not mounted").small().weak());
                            } else if !dev.tran.is_empty() {
                                ui.label(
                                    RichText::new(format!("Connection: {}", dev.tran))
                                        .small()
                                        .weak(),
                                );
                            }
                        });

                        if let Some((total, used)) = usage.get(&dev.mountpoint) {
                            if dev.is_mounted() && *total > 0 {
                                ui.horizontal(|ui| {
                                    if dev.kind == "part" {
                                        ui.add_space(24.0);
                                    }
                                    ui.add_sized(
                                        [320.0, 16.0],
                                        egui::ProgressBar::new(
                                            (*used as f32 / *total as f32).clamp(0.0, 1.0),
                                        )
                                        .text(format!(
                                            "{} of {} used",
                                            fmt_bytes(*used),
                                            fmt_bytes(*total)
                                        )),
                                    );
                                    ui.label(
                                        RichText::new(format!("{} free", fmt_bytes(total.saturating_sub(*used))))
                                            .small()
                                            .weak(),
                                    );
                                });
                            }
                        }

                        ui.horizontal(|ui| {
                            if dev.kind != "disk" {
                                ui.add_space(24.0);
                            }
                            // Whole-disk filesystems (USB "superfloppy")
                            // and mapped volumes can mount too; swap and
                            // encrypted/LVM containers cannot mount directly.
                            let can_mount = matches!(dev.kind.as_str(), "part" | "disk" | "crypt" | "lvm" | "raid")
                                && !dev.is_mounted()
                                && !dev.fstype.is_empty()
                                && !matches!(dev.fstype.as_str(), "swap" | "crypto_LUKS" | "LVM2_member" | "linux_raid_member");
                            if ui
                                .add_enabled(can_mount, egui::Button::new("Mount"))
                                .clicked()
                            {
                                action = Some(Action::Mount(dev.clone()));
                            }
                            let can_unmount = dev.is_mounted() && !is_system_mount(&dev.mountpoint);
                            if ui
                                .add_enabled(can_unmount, egui::Button::new("Unmount"))
                                .clicked()
                            {
                                action = Some(Action::AskUnmount(dev.clone()));
                            }
                            let can_eject = dev.kind == "disk" && dev.is_usb();
                            if ui
                                .add_enabled(can_eject, egui::Button::new("Eject"))
                                .clicked()
                            {
                                action = Some(Action::AskEject(dev.clone()));
                            }
                            if ui
                                .add_enabled(dev.is_mounted(), egui::Button::new("Open"))
                                .clicked()
                            {
                                action = Some(Action::Open(dev.clone()));
                            }
                            if dev.kind == "disk" && smart_available {
                                if ui.button("SMART health").clicked() {
                                    action = Some(Action::Smart(dev.clone()));
                                }
                            }
                            if ui.button("Copy path").clicked() {
                                ui.ctx().copy_text(dev.path.clone());
                            }
                        });
                    });
                    ui.add_space(6.0);
                }

                // -------------------------------------------------- SMART
                let smart_output = self.smart_output.clone();
                card(ui, "Drive health (SMART)", |ui| {
                    if smart_available {
                        ui.label("smartctl is available. Use \"SMART health\" on a disk above to read its self-test summary.");
                        ui.label(
                            RichText::new("Note: reading SMART data usually needs administrator rights, and many USB enclosures do not pass SMART through — a failure there does not mean the drive is bad.")
                                .small()
                                .weak(),
                        );
                    } else {
                        ui.label("smartctl is not installed, so drive health cannot be read here.");
                        ui.label(
                            RichText::new("Install smartmontools to enable SMART health checks for internal drives.")
                                .small()
                                .weak(),
                        );
                    }
                    if !smart_output.is_empty() {
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical()
                            .id_salt("disk-smart")
                            .max_height(160.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new(smart_output.as_str()).monospace().small());
                            });
                    }
                });

                ui.label(
                    RichText::new("Mount, unmount and eject go through udisksctl, so no password is needed for your own removable drives. The system partition ( / ) can never be unmounted here.")
                        .small()
                        .weak(),
                );
            });
        });

        if refresh {
            self.status.clear();
            self.refresh();
        }
        if let Some(action) = action {
            self.handle(action);
        }

        // ---------------------------------------------- confirmation dialog
        if let Some((kind, dev)) = self.confirm.clone() {
            let mut confirmed = false;
            let mut cancelled = false;
            let (title, body, verb) = match kind {
                ConfirmKind::Unmount => (
                    "Unmount drive?",
                    format!(
                        "Unmount {} ({})?\n\nClose any files open from {} first — unsaved work in open files can be lost.",
                        dev.path, dev.size, dev.mountpoint
                    ),
                    "Unmount",
                ),
                ConfirmKind::Eject => (
                    "Eject drive?",
                    format!(
                        "Eject {} ({})?\n\nThe drive will be powered off so it is safe to unplug. Close any files open from it first — unsaved work can be lost.",
                        dev.path, dev.size
                    ),
                    "Eject",
                ),
            };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(body);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(verb).clicked() {
                            confirmed = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancelled = true;
                        }
                    });
                });
            if confirmed {
                self.confirm = None;
                match kind {
                    ConfirmKind::Unmount => self.do_unmount(&dev),
                    ConfirmKind::Eject => self.do_eject(&dev),
                }
            } else if cancelled {
                self.confirm = None;
                self.status = "Cancelled. No changes were made.".to_string();
            }
        }
    }
}

fn selftest() -> i32 {
    let sample = "\
NAME=\"sda\" SIZE=\"465.8G\" TYPE=\"disk\" FSTYPE=\"\" MOUNTPOINT=\"\" MODEL=\"Samsung SSD 860\" PATH=\"/dev/sda\" TRAN=\"sata\" RM=\"0\"\n\
NAME=\"sda1\" SIZE=\"512M\" TYPE=\"part\" FSTYPE=\"vfat\" MOUNTPOINT=\"/boot/efi\" MODEL=\"\" PATH=\"/dev/sda1\" TRAN=\"\" RM=\"0\"\n\
NAME=\"sdb\" SIZE=\"29.5G\" TYPE=\"disk\" FSTYPE=\"\" MOUNTPOINT=\"\" MODEL=\"SanDisk Ultra Fit\" PATH=\"/dev/sdb\" TRAN=\"usb\" RM=\"1\"\n\
NAME=\"sdb1\" SIZE=\"29.5G\" TYPE=\"part\" FSTYPE=\"exfat\" MOUNTPOINT=\"/media/user/USB Drive\" MODEL=\"\" PATH=\"/dev/sdb1\" TRAN=\"\" RM=\"1\"\n";
    let devices = parse_lsblk(sample);
    if devices.len() != 4
        || devices[0].model != "Samsung SSD 860"
        || devices[0].is_usb()
        || !devices[2].is_usb()
        || devices[3].mountpoint != "/media/user/USB Drive"
        || !devices[3].is_mounted()
    {
        println!("FAIL: lsblk parse wrong: {:?}", devices);
        return 1;
    }
    if !is_partition_of("sda1", "sda")
        || is_partition_of("sdab1", "sda")
        || !is_partition_of("nvme0n1p1", "nvme0n1")
        || is_partition_of("nvme0n10p1", "nvme0n1")
        || !is_partition_of("mmcblk0p2", "mmcblk0")
        || is_partition_of("sda", "sda")
    {
        println!("FAIL: is_partition_of wrong");
        return 1;
    }

    // Real lsblk, when present, must parse without panicking.
    match run_cmd("lsblk", &["-P", "-o", "NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL,PATH,TRAN,RM,LABEL"]) {
        Ok(out) => println!("lsblk: {} device(s) parsed", parse_lsblk(&out).len()),
        Err(e) => println!("lsblk not available here: {}", e.trim()),
    }
    println!("PASS");
    0
}

fn main() {
    let usage = "Usage: chess-disk-manager\n  --selftest  run built-in checks";
    let cli = chess_ui::parse_cli("chess-disk-manager", env!("CARGO_PKG_VERSION"), usage);
    chess_ui::reject_positional("chess-disk-manager", usage, &cli);
    if cli.selftest {
        std::process::exit(selftest());
    }
    if let Err(e) = run_app("Disk Manager", [920.0, 660.0], DiskApp::new()) {
        eprintln!("Disk Manager failed to start: {}", e);
        std::process::exit(1);
    }
}
