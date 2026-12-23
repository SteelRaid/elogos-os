//! Elogos OS Archive Manager.
//! Listing / extraction / creation are delegated to the system tools
//! (`unzip`, `tar`, `zip`) so every format those tools understand works.
//! Falls back to `python3 -m zipfile` for zip files when unzip is missing,
//! and reports missing tools instead of failing silently.

use chess_ui::{apply_theme, flat_header, fmt_bytes, run_app, run_cmd, safe_path_arg, Icon, Shot, ACCENT};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Zip,
    Tar, // .tar, .tar.gz/.tgz, .tar.xz, .tar.bz2 — GNU tar auto-detects compression
}

fn kind_of(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    if name.ends_with(".zip") || name.ends_with(".jar") || name.ends_with(".epub") {
        Some(Kind::Zip)
    } else if name.ends_with(".tar")
        || name.ends_with(".tar.gz")
        || name.ends_with(".tgz")
        || name.ends_with(".tar.xz")
        || name.ends_with(".txz")
        || name.ends_with(".tar.bz2")
        || name.ends_with(".tbz2")
        || name.ends_with(".tar.zst")
    {
        Some(Kind::Tar)
    } else {
        None
    }
}

fn is_archive_name(name: &str) -> bool {
    kind_of(Path::new(name)).is_some()
}

#[derive(Clone)]
struct Entry {
    name: String,
    size: Option<u64>,
    /// Symlink/hardlink target when the listing shows one (tar).
    link_target: Option<String>,
}

/// Run a command and require a successful exit status (unlike
/// `chess_ui::run_cmd`, which returns stdout even on failure — fine for
/// listing, wrong for extract/create where success must be real).
fn run_checked(cmd: &str, args: &[&str], cwd: Option<&Path>) -> Result<String, String> {
    let mut c = Command::new(cmd);
    c.args(args);
    if let Some(dir) = cwd {
        c.current_dir(dir);
    }
    match c.output() {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout).to_string();
            if o.status.success() {
                Ok(stdout)
            } else {
                let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if stderr.is_empty() {
                    Err(format!("{cmd} exited with {}", o.status))
                } else {
                    Err(stderr)
                }
            }
        }
        Err(e) => Err(format!("{cmd}: {e}")),
    }
}

fn tool_available(cmd: &str) -> bool {
    run_cmd("which", &[cmd]).map(|s| !s.trim().is_empty()).unwrap_or(false)
}

fn parse_unzip_list(out: &str) -> Vec<Entry> {
    //   Length      Date    Time    Name
    // ---------  ---------- -----   ----
    //      1234  2026-01-01 10:00   dir/file name.txt
    // ---------                     -------
    //      1234                     1 file
    let mut entries = Vec::new();
    for line in out.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let Ok(size) = parts[0].parse::<u64>() else { continue };
        if !(parts[1].contains('-') || parts[1].contains('/')) || !parts[2].contains(':') {
            continue;
        }
        let name = parts[3..].join(" ");
        if !name.is_empty() {
            entries.push(Entry { name, size: Some(size), link_target: None });
        }
    }
    entries
}

fn parse_python_zip_list(out: &str) -> Vec<Entry> {
    // File Name                                             Modified             Size
    // dir/file.txt                                  2026-01-01 10:00:00         1234
    let mut entries = Vec::new();
    for line in out.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let size = parts.last().and_then(|s| s.parse::<u64>().ok());
        let name = parts[..parts.len().saturating_sub(3)].join(" ");
        if !name.is_empty() {
            entries.push(Entry { name, size, link_target: None });
        }
    }
    entries
}

fn parse_tar_list(out: &str) -> Vec<Entry> {
    // -tvf: -rw-r--r-- user/group 1234 2026-01-01 10:00 dir/file name.txt
    //       lrwxrwxrwx user/group    0 2026-01-01 10:00 link -> target
    let mut entries = Vec::new();
    for line in out.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 6 {
            if let Ok(size) = parts[2].parse::<u64>() {
                let mut name = parts[5..].join(" ");
                let mut link_target = None;
                // Symlinks show "name -> target", hardlinks "name link to target".
                // Only trust the split when the mode column says l/h, so a
                // regular file literally named "a -> b" keeps its name.
                let mode = parts[0];
                if mode.starts_with('l') {
                    if let Some(idx) = name.find(" -> ") {
                        link_target = Some(name[idx + 4..].to_string());
                        name.truncate(idx);
                    }
                } else if mode.starts_with('h') {
                    if let Some(idx) = name.find(" link to ") {
                        link_target = Some(name[idx + 9..].to_string());
                        name.truncate(idx);
                    }
                }
                if !name.is_empty() {
                    entries.push(Entry { name, size: Some(size), link_target });
                    continue;
                }
            }
        }
        let name = line.trim();
        if !name.is_empty() {
            entries.push(Entry { name: name.to_string(), size: None, link_target: None });
        }
    }
    entries
}

fn list_archive(path: &Path) -> Result<Vec<Entry>, String> {
    // Checked runs: a corrupt zip makes `unzip -l` print "Archive: ..."
    // to stdout and exit 9 — with the lenient run_cmd that looked like a
    // successful listing of 0 entries.
    let p = safe_path_arg(&path.to_string_lossy());
    match kind_of(path) {
        Some(Kind::Zip) => match run_checked("unzip", &["-l", &p], None) {
            Ok(out) => Ok(parse_unzip_list(&out)),
            Err(e1) => match run_checked("python3", &["-m", "zipfile", "-l", &p], None) {
                Ok(out) => Ok(parse_python_zip_list(&out)),
                Err(e2) => Err(format!(
                    "cannot list zip (unzip: {}; python3 zipfile: {})",
                    e1.lines().next().unwrap_or("failed"),
                    e2.lines().next().unwrap_or("failed")
                )),
            },
        },
        Some(Kind::Tar) => match run_checked("tar", &["-tvf", &p], None) {
            Ok(out) => Ok(parse_tar_list(&out)),
            Err(e) => Err(format!("cannot list tar archive: {}", e.lines().next().unwrap_or("failed"))),
        },
        None => Err("unsupported archive type (expected .zip, .tar, .tar.gz, .tar.xz, .tar.bz2, .tar.zst)".to_string()),
    }
}

/// Escape a member name for `unzip` pattern matching so extracting the
/// selected entry "a*.txt" does not also extract every other .txt file.
fn unzip_pattern(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        match c {
            '*' | '?' | '[' | ']' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            // A leading '-' would be read as an option; [-] matches it literally.
            '-' if i == 0 => out.push_str("[-]"),
            _ => out.push(c),
        }
    }
    out
}

/// Reject entries that would write outside the destination (zip-slip).
fn unsafe_entry(name: &str) -> bool {
    let n = name.replace('\\', "/");
    n.starts_with('/') || n.split('/').any(|c| c == "..")
}

fn extract_archive(path: &Path, dest: &Path) -> Result<String, String> {
    // Listing must succeed first: extracting an archive we could not
    // inspect would bypass the zip-slip checks below entirely.
    let entries = list_archive(path)
        .map_err(|e| format!("Refusing to extract an archive that cannot be listed: {e}"))?;
    for e in &entries {
        if unsafe_entry(&e.name) {
            return Err(format!("Refusing to extract: entry \"{}\" points outside the destination folder.", e.name));
        }
        if let Some(target) = &e.link_target {
            if unsafe_entry(target) {
                return Err(format!(
                    "Refusing to extract: link \"{}\" points outside the destination folder ({}).",
                    e.name, target
                ));
            }
        }
    }
    // Zip listings do not show link targets; zipinfo shows symlink mode.
    // Verify each symlink target before extracting any of them.
    if kind_of(path) == Some(Kind::Zip) {
        let p0 = safe_path_arg(&path.to_string_lossy());
        if let Ok(info) = run_checked("zipinfo", &["-l", &p0], None) {
            for line in info.lines() {
                let mut parts = line.split_whitespace();
                let Some(mode) = parts.next() else { continue };
                if !mode.starts_with('l') {
                    continue;
                }
                let Some(entry) = entries.iter().find(|e| line.trim_end().ends_with(&e.name)) else {
                    return Err("Refusing to extract: zip contains a symlink whose name could not be verified.".into());
                };
                let pattern = unzip_pattern(&entry.name);
                match run_checked("unzip", &["-p", &p0, &pattern], None) {
                    Ok(target) if !unsafe_entry(target.trim()) => {}
                    Ok(target) => {
                        return Err(format!(
                            "Refusing to extract: symlink \"{}\" points outside the destination folder ({}).",
                            entry.name,
                            target.trim()
                        ));
                    }
                    Err(_) => {
                        return Err(format!(
                            "Refusing to extract: could not verify symlink \"{}\" target.",
                            entry.name
                        ));
                    }
                }
            }
        }
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("cannot create {}: {e}", dest.display()))?;
    let p = safe_path_arg(&path.to_string_lossy());
    let d = safe_path_arg(&dest.to_string_lossy());
    match kind_of(path) {
        Some(Kind::Zip) => run_checked("unzip", &["-o", &p, "-d", &d], None)
            .or_else(|e1| {
                run_checked("python3", &["-m", "zipfile", "-e", &p, &d], None)
                    .map_err(|_| format!("extract failed (unzip: {e1}; python3 zipfile also failed)"))
            })
            .map(|_| format!("Extracted to {}", dest.display())),
        Some(Kind::Tar) => run_checked("tar", &["-xf", &p, "-C", &d], None)
            .map(|_| format!("Extracted to {}", dest.display())),
        None => Err("unsupported archive type".to_string()),
    }
}

/// Create a zip of `source` (file or folder) at `output`. Paths inside the
/// zip are relative to the source's parent, like a normal file manager.
fn create_zip(source: &Path, output: &Path) -> Result<String, String> {
    if !source.exists() {
        return Err(format!("source does not exist: {}", source.display()));
    }
    let parent = source.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let base = source
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| "source has no file name".to_string())?;
    let out_abs = if output.is_absolute() {
        output.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join(output)
    };
    // Compare canonical paths: "foo" vs "$PWD/foo/out.zip" must still be
    // caught, and output == source must never delete the source (the old
    // code removed the output file before zipping, so zipping a file
    // onto itself destroyed it).
    let src_canon = std::fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    let out_canon = out_abs
        .parent()
        .and_then(|d| std::fs::canonicalize(d).ok())
        .map(|d| d.join(out_abs.file_name().unwrap_or_default()))
        .unwrap_or_else(|| out_abs.clone());
    if out_canon == src_canon {
        return Err("Output zip is the same file as the source — pick a different name.".into());
    }
    if src_canon.is_dir() && out_canon.starts_with(&src_canon) {
        return Err("Output zip is inside the folder being zipped — pick a location outside it.".into());
    }
    if let Some(dir) = out_abs.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    // Build into a temp sibling and rename over the output only on
    // success: `zip -r` updates an existing archive (keeping stale
    // deleted files), but deleting the old output first meant a failed
    // zip destroyed the previous archive too.
    let tmp = out_abs.with_file_name(format!(
        ".chess-archive-{}-{}.tmp.zip",
        std::process::id(),
        base.replace('/', "_")
    ));
    let _ = std::fs::remove_file(&tmp);
    let tmp_s = tmp.to_string_lossy().to_string();
    let base_arg = safe_path_arg(&base);
    let built = if tool_available("zip") {
        run_checked("zip", &["-r", &tmp_s, &base_arg], Some(&parent))
            .map(|_| format!("Created {}", out_abs.display()))
    } else if tool_available("python3") {
        run_checked("python3", &["-m", "zipfile", "-c", &tmp_s, &base_arg], Some(&parent))
            .map(|_| format!("Created {} (via python3 zipfile; `zip` not installed)", out_abs.display()))
    } else {
        Err("neither `zip` nor `python3` is installed — cannot create archives".to_string())
    };
    match built {
        Ok(msg) => {
            std::fs::rename(&tmp, &out_abs)
                .map_err(|e| format!("cannot move new archive into place: {e}"))?;
            Ok(msg)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

fn default_extract_dir(archive: &Path) -> PathBuf {
    let stem = archive
        .file_name()
        .map(|n| {
            let n = n.to_string_lossy().to_string();
            let lower = n.to_lowercase();
            for suf in [".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst", ".zip", ".tar", ".tgz", ".txz", ".tbz2"] {
                if lower.ends_with(suf) {
                    return n[..n.len() - suf.len()].to_string();
                }
            }
            n
        })
        .filter(|stem| !stem.is_empty() && stem != "." && stem != "..")
        .unwrap_or_else(|| "extracted".to_string());
    archive.parent().map(|p| p.join(&stem)).unwrap_or_else(|| PathBuf::from(stem))
}

struct App {
    dark: bool,
    shot: Shot,
    path_input: String,
    archive: Option<PathBuf>,
    entries: Vec<Entry>,
    filter: String,
    extract_dir: String,
    browse_dir: PathBuf,
    browse_input: String,
    create_source: String,
    create_output: String,
    status: String,
    tools: Vec<(&'static str, bool)>,
    browse_cache: Vec<(String, PathBuf, bool)>,
    browse_dirty: bool,
    selected_entry: Option<String>,
}

impl App {
    fn new(arg: Option<String>) -> Self {
        let home = home_dir();
        let mut app = App {
            dark: chess_ui::load_dark(),
            shot: Shot::new(),
            path_input: String::new(),
            archive: None,
            entries: Vec::new(),
            filter: String::new(),
            extract_dir: String::new(),
            browse_dir: home.clone(),
            browse_input: home.to_string_lossy().to_string(),
            create_source: String::new(),
            create_output: String::new(),
            status: "Open an archive, or pick one from the browser on the left.".to_string(),
            tools: ["unzip", "zip", "tar", "python3"].iter().map(|t| (*t, tool_available(t))).collect(),
            browse_cache: Vec::new(),
            browse_dirty: true,
            selected_entry: None,
        };
        if let Some(p) = arg {
            app.open(PathBuf::from(p));
        }
        app
    }

    fn open(&mut self, path: PathBuf) {
        self.path_input = path.to_string_lossy().to_string();
        if !path.exists() {
            self.status = format!("Not found: {}", path.display());
            self.archive = None;
            self.entries.clear();
            return;
        }
        if !path.is_file() {
            self.status = format!("Not a file: {}", path.display());
            self.archive = None;
            self.entries.clear();
            return;
        }
        match list_archive(&path) {
            Ok(entries) => {
                let total: u64 = entries.iter().filter_map(|e| e.size).fold(0u64, |a, b| a.saturating_add(b));
                let packed = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                self.selected_entry = None;
                self.status = format!(
                    "{} — {} entries, {} uncompressed, {} on disk",
                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                    entries.len(),
                    fmt_bytes(total),
                    fmt_bytes(packed)
                );
                self.extract_dir = default_extract_dir(&path).to_string_lossy().to_string();
                self.entries = entries;
                self.archive = Some(path);
            }
            Err(e) => {
                self.status = e;
                self.archive = None;
                self.entries.clear();
            }
        }
    }

    fn browse_rows(&self) -> Vec<(String, PathBuf, bool)> {
        // (label, path, is_dir) — dirs first, then archives, then other files
        let mut dirs = Vec::new();
        let mut archives = Vec::new();
        let mut others = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.browse_dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let path = e.path();
                let is_dir = path.is_dir(); // follows symlinks, so linked folders can be entered
                if is_dir {
                    dirs.push((name, path, true));
                } else if is_archive_name(&name) {
                    archives.push((name, path, false));
                } else {
                    others.push((name, path, false));
                }
            }
        }
        let by_name = |a: &(String, PathBuf, bool), b: &(String, PathBuf, bool)| {
            a.0.to_lowercase().cmp(&b.0.to_lowercase())
        };
        dirs.sort_by(by_name);
        archives.sort_by(by_name);
        others.sort_by(by_name);
        dirs.into_iter().chain(archives).chain(others).collect()
    }
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { chess_ui::glass_clear_color(self.dark) }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(ctx, self.dark);
        self.shot.tick(ctx);

        egui::SidePanel::left("browser")
            .resizable(true)
            .default_width(270.0)
            .show(ctx, |ui| {
                ui.heading("Browse");
                ui.horizontal(|ui| {
                    if ui.button("Home").clicked() {
                        self.browse_dir = home_dir(); self.browse_dirty = true;
                        self.browse_input = self.browse_dir.to_string_lossy().to_string();
                    }
                    if ui.button("Up").clicked() {
                        if let Some(parent) = self.browse_dir.parent() {
                            self.browse_dir = parent.to_path_buf(); self.browse_dirty = true;
                            self.browse_input = self.browse_dir.to_string_lossy().to_string();
                        }
                    }
                    if ui.button("Refresh").clicked() {
                        self.browse_dirty = true;
                    }
                });
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.browse_input)
                        .hint_text("folder path")
                        .desired_width(f32::INFINITY),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let p = PathBuf::from(self.browse_input.trim());
                    if p.is_dir() {
                        self.browse_dir = p; self.browse_dirty = true;
                    } else {
                        self.status = format!("Not a folder: {}", p.display());
                    }
                }
                ui.label(egui::RichText::new(self.browse_dir.to_string_lossy().to_string()).small().weak());
                ui.separator();
                ui.label(egui::RichText::new("Click a folder to enter it, an archive to open it.").small().weak());
                if self.browse_dirty { self.browse_cache = self.browse_rows(); self.browse_dirty = false; }
                let rows = self.browse_cache.clone();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if rows.is_empty() {
                        ui.label(egui::RichText::new("(empty or unreadable)").weak());
                    }
                    for (name, path, is_dir) in rows {
                        let is_arch = !is_dir && is_archive_name(&name);
                        let selected = self.archive.as_deref() == Some(path.as_path());
                        let resp = ui
                            .horizontal(|ui| {
                                chess_ui::file_mark(ui, is_dir);
                                chess_ui::row_label(ui, selected, &name, 32.0, false, 0.0)
                            })
                            .inner;
                        if resp.clicked() {
                            if is_dir {
                                self.browse_dir = path.clone(); self.browse_dirty = true;
                                self.browse_input = path.to_string_lossy().to_string();
                            } else if is_arch {
                                self.open(path.clone());
                            } else {
                                self.create_source = path.to_string_lossy().to_string();
                                self.status = format!("Create source set to {name}");
                            }
                        }
                        if resp.secondary_clicked() {
                            self.create_source = path.to_string_lossy().to_string();
                            self.status = format!("Create source set to {name}");
                        }
                    }
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            flat_header(ui, "Archive Manager", "Elogos OS \u{00b7} zip and tar, list, extract, create", "archive-manager", &mut self.dark);

            ui.horizontal(|ui| {
                ui.label("Archive:");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.path_input)
                        .hint_text("/path/to/file.zip or .tar.gz")
                        .desired_width(420.0),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Open").clicked() || enter {
                    let p = PathBuf::from(self.path_input.trim());
                    if p.as_os_str().is_empty() {
                        self.status = "Type an archive path first.".to_string();
                    } else {
                        self.open(p);
                    }
                }
                if ui.button("Reload").clicked() {
                    if let Some(p) = self.archive.clone() {
                        self.open(p);
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("Tools:");
                for (name, ok) in &self.tools {
                    let color = if *ok { egui::Color32::from_rgb(120, 220, 160) } else { egui::Color32::from_rgb(240, 120, 120) };
                    ui.label(egui::RichText::new(format!("{name} {}", if *ok { "ok" } else { "missing" })).small().color(color));
                }
            });
            ui.separator();

            // Extract row
            ui.horizontal(|ui| {
                ui.label("Extract to:");
                ui.add(egui::TextEdit::singleline(&mut self.extract_dir).desired_width(380.0));
                let can = self.archive.is_some() && !self.extract_dir.trim().is_empty();
                if ui.add_enabled(can, egui::Button::new("Extract")).clicked() {
                    if let Some(archive) = self.archive.clone() {
                        let dest = PathBuf::from(self.extract_dir.trim());
                        self.status = match extract_archive(&archive, &dest) {
                            Ok(msg) => msg,
                            Err(e) => e,
                        };
                    }
                }
            });

            // Create row
            ui.horizontal(|ui| {
                ui.label("Create zip from:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.create_source)
                        .hint_text("folder or file (right-click in browser to pick)")
                        .desired_width(300.0),
                );
                ui.label("as:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.create_output)
                        .hint_text("output.zip (blank = source.zip)")
                        .desired_width(200.0),
                );
                if ui.button("Create ZIP").clicked() {
                    let source = PathBuf::from(self.create_source.trim());
                    if source.as_os_str().is_empty() {
                        self.status = "Pick a source folder/file to zip first.".to_string();
                    } else {
                        let output = if self.create_output.trim().is_empty() {
                            // Always append: "foo" -> "foo.zip",
                            // "foo.bar" -> "foo.bar.zip", "a.txt" -> "a.txt.zip".
                            PathBuf::from(format!("{}.zip", source.to_string_lossy().trim_end_matches('/')))
                        } else {
                            PathBuf::from(self.create_output.trim())
                        };
                        self.status = match create_zip(&source, &output) {
                            Ok(msg) => {
                                self.create_output = output.to_string_lossy().to_string();
                                msg
                            }
                            Err(e) => e,
                        };
                    }
                }
            });
            ui.separator();

            ui.horizontal(|ui| {
                let total_size: u64 = self.entries.iter().filter_map(|e| e.size).sum();
                ui.label(egui::RichText::new(format!("{} entries · {} unpacked", self.entries.len(), fmt_bytes(total_size))).strong().color(ACCENT));
                ui.label("Filter:");
                let filter_resp = ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("name contains… (Ctrl+F)").desired_width(220.0));
                if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) {
                    filter_resp.request_focus();
                }
                if ui.button("Clear").clicked() {
                    self.filter.clear();
                }
            });

            if let Some(sel) = self.selected_entry.clone() {
                ui.horizontal(|ui| {
                    ui.label(format!("Selected: {sel}"));
                    if ui.button("Copy name").clicked() {
                        ui.ctx().copy_text(sel.clone());
                        self.status = "Entry name copied.".to_string();
                    }
                    let can = self.archive.is_some() && !self.extract_dir.trim().is_empty() && !unsafe_entry(&sel);
                    if ui.add_enabled(can, egui::Button::new("Extract selected only")).clicked() {
                        if let Some(archive) = self.archive.clone() {
                            let dest = PathBuf::from(self.extract_dir.trim());
                            let _ = std::fs::create_dir_all(&dest);
                            let a = safe_path_arg(&archive.to_string_lossy());
                            let d = safe_path_arg(&dest.to_string_lossy());
                            let pattern = unzip_pattern(&sel);
                            let r = match kind_of(&archive) {
                                // Escaped pattern: a member literally named
                                // "*.txt" must not extract every .txt file.
                                Some(Kind::Zip) => run_checked("unzip", &["-o", &a, &pattern, "-d", &d], None),
                                Some(Kind::Tar) => run_checked("tar", &["--no-wildcards", "-xf", &a, "-C", &d, "--", &sel], None),
                                None => Err("unsupported archive".into()),
                            };
                            self.status = match r { Ok(_) => format!("Extracted {sel} to {d}"), Err(e) => e };
                            self.browse_dirty = true;
                        }
                    }
                });
            }
            let filter = self.filter.to_lowercase();
            let shown: Vec<&Entry> = self
                .entries
                .iter()
                .filter(|e| filter.is_empty() || e.name.to_lowercase().contains(&filter))
                .collect();
            if filter.is_empty() {
                // count already shown above
            } else {
                ui.label(egui::RichText::new(format!("{} match the filter", shown.len())).small().weak());
            }

            egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((ui.available_height() - 34.0).max(80.0)).show(ui, |ui| {
                if self.archive.is_none() {
                    ui.label(egui::RichText::new("No archive open.").weak());
                } else if shown.is_empty() {
                    ui.label(egui::RichText::new("No entries match.").weak());
                } else {
                    egui::Grid::new("entries").striped(true).num_columns(2).min_col_width(90.0).show(ui, |ui| {
                        ui.strong("Size");
                        ui.strong("Name");
                        ui.end_row();
                        for e in shown {
                            ui.label(match e.size {
                                Some(s) => fmt_bytes(s),
                                None => "—".to_string(),
                            });
                            let is_sel = self.selected_entry.as_deref() == Some(e.name.as_str());
                            if ui.selectable_label(is_sel, &e.name).clicked() {
                                self.selected_entry = Some(e.name.clone());
                            }
                            ui.end_row();
                        }
                    });
                }
            });

            ui.separator();
            ui.label(egui::RichText::new(&self.status).small());
        });
    }
}

fn selftest() -> i32 {
    let has_zip = tool_available("zip") && tool_available("unzip");
    let has_tar = tool_available("tar");
    let has_python = tool_available("python3");
    if !has_zip && !has_tar && !has_python {
        println!("PASS-SKIP (no zip/unzip, tar, or python3 on PATH)");
        return 0;
    }
    if !(unsafe_entry("../evil") && unsafe_entry("/etc/passwd") && !unsafe_entry("a/b.txt")) {
        println!("FAIL: unsafe_entry check wrong");
        return 1;
    }
    if unzip_pattern("*.txt") != "\\*.txt" || unzip_pattern("-x") != "[-]x" {
        println!("FAIL: unzip_pattern escaping wrong");
        return 1;
    }
    let dir = std::env::temp_dir().join(format!("chess-archive-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let setup = (|| -> Result<PathBuf, String> {
        std::fs::create_dir_all(dir.join("sub")).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("hello.txt"), "hello chess os\n").map_err(|e| e.to_string())?;
        std::fs::write(dir.join("sub").join("nested.txt"), "nested\n").map_err(|e| e.to_string())?;
        Ok(dir.clone())
    })();
    let dir = match setup {
        Ok(d) => d,
        Err(e) => {
            println!("FAIL: cannot set up temp dir: {e}");
            return 1;
        }
    };

    let result = (|| -> Result<String, String> {
        let archive = if has_zip || has_python {
            let out = dir.join("test.zip");
            create_zip(&dir.join("hello.txt"), &out)?;
            // zip a folder too, so listing covers nested entries
            let out2 = dir.join("folder.zip");
            let parent = dir.clone();
            if has_zip {
                run_checked("zip", &["-r", &out2.to_string_lossy(), "sub", "hello.txt"], Some(&parent))?;
            } else {
                run_checked("python3", &["-m", "zipfile", "-c", &out2.to_string_lossy(), "sub", "hello.txt"], Some(&parent))?;
            }
            out2
        } else {
            let out = dir.join("test.tar.gz");
            run_checked("tar", &["-czf", &out.to_string_lossy(), "hello.txt", "sub"], Some(&dir))?;
            out
        };
        let entries = list_archive(&archive)?;
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        if !names.iter().any(|n| n.ends_with("hello.txt")) || !names.iter().any(|n| n.ends_with("nested.txt")) {
            return Err(format!("listing missing expected entries: {names:?}"));
        }
        let dest = dir.join("extracted");
        extract_archive(&archive, &dest)?;
        let hello = std::fs::read_to_string(dest.join("hello.txt")).map_err(|e| e.to_string())?;
        let nested = std::fs::read_to_string(dest.join("sub").join("nested.txt")).map_err(|e| e.to_string())?;
        if hello != "hello chess os\n" || nested != "nested\n" {
            return Err("extracted contents do not match originals".to_string());
        }
        Ok(format!("{} entries listed, extracted and verified", entries.len()))
    })();

    let _ = std::fs::remove_dir_all(&dir);
    match result {
        Ok(msg) => {
            println!("PASS ({msg})");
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
        "chess-archive-manager",
        env!("CARGO_PKG_VERSION"),
        "Usage: chess-archive-manager [ARCHIVE.zip|.tar.gz]\n  --selftest  run built-in checks",
    );
    if cli.selftest {
        std::process::exit(selftest());
    }
    let arg = cli.positional.into_iter().next();
    if let Err(e) = run_app("Archive Manager", [980.0, 640.0], App::new(arg)) {
        eprintln!("archive-manager: {e}");
        std::process::exit(1);
    }
}
