//! Elogos OS File Manager — egui/eframe 0.32.
//! Flat near-black GUI (tab bar, icon toolbar, breadcrumb pill, Quick
//! Access sidebar with disk bars, sortable columns) inspired by the
//! WinRust explorer screenshot — original Linux code, see NOTICE.md.
//! Backend unchanged: tabs, history, search, sorting, clipboard
//! (copy/cut/paste), rename/new-folder dialogs, trash via `gio trash`
//! with a permanent-delete confirmation fallback, properties panel.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chess_ui::Icon;
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Rect, RichText, Stroke};

// ---------------------------------------------------------------- helpers

fn home_dir() -> PathBuf {
    match std::env::var_os("HOME") {
        Some(h) if !h.is_empty() => PathBuf::from(h),
        _ => PathBuf::from("/"),
    }
}

/// Local UTC offset in seconds, asked from `date +%z` once at startup.
fn local_offset_secs() -> i64 {
    let out = chess_ui::run_cmd("date", &["+%z"]).unwrap_or_default();
    let s = out.trim();
    if s.len() == 5 {
        let sign: i64 = if s.starts_with('-') { -1 } else { 1 };
        let hh: i64 = s.get(1..3).and_then(|v| v.parse().ok()).unwrap_or(0);
        let mm: i64 = s.get(3..5).and_then(|v| v.parse().ok()).unwrap_or(0);
        sign * (hh * 3600 + mm * 60)
    } else {
        0
    }
}

/// Format a SystemTime as "YYYY-MM-DD HH:MM" in local time (no chrono).
fn fmt_time(t: Option<SystemTime>, offset_secs: i64) -> String {
    let Some(t) = t else { return "-".to_string() };
    let secs: i64 = match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    } + offset_secs;
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    // Civil-from-days algorithm (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        y,
        m,
        d,
        tod / 3600,
        (tod % 3600) / 60
    )
}

/// Natural order: file2 < file10 (digit runs compared numerically).
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&x), Some(&y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new(); while ai.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) { na.push(ai.next().unwrap()); }
                let mut nb = String::new(); while bi.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) { nb.push(bi.next().unwrap()); }
                let ord = na.trim_start_matches('0').len().cmp(&nb.trim_start_matches('0').len())
                    .then_with(|| na.trim_start_matches('0').cmp(nb.trim_start_matches('0')));
                if ord != Ordering::Equal { return ord; }
            }
            (Some(&x), Some(&y)) => { if x != y { return x.cmp(&y); } ai.next(); bi.next(); }
        }
    }
}

fn kind_of(path: &Path, is_dir: bool, is_symlink: bool) -> String {
    if is_dir {
        return if is_symlink { "File folder (link)".into() } else { "File folder".into() };
    }
    if is_symlink {
        return "Link".into();
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if !ext.is_empty() && ext.len() <= 8 => {
            format!("{} file", ext.to_uppercase())
        }
        _ => "File".into(),
    }
}

/// Recursive copy (files, folders, symlinks recreated as symlinks).
fn copy_path(src: &Path, dst: &Path) -> Result<(), String> {
    let md = std::fs::symlink_metadata(src)
        .map_err(|e| format!("{}: {}", src.display(), e))?;
    let ft = md.file_type();
    if ft.is_symlink() {
        let target = std::fs::read_link(src)
            .map_err(|e| format!("{}: {}", src.display(), e))?;
        std::os::unix::fs::symlink(&target, dst)
            .map_err(|e| format!("{}: {}", dst.display(), e))?;
        Ok(())
    } else if ft.is_dir() {
        if dst.starts_with(src) {
            return Err("Cannot copy a folder into itself".into());
        }
        std::fs::create_dir_all(dst)
            .map_err(|e| format!("{}: {}", dst.display(), e))?;
        let rd = std::fs::read_dir(src)
            .map_err(|e| format!("{}: {}", src.display(), e))?;
        for entry in rd {
            let entry = entry.map_err(|e| e.to_string())?;
            copy_path(&entry.path(), &dst.join(entry.file_name()))?;
        }
        // Preserve folder permissions (after filling it, so a read-only
        // source folder does not block its own copy).
        let _ = std::fs::set_permissions(dst, md.permissions());
        Ok(())
    } else if ft.is_file() {
        std::fs::copy(src, dst)
            .map(|_| ())
            .map_err(|e| format!("{}: {}", src.display(), e))?;
        // Preserve modification time (fs::copy does not).
        let _ = chess_ui::run_cmd_checked(
            "touch",
            &["-r", &chess_ui::safe_path_arg(&src.to_string_lossy()), &chess_ui::safe_path_arg(&dst.to_string_lossy())],
        );
        Ok(())
    } else {
        // FIFO/socket/device: fs::copy would block forever on a FIFO or
        // read a device endlessly, freezing the whole app.
        Err(format!("Cannot copy special file: {}", src.display()))
    }
}

/// Move: rename, falling back to copy + delete across filesystems.
fn move_path(src: &Path, dst: &Path) -> Result<(), String> {
    if src == dst {
        return Ok(());
    }
    let md = std::fs::symlink_metadata(src)
        .map_err(|e| format!("{}: {}", src.display(), e))?;
    if md.is_dir() && dst.starts_with(src) {
        return Err("Cannot move a folder into itself".into());
    }
    match std::fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            copy_path(src, dst)?;
            delete_path(src)
        }
    }
}

fn delete_path(path: &Path) -> Result<(), String> {
    let md = std::fs::symlink_metadata(path)
        .map_err(|e| format!("{}: {}", path.display(), e))?;
    if md.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
    .map_err(|e| format!("{}: {}", path.display(), e))
}

/// First free destination: "name", "name (copy)", "name (copy 2)", ...
fn unique_dest(dir: &Path, src: &Path) -> PathBuf {
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "item".to_string());
    let first = dir.join(&name);
    if !first.exists() && std::fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let stem = Path::new(&name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.clone());
    let ext = Path::new(&name)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for i in 1..10_000 {
        let cand = if i == 1 {
            dir.join(format!("{} (copy){}", stem, ext))
        } else {
            dir.join(format!("{} (copy {}){}", stem, i, ext))
        };
        if std::fs::symlink_metadata(&cand).is_err() {
            return cand;
        }
    }
    dir.join(format!("{} (copy {})", name, std::process::id()))
}

/// Recursive (size, item count, unreadable count), not following
/// symlinks, depth-capped. Unreadable entries are reported so the
/// properties panel does not present an undercount as exact.
fn dir_stats(path: &Path) -> (u64, u64, u64) {
    fn walk(p: &Path, depth: u32, size: &mut u64, count: &mut u64, errors: &mut u64) {
        if depth > 64 {
            *errors += 1;
            return;
        }
        let rd = match std::fs::read_dir(p) {
            Ok(rd) => rd,
            Err(_) => {
                *errors += 1;
                return;
            }
        };
        for entry in rd {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => {
                    *errors += 1;
                    continue;
                }
            };
            *count += 1;
            let ep = entry.path();
            match std::fs::symlink_metadata(&ep) {
                Ok(md) => {
                    if md.is_dir() {
                        walk(&ep, depth + 1, size, count, errors);
                    } else {
                        *size = size.saturating_add(md.len());
                    }
                }
                Err(_) => *errors += 1,
            }
        }
    }
    let (mut size, mut count, mut errors) = (0u64, 0u64, 0u64);
    walk(path, 0, &mut size, &mut count, &mut errors);
    (size, count, errors)
}

fn valid_name(name: &str) -> Result<String, String> {
    let n = name.trim().to_string();
    if n.is_empty() {
        return Err("Name cannot be empty".into());
    }
    if n == "." || n == ".." || n.contains('/') {
        return Err("Name cannot contain '/'".into());
    }
    if n.chars().any(|c| c.is_control()) {
        return Err("Name cannot contain control characters".into());
    }
    if n.len() > 255 {
        return Err("Name is too long (max 255 bytes)".into());
    }
    Ok(n)
}

// ------------------------------------------------------------------- types

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Name,
    Size,
    Date,
    Type,
}

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    is_symlink: bool,
    size: u64,
    modified: Option<SystemTime>,
    kind: String,
}

enum Dialog {
    NewFolder(String, bool),       // name, focus requested
    Rename(PathBuf, String, bool), // path, name, focus requested
    ConfirmDelete(PathBuf, String), // path, why trash was unavailable
    EmptyTrash,
}

// --------------------------------------------------------------------- app


/// Details-pane preview for the properties panel (WinRust/Explorer
/// style): first lines of a text file, or pixel size of an image.
/// Read once per selection and cached by the caller — never per frame.
/// Returns None for folders, binaries and unreadable files.
fn file_preview(path: &Path) -> Option<String> {
    use std::io::Read;
    let md = std::fs::metadata(path).ok()?;
    if !md.is_file() || md.len() == 0 {
        return None;
    }
    let mut buf = vec![0u8; 8192];
    let n = std::fs::File::open(path).ok()?.read(&mut buf).ok()?;
    buf.truncate(n);
    if let Some((w, h, kind)) = image_dimensions(&buf) {
        return Some(format!("{} image · {} × {} pixels", kind, w, h));
    }
    // Text only if it decodes cleanly and has no NUL bytes.
    if buf.contains(&0) {
        return None;
    }
    let text = String::from_utf8_lossy(&buf);
    if text.chars().filter(|c| *c == '\u{fffd}').count() > 4 {
        return None;
    }
    let lines: Vec<&str> = text.lines().take(8).collect();
    if lines.is_empty() {
        return None;
    }
    let mut out = lines.join("\n");
    if text.lines().count() > 8 || md.len() as usize > n {
        out.push_str("\n…");
    }
    Some(out)
}

/// Pixel size from PNG/JPEG/GIF headers (no image crate needed).
fn image_dimensions(b: &[u8]) -> Option<(u32, u32, &'static str)> {
    if b.len() >= 24 && &b[0..8] == b"\x89PNG\r\n\x1a\n" && &b[12..16] == b"IHDR" {
        let w = u32::from_be_bytes(b[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(b[20..24].try_into().ok()?);
        return Some((w, h, "PNG"));
    }
    if b.len() >= 10 && (&b[0..6] == b"GIF87a" || &b[0..6] == b"GIF89a") {
        let w = u16::from_le_bytes(b[6..8].try_into().ok()?) as u32;
        let h = u16::from_le_bytes(b[8..10].try_into().ok()?) as u32;
        return Some((w, h, "GIF"));
    }
    if b.len() >= 4 && b[0] == 0xFF && b[1] == 0xD8 {
        // Walk JPEG markers to a start-of-frame segment.
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xFF {
                return None;
            }
            let marker = b[i + 1];
            if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC {
                let h = u16::from_be_bytes(b[i + 5..i + 7].try_into().ok()?) as u32;
                let w = u16::from_be_bytes(b[i + 7..i + 9].try_into().ok()?) as u32;
                return Some((w, h, "JPEG"));
            }
            let len = u16::from_be_bytes(b[i + 2..i + 4].try_into().ok()?) as usize;
            if len < 2 {
                return None;
            }
            i += 2 + len;
        }
    }
    None
}

struct FileManager {
    dark: bool,
    shot: chess_ui::Shot,
    current: PathBuf,
    entries: Vec<Entry>,
    history: Vec<PathBuf>,
    hist_idx: usize,
    selected: Option<PathBuf>,
    search: String,
    show_hidden: bool,
    sort: SortKey,
    sort_asc: bool,
    clipboard: Option<(PathBuf, bool)>, // (path, is_cut)
    pending_clipboard_text: Option<String>,
    dialog: Option<Dialog>,
    show_props: bool,
    props_stats: Option<(PathBuf, u64, u64, u64)>, // path, size, count, unreadable
    props_preview: Option<(PathBuf, Option<String>)>, // cached details preview
    editing_path: bool,
    path_input: String,
    status: String,
    status_err: bool,
    tz_offset: i64,
    tabs: Vec<TabSnap>,
    active_tab: usize,
    grid_view: bool,
    search_open: bool,
    disks: Vec<DiskInfo>,
    places: Vec<(String, PathBuf, Icon)>,
    visible_cache: Option<(u64, String, bool, SortKey, bool, Vec<usize>)>,
    generation: u64,
    search_focus: bool,
    path_focus: bool,
    dir_mtime: Option<SystemTime>,
    last_mtime_check: std::time::Instant,
}

/// One tab's navigation state (the active tab lives in the fields
/// above and is snapshotted into here on switch).
#[derive(Clone)]
struct TabSnap {
    current: PathBuf,
    history: Vec<PathBuf>,
    hist_idx: usize,
    selected: Option<PathBuf>,
    search: String,
}

#[derive(Clone)]
struct DiskInfo {
    label: String,
    path: PathBuf,
    free: u64,
    total: u64,
}

/// Real disk usage from `df` for / and $HOME (deduped by mount point).
fn load_disks() -> Vec<DiskInfo> {
    let mut out: Vec<DiskInfo> = Vec::new();
    let mut mounts: Vec<String> = Vec::new();
    for path in [PathBuf::from("/"), home_dir()] {
        let p = chess_ui::safe_path_arg(&path.to_string_lossy());
        // --output with target last: a long filesystem name wraps plain
        // df output onto two lines and shifted every field.
        let Ok(text) = chess_ui::run_cmd_checked("df", &["-B1", "-P", "--output=size,avail,target", &p]) else { continue };
        let Some(line) = text.lines().nth(1) else { continue };
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 3 {
            continue;
        }
        let total: u64 = fields[0].parse().unwrap_or(0);
        let free: u64 = fields[1].parse().unwrap_or(0);
        let mount = fields[2..].join(" ");
        if total == 0 || mounts.contains(&mount) {
            continue;
        }
        mounts.push(mount.clone());
        let label = if mount == "/" {
            "Local disk (/)".to_string()
        } else if path == home_dir() {
            "Home".to_string()
        } else {
            format!("Disk ({})", mount)
        };
        out.push(DiskInfo { label, path: PathBuf::from(mount), free, total });
    }
    out
}

/// "Today, 19:14" / "Yesterday, 09:02" / "12 Dec 2026, 19:14".
fn fmt_date_relative(t: Option<SystemTime>, offset_secs: i64) -> String {
    let Some(t) = t else { return "-".to_string() };
    let secs: i64 = match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    } + offset_secs;
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(secs)
        + offset_secs;
    let days = secs.div_euclid(86_400);
    let today = now_secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let hm = format!("{:02}:{:02}", tod / 3600, (tod % 3600) / 60);
    match today - days {
        0 => format!("Today, {}", hm),
        1 => format!("Yesterday, {}", hm),
        _ => {
            let z = days + 719_468;
            let era = z.div_euclid(146_097);
            let doe = z.rem_euclid(146_097);
            let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
            let y = yoe + era * 400;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let d = doy - (153 * mp + 2) / 5 + 1;
            let m = if mp < 10 { mp + 3 } else { mp - 9 };
            let y = if m <= 2 { y + 1 } else { y };
            const MON: [&str; 12] = ["Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"];
            format!("{} {} {}, {}", d, MON[(m - 1).clamp(0, 11) as usize], y, hm)
        }
    }
}

impl FileManager {
    fn new(arg: Option<String>) -> Self {
        // Optional start argument: a folder opens there; a file opens
        // its folder with the file selected (desktop "open with").
        let mut start_selected: Option<PathBuf> = None;
        let home = match arg.map(PathBuf::from) {
            Some(p) if p.is_dir() => {
                std::fs::canonicalize(&p).unwrap_or_else(|_| home_dir())
            }
            Some(p) if p.exists() => {
                let parent = p
                    .parent()
                    .map(|d| d.to_path_buf())
                    .filter(|d| !d.as_os_str().is_empty())
                    .unwrap_or_else(|| PathBuf::from("."));
                let parent = std::fs::canonicalize(&parent).unwrap_or_else(|_| home_dir());
                if let Some(name) = p.file_name() {
                    start_selected = Some(parent.join(name));
                }
                parent
            }
            _ => home_dir(),
        };
        let mut app = Self {
            dark: chess_ui::load_dark(),
            shot: chess_ui::Shot::new(),
            current: home.clone(),
            entries: Vec::new(),
            history: vec![home.clone()],
            hist_idx: 0,
            selected: None,
            search: String::new(),
            show_hidden: false,
            sort: SortKey::Name,
            sort_asc: true,
            clipboard: None,
            pending_clipboard_text: None,
            dialog: None,
            show_props: false,
            props_stats: None,
            props_preview: None,
            editing_path: false,
            path_input: String::new(),
            status: String::new(),
            status_err: false,
            tz_offset: local_offset_secs(),
            tabs: vec![TabSnap {
                current: home.clone(),
                history: vec![home.clone()],
                hist_idx: 0,
                selected: None,
                search: String::new(),
            }],
            active_tab: 0,
            grid_view: std::env::var_os("CHESS_FM_GRID").is_some(),
            search_open: false,
            disks: load_disks(),
            places: Vec::new(),
            visible_cache: None,
            generation: 0,
            search_focus: false,
            path_focus: false,
            dir_mtime: None,
            last_mtime_check: std::time::Instant::now(),
        };
        app.selected = start_selected;
        app.places = app.places();
        app.reload();
        if std::env::var_os("CHESS_FM_PROPS").is_some() {
            if let Some(e) = app.entries.iter().find(|e| !e.is_dir) {
                app.selected = Some(e.path.clone());
                app.show_props = true;
            }
        }
        app
    }

    fn set_status(&mut self, msg: impl Into<String>, err: bool) {
        self.status = msg.into();
        self.status_err = err;
    }

    fn reload(&mut self) {
        self.generation += 1;
        self.dir_mtime = std::fs::metadata(&self.current).and_then(|m| m.modified()).ok();
        self.entries.clear();
        match std::fs::read_dir(&self.current) {
            Ok(rd) => {
                for entry in rd.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let link_md = std::fs::symlink_metadata(&path).ok();
                    let is_symlink = link_md
                        .as_ref()
                        .map(|m| m.file_type().is_symlink())
                        .unwrap_or(false);
                    // Follow symlinks for dir/size display; fall back to link.
                    let md = std::fs::metadata(&path).ok().or(link_md);
                    let (is_dir, size, modified) = match &md {
                        Some(m) => (m.is_dir(), m.len(), m.modified().ok()),
                        None => (false, 0, None),
                    };
                    let kind = kind_of(&path, is_dir, is_symlink);
                    self.entries.push(Entry {
                        name,
                        path,
                        is_dir,
                        is_symlink,
                        size,
                        modified,
                        kind,
                    });
                }
            }
            Err(e) => {
                let msg = format!("Cannot open {}: {}", self.current.display(), e);
                self.set_status(msg, true);
            }
        }
        if let Some(sel) = &self.selected {
            if !self.entries.iter().any(|e| &e.path == sel) {
                self.selected = None;
            }
        }
    }

    fn navigate(&mut self, path: PathBuf) {
        let target = std::fs::canonicalize(&path).unwrap_or(path);
        if !target.is_dir() {
            self.set_status(format!("Not a folder: {}", target.display()), true);
            return;
        }
        if target == self.current {
            self.reload();
            return;
        }
        self.history.truncate(self.hist_idx + 1);
        self.history.push(target.clone());
        self.hist_idx = self.history.len() - 1;
        self.current = target;
        self.selected = None;
        self.search.clear();
        self.props_stats = None;
        self.reload();
    }

    fn go_back(&mut self) {
        if self.hist_idx > 0 {
            self.hist_idx -= 1;
            self.current = self.history[self.hist_idx].clone();
            self.selected = None;
            self.search.clear();
            self.reload();
        }
    }

    fn go_forward(&mut self) {
        if self.hist_idx + 1 < self.history.len() {
            self.hist_idx += 1;
            self.current = self.history[self.hist_idx].clone();
            self.selected = None;
            self.search.clear();
            self.reload();
        }
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.current.parent().map(|p| p.to_path_buf()) {
            self.navigate(parent);
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.navigate(path);
        } else {
            let p = path.to_string_lossy().into_owned();
            match chess_ui::spawn_cmd("xdg-open", &[&chess_ui::safe_path_arg(&p)]) {
                Ok(()) => self.set_status(format!("Opening {}", path.display()), false),
                Err(e) => self.set_status(e, true),
            }
        }
    }

    fn visible_indices(&mut self) -> Vec<usize> {
        if let Some((g, q, h, k, asc, idx)) = &self.visible_cache {
            if *g == self.generation && *q == self.search && *h == self.show_hidden && *k == self.sort && *asc == self.sort_asc {
                return idx.clone();
            }
        }
        let q = self.search.trim().to_lowercase();
        let mut idx: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                (self.show_hidden || !e.name.starts_with('.'))
                    && (q.is_empty() || e.name.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        let sort = self.sort;
        let asc = self.sort_asc;
        idx.sort_by(|&a, &b| {
            let (ea, eb) = (&self.entries[a], &self.entries[b]);
            // Folders first, always.
            match (ea.is_dir, eb.is_dir) {
                (true, false) => return Ordering::Less,
                (false, true) => return Ordering::Greater,
                _ => {}
            }
            let ord = match sort {
                SortKey::Name => natural_cmp(&ea.name, &eb.name),
                SortKey::Size => ea.size.cmp(&eb.size),
                SortKey::Date => ea.modified.cmp(&eb.modified),
                SortKey::Type => ea
                    .kind
                    .to_lowercase()
                    .cmp(&eb.kind.to_lowercase())
                    .then(ea.name.to_lowercase().cmp(&eb.name.to_lowercase())),
            };
            if asc { ord } else { ord.reverse() }
        });
        self.visible_cache = Some((self.generation, self.search.clone(), self.show_hidden, self.sort, self.sort_asc, idx.clone()));
        idx
    }

    // ------------------------------------------------------------ actions

    fn do_copy(&mut self, cut: bool) {
        if let Some(sel) = self.selected.clone() {
            let name = sel
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            // Also put the path on the system clipboard: egui only
            // delivers a Paste event for Ctrl+V when the clipboard has
            // text, so without this the paste shortcut is dead whenever
            // the clipboard is empty.
            self.pending_clipboard_text = Some(sel.to_string_lossy().into_owned());
            self.clipboard = Some((sel, cut));
            self.set_status(
                format!("{} \"{}\" — Paste to place it", if cut { "Cut" } else { "Copied" }, name),
                false,
            );
        }
    }

    fn do_paste(&mut self) {
        let Some((src, cut)) = self.clipboard.clone() else {
            return;
        };
        if !src.exists() && std::fs::symlink_metadata(&src).is_err() {
            self.set_status("Clipboard item no longer exists", true);
            self.clipboard = None;
            return;
        }
        if cut && src.parent() == Some(self.current.as_path()) {
            self.set_status("Item is already in this folder", false);
            self.clipboard = None;
            return;
        }
        let dst = unique_dest(&self.current, &src);
        let result = if cut {
            move_path(&src, &dst)
        } else {
            copy_path(&src, &dst)
        };
        match result {
            Ok(()) => {
                let verb = if cut { "Moved" } else { "Pasted" };
                self.set_status(format!("{} to {}", verb, dst.display()), false);
                if cut {
                    self.clipboard = None;
                }
                self.selected = Some(dst);
                self.reload();
            }
            Err(e) => {
                // Remove the partial copy so it does not linger as a
                // half-copied folder (unique_dest guaranteed dst was new).
                let _ = delete_path(&dst);
                self.set_status(e, true);
                self.reload();
            }
        }
    }

    fn do_delete(&mut self) {
        let Some(sel) = self.selected.clone() else { return };
        let p = sel.to_string_lossy().into_owned();
        // Checked: gio failing after printing to stdout used to be
        // reported as "Moved to Trash" while the file stayed put.
        match chess_ui::run_cmd_checked("gio", &["trash", &chess_ui::safe_path_arg(&p)]) {
            Ok(_) => {
                self.set_status(format!("Moved to Trash: {}", sel.display()), false);
                if self.clipboard.as_ref().map(|(c, _)| c) == Some(&sel) {
                    self.clipboard = None;
                }
                self.selected = None;
                self.reload();
            }
            Err(e) => {
                // No gio / trash failed: ask before deleting permanently.
                self.dialog = Some(Dialog::ConfirmDelete(sel, e));
            }
        }
    }

    fn places(&self) -> Vec<(String, PathBuf, Icon)> {
        let home = home_dir();
        // Honour xdg-user-dirs (localised folder names) when configured.
        let mut xdg: std::collections::HashMap<String, PathBuf> = std::collections::HashMap::new();
        if let Ok(text) = std::fs::read_to_string(home.join(".config/user-dirs.dirs")) {
            for line in text.lines() {
                if let Some((key, value)) = line.trim().split_once('=') {
                    let value = value.trim().trim_matches('"');
                    let path = if let Some(rest) = value.strip_prefix("$HOME/") {
                        home.join(rest)
                    } else if value == "$HOME" {
                        home.clone()
                    } else {
                        PathBuf::from(value)
                    };
                    xdg.insert(key.trim().to_string(), path);
                }
            }
        }
        let dir = |key: &str, fallback: &str| {
            xdg.get(key).cloned().unwrap_or_else(|| home.join(fallback))
        };
        vec![
            ("Home".into(), home.clone(), Icon::Home),
            ("Desktop".into(), dir("XDG_DESKTOP_DIR", "Desktop"), Icon::Desktop),
            ("Downloads".into(), dir("XDG_DOWNLOAD_DIR", "Downloads"), Icon::Download),
            ("Documents".into(), dir("XDG_DOCUMENTS_DIR", "Documents"), Icon::Document),
            ("Pictures".into(), dir("XDG_PICTURES_DIR", "Pictures"), Icon::Picture),
            ("Music".into(), dir("XDG_MUSIC_DIR", "Music"), Icon::Music),
            ("Videos".into(), dir("XDG_VIDEOS_DIR", "Videos"), Icon::Video),
            ("Trash".into(), home.join(".local/share/Trash/files"), Icon::Trash),
            ("This PC".into(), PathBuf::from("/"), Icon::Pc),
        ]
    }

    // ------------------------------------------------------------ tabs

    fn sync_tab(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.current = self.current.clone();
            tab.history = self.history.clone();
            tab.hist_idx = self.hist_idx;
            tab.selected = self.selected.clone();
            tab.search = self.search.clone();
        }
    }

    fn load_tab(&mut self, i: usize) {
        let tab = self.tabs[i].clone();
        self.active_tab = i;
        self.current = tab.current;
        self.history = tab.history;
        self.hist_idx = tab.hist_idx;
        self.selected = tab.selected;
        self.search = tab.search;
        self.props_stats = None;
        self.editing_path = false;
        self.reload();
    }

    fn switch_tab(&mut self, i: usize) {
        if i >= self.tabs.len() || i == self.active_tab {
            return;
        }
        self.sync_tab();
        self.load_tab(i);
    }

    fn new_tab(&mut self) {
        if self.tabs.len() >= 12 {
            self.set_status("Tab limit reached (12) — close a tab first", true);
            return;
        }
        self.sync_tab();
        let home = home_dir();
        self.tabs.push(TabSnap {
            current: home.clone(),
            history: vec![home],
            hist_idx: 0,
            selected: None,
            search: String::new(),
        });
        let i = self.tabs.len() - 1;
        self.load_tab(i);
    }

    fn close_tab(&mut self, i: usize) {
        if self.tabs.len() <= 1 || i >= self.tabs.len() {
            return;
        }
        self.sync_tab();
        self.tabs.remove(i);
        let next = if i == self.active_tab {
            i.min(self.tabs.len() - 1)
        } else if i < self.active_tab {
            self.active_tab - 1
        } else {
            self.active_tab
        };
        self.load_tab(next);
    }

}

// ---------------------------------------------------------------------- UI
//
// Flat layout inspired by the WinRust explorer screenshot (see
// NOTICE.md): tab bar, icon toolbar, breadcrumb pill, Quick Access
// sidebar with disk-usage bars, sortable Name/Date/Type/Size columns,
// status bar. Original egui code; all file operations above are the
// pre-existing Elogos OS backend, unchanged.

fn icon_btn(ui: &mut egui::Ui, icon: Icon, enabled: bool, tip: &str, f: &chess_ui::Flat) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), f.hover);
    }
    if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), f.selected);
    }
    let color = if enabled { f.text } else { f.faint };
    let ir = Rect::from_center_size(rect.center(), egui::vec2(19.0, 19.0));
    chess_ui::draw_icon(ui.painter(), ir, icon, color, false);
    let resp = if enabled { resp } else { resp };
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

impl eframe::App for FileManager {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { chess_ui::glass_clear_color(self.dark) }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        chess_ui::apply_theme(ctx, self.dark);
        self.shot.tick(ctx);
        if let Some(text) = self.pending_clipboard_text.take() {
            ctx.copy_text(text);
        }
        self.handle_keys(ctx);
        // Notice external changes (downloads finishing, USB copies)
        // without a manual F5: check the folder mtime every 2s.
        ctx.request_repaint_after(std::time::Duration::from_secs(2));
        if self.dialog.is_none()
            && !self.editing_path
            && self.last_mtime_check.elapsed() >= std::time::Duration::from_secs(2)
        {
            self.last_mtime_check = std::time::Instant::now();
            let mtime = std::fs::metadata(&self.current).and_then(|m| m.modified()).ok();
            if mtime.is_some() && mtime != self.dir_mtime {
                self.reload();
            }
        }
        let f = chess_ui::flat(self.dark);

        // ------------------------------------------------------ tab bar
        // ---------------------------------------------------- toolbar
        egui::TopBottomPanel::top("fm_top")
            .frame(
                egui::Frame::new()
                    .fill(f.bg)
                    .inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 6 }),
            )
            .show(ctx, |ui| {
                self.tab_bar_ui(ui, &f);
                ui.add_space(4.0);
                self.toolbar_ui(ui, &f);
            });

        // ---------------------------------------------------- status bar
        egui::TopBottomPanel::bottom("fm_status")
            .frame(
                egui::Frame::new()
                    .fill(f.bg)
                    .stroke(Stroke::new(1.0_f32, f.border))
                    .inner_margin(egui::Margin { left: 14, right: 14, top: 5, bottom: 5 }),
            )
            .show(ctx, |ui| {
                let visible = self.visible_indices().len();
                ui.horizontal(|ui| {
                    let mut left = format!("{} items", self.entries.len());
                    if visible != self.entries.len() {
                        left.push_str(&format!("  ({} shown)", visible));
                    }
                    if let Some(sel) = &self.selected {
                        if let Some(name) = sel.file_name() {
                            left.push_str(&format!("  ·  {}", name.to_string_lossy()));
                        }
                    }
                    ui.label(RichText::new(left).size(12.5).color(f.weak));
                    if !self.status.is_empty() {
                        ui.add_space(14.0);
                        let color = if self.status_err {
                            Color32::from_rgb(255, 120, 120)
                        } else {
                            f.accent
                        };
                        ui.label(RichText::new(&self.status).size(12.5).color(color));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let sort_name = match self.sort {
                            SortKey::Name => "Name",
                            SortKey::Date => "Date",
                            SortKey::Type => "Type",
                            SortKey::Size => "Size",
                        };
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                sort_name,
                                if self.sort_asc { "ascending" } else { "descending" }
                            ))
                            .size(12.5)
                            .color(f.weak),
                        );
                    });
                });
            });

        // --------------------------------------------------- sidebar
        egui::SidePanel::left("fm_places")
            .resizable(false)
            .exact_width(250.0)
            .frame(
                egui::Frame::new()
                    .fill(f.sidebar)
                    .stroke(Stroke::new(1.0_f32, f.border))
                    .inner_margin(egui::Margin { left: 8, right: 8, top: 12, bottom: 10 }),
            )
            .show(ctx, |ui| {
                self.sidebar_ui(ui, &f);
            });

        // ----------------------------------------------- properties side
        if self.show_props {
            if let Some(sel) = self.selected.clone() {
                egui::SidePanel::right("fm_props")
                    .resizable(false)
                    .exact_width(284.0)
                    .frame(
                        egui::Frame::new()
                            .fill(f.sidebar)
                            .stroke(Stroke::new(1.0_f32, f.border))
                            .inner_margin(egui::Margin::same(16)),
                    )
                    .show(ctx, |ui| {
                        self.properties_ui(ui, &sel, &f);
                    });
            }
        }

        // ----------------------------------------------------- file list
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(f.bg).inner_margin(egui::Margin::same(0)))
            .show(ctx, |ui| {
                self.list_ui(ui, &f);
            });

        self.dialog_ui(ctx);
    }
}

impl FileManager {
    fn tab_label(path: &Path) -> String {
        if path == Path::new("/") {
            return "This PC".to_string();
        }
        if path == home_dir() {
            return "Home".to_string();
        }
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned())
    }

    fn tab_bar_ui(&mut self, ui: &mut egui::Ui, f: &chess_ui::Flat) {
        let n = self.tabs.len().max(1);
        let tab_w = ((ui.available_width() - 44.0) / n as f32).clamp(72.0, 228.0);
        let mut switch: Option<usize> = None;
        let mut close: Option<usize> = None;
        let mut new_tab = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for i in 0..self.tabs.len() {
                let active = i == self.active_tab;
                let path = if active { self.current.clone() } else { self.tabs[i].current.clone() };
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(tab_w, 36.0), egui::Sense::click());
                let p = ui.painter();
                if active {
                    p.rect_filled(rect, CornerRadius::same(8), f.selected);
                    // Blue underline segment, reference-style.
                    let u = Rect::from_min_max(
                        egui::pos2(rect.left() + 34.0, rect.bottom() - 3.0),
                        egui::pos2(rect.left() + 78.0, rect.bottom() - 0.5),
                    );
                    p.rect_filled(u, CornerRadius::same(1), f.accent);
                } else if resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(8), f.hover);
                }
                let icon_r = Rect::from_min_size(
                    egui::pos2(rect.left() + 12.0, rect.center().y - 7.0),
                    egui::vec2(18.0, 14.0),
                );
                chess_ui::draw_folder(p, icon_r);
                p.text(
                    egui::pos2(rect.left() + 38.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    Self::tab_label(&path),
                    FontId::new(13.5, FontFamily::Proportional),
                    if active { f.text } else { f.weak },
                );
                if self.tabs.len() > 1 {
                    let xr = Rect::from_center_size(
                        egui::pos2(rect.right() - 16.0, rect.center().y),
                        egui::vec2(11.0, 11.0),
                    );
                    chess_ui::draw_icon(p, xr, Icon::Close, f.faint, false);
                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            if pos.x > rect.right() - 30.0 {
                                close = Some(i);
                            } else {
                                switch = Some(i);
                            }
                        }
                    }
                } else if resp.clicked() {
                    switch = Some(i);
                }
                let _ = resp.on_hover_text(path.to_string_lossy().into_owned());
            }
            if icon_btn(ui, Icon::Plus, true, "New tab", f).clicked() {
                new_tab = true;
            }
        });
        if let Some(i) = close {
            self.close_tab(i);
        } else if let Some(i) = switch {
            if i != self.active_tab {
                self.switch_tab(i);
            }
        }
        if new_tab {
            self.new_tab();
        }
    }

    fn toolbar_ui(&mut self, ui: &mut egui::Ui, f: &chess_ui::Flat) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let can_back = self.hist_idx > 0;
            let can_fwd = self.hist_idx + 1 < self.history.len();
            let can_up = self.current.parent().is_some();
            let has_sel = self.selected.is_some();
            let has_clip = self.clipboard.is_some();
            if icon_btn(ui, Icon::Back, can_back, "Back (Alt+Left)", f).clicked() && can_back {
                self.go_back();
            }
            if icon_btn(ui, Icon::Forward, can_fwd, "Forward (Alt+Right)", f).clicked() && can_fwd {
                self.go_forward();
            }
            if icon_btn(ui, Icon::Up, can_up, "Up", f).clicked() && can_up {
                self.go_up();
            }
            if icon_btn(ui, Icon::Refresh, true, "Refresh (F5)", f).clicked() {
                self.reload();
                self.disks = load_disks();
            }
            ui.add_space(10.0);
            if icon_btn(ui, Icon::Cut, has_sel, "Cut (Ctrl+X)", f).clicked() && has_sel {
                self.do_copy(true);
            }
            if icon_btn(ui, Icon::Copy, has_sel, "Copy (Ctrl+C)", f).clicked() && has_sel {
                self.do_copy(false);
            }
            if icon_btn(ui, Icon::Paste, has_clip, "Paste (Ctrl+V)", f).clicked() && has_clip {
                self.do_paste();
            }
            if icon_btn(ui, Icon::Rename, has_sel, "Rename", f).clicked() && has_sel {
                if let Some(sel) = self.selected.clone() {
                    let name = sel
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.dialog = Some(Dialog::Rename(sel, name, false));
                }
            }
            if icon_btn(ui, Icon::Delete, has_sel, "Move to Trash (Delete)", f).clicked() && has_sel {
                self.do_delete();
            }
            ui.add_space(12.0);

            // Breadcrumb pill (or path entry after Ctrl+L / pill click).
            let right_reserve = if self.search_open { 310.0 } else { 118.0 };
            let pill_w = (ui.available_width() - right_reserve).max(180.0);
            self.breadcrumb_ui(ui, f, pill_w);

            ui.add_space(8.0);
            if self.search_open {
                let hint = format!("Search {}", Self::tab_label(&self.current));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(hint)
                        .desired_width(196.0),
                );
                if self.search_focus { resp.request_focus(); self.search_focus = false; }
                if icon_btn(ui, Icon::Close, true, "Close search", f).clicked() {
                    self.search.clear();
                    self.search_open = false;
                }
            } else if icon_btn(ui, Icon::Search, true, "Search this folder (Ctrl+F)", f).clicked() {
                self.search_open = true;
                self.search_focus = true;
            }
            let view_icon = if self.grid_view { Icon::List } else { Icon::Grid };
            let view_tip = if self.grid_view { "Details view" } else { "Grid view" };
            if icon_btn(ui, view_icon, true, view_tip, f).clicked() {
                self.grid_view = !self.grid_view;
            }
            // Overflow menu: everything that does not fit the icon row.
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(6), f.hover);
            }
            chess_ui::draw_icon(
                ui.painter(),
                Rect::from_center_size(rect.center(), egui::vec2(19.0, 19.0)),
                Icon::Dots,
                f.text,
                false,
            );
            let mut act_new_folder = false;
            let mut act_props = false;
            let mut act_empty_trash = false;
            let in_trash = self.current == home_dir().join(".local/share/Trash/files");
            resp.context_menu(|ui| {
                ui.set_min_width(210.0);
                if ui.button("New folder").clicked() {
                    act_new_folder = true;
                    ui.close_menu();
                }
                if ui
                    .add_enabled(has_sel, egui::Button::new("Properties"))
                    .clicked()
                {
                    act_props = true;
                    ui.close_menu();
                }
                if in_trash && ui.button("Empty Trash").clicked() {
                    act_empty_trash = true;
                    ui.close_menu();
                }
                ui.separator();
                ui.checkbox(&mut self.show_hidden, "Hidden files");
                ui.separator();
                if ui
                    .button(if self.dark { "Light mode" } else { "Dark mode" })
                    .clicked()
                {
                    self.dark = !self.dark;
                    chess_ui::save_dark(self.dark);
                    ui.close_menu();
                }
                ui.separator();
                ui.label(
                    RichText::new("Ctrl+F search · Ctrl+L path · F2 rename\nCtrl+Shift+N new folder · arrows move")
                        .size(12.0)
                        .color(f.weak),
                );
            });
            if act_new_folder {
                self.dialog = Some(Dialog::NewFolder("New Folder".into(), false));
            }
            if act_props {
                self.show_props = !self.show_props;
            }
            if act_empty_trash {
                self.dialog = Some(Dialog::EmptyTrash);
            }
        });
    }

    fn breadcrumb_ui(&mut self, ui: &mut egui::Ui, f: &chess_ui::Flat, width: f32) {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 36.0), egui::Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(8), if self.dark { Color32::from_rgb(27, 27, 27) } else { Color32::WHITE });
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0_f32, f.border), egui::StrokeKind::Inside);

        if self.editing_path {
            let inner = rect.shrink2(egui::vec2(12.0, 4.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            let id = egui::Id::new("fm_path_edit");
            let edit = child.add(
                egui::TextEdit::singleline(&mut self.path_input)
                    .id(id)
                    .frame(false)
                    .desired_width(inner.width()),
            );
            if self.path_focus {
                edit.request_focus();
                self.path_focus = false;
            }
            // Clicking outside the pill cancels path editing (previously
            // it stayed stuck until Enter/Escape).
            let clicked_outside = ui.input(|i| {
                i.pointer.any_click()
                    && i.pointer.interact_pos().map(|pos| !rect.contains(pos)).unwrap_or(false)
            });
            if clicked_outside {
                self.editing_path = false;
                return;
            }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if enter {
                let raw = self.path_input.trim().to_string();
                self.editing_path = false;
                let expanded = if let Some(rest) = raw.strip_prefix("~/") {
                    home_dir().join(rest)
                } else if raw == "~" {
                    home_dir()
                } else {
                    PathBuf::from(raw)
                };
                if expanded.is_dir() {
                    self.navigate(expanded);
                } else if expanded.exists() {
                    self.open_path(expanded);
                } else {
                    self.set_status(format!("No such path: {}", expanded.display()), true);
                }
            } else if esc {
                self.editing_path = false;
            }
            return;
        }

        // Segments: Home-relative when possible, else from root.
        let home = home_dir();
        let mut segments: Vec<(String, PathBuf)> = Vec::new();
        if self.current == home {
            segments.push(("Home".to_string(), home.clone()));
        } else if let Ok(rel) = self.current.strip_prefix(&home) {
            segments.push(("Home".to_string(), home.clone()));
            let mut acc = home.clone();
            for comp in rel.components() {
                acc.push(comp.as_os_str());
                segments.push((comp.as_os_str().to_string_lossy().into_owned(), acc.clone()));
            }
        } else {
            segments.push(("This PC".to_string(), PathBuf::from("/")));
            let mut acc = PathBuf::from("/");
            for comp in self.current.components().skip(1) {
                acc.push(comp.as_os_str());
                segments.push((comp.as_os_str().to_string_lossy().into_owned(), acc.clone()));
            }
        }

        // Deep paths: drop middle segments with an ellipsis instead of
        // truncating at the right edge (which hid the current folder).
        let font = FontId::new(13.5, FontFamily::Proportional);
        let seg_width = |label: &str, ui: &egui::Ui| {
            ui.painter().layout_no_wrap(label.to_string(), font.clone(), f.text).size().x + 24.0
        };
        let total: f32 = segments.iter().map(|(label, _)| seg_width(label, ui)).sum();
        if total > width - 60.0 && segments.len() > 3 {
            let first = segments.first().cloned().unwrap();
            let last_two: Vec<_> = segments.iter().rev().take(2).cloned().collect();
            segments = vec![first, ("…".to_string(), PathBuf::new())];
            segments.extend(last_two.into_iter().rev());
        }
        let icon_r = Rect::from_min_size(
            egui::pos2(rect.left() + 12.0, rect.center().y - 7.0),
            egui::vec2(18.0, 14.0),
        );
        chess_ui::draw_folder(p, icon_r);
        let mut x = rect.left() + 40.0;
        let mut goto: Option<PathBuf> = None;
        let n = segments.len();
        for (i, (label, target)) in segments.iter().enumerate() {
            let last = i + 1 == n;
            let galley = p.layout_no_wrap(
                label.clone(),
                font.clone(),
                if last { f.text } else { f.weak },
            );
            let w = galley.size().x;
            if x + w > rect.right() - 12.0 {
                break;
            }
            let seg_rect = Rect::from_min_max(
                egui::pos2(x - 5.0, rect.top() + 5.0),
                egui::pos2(x + w + 5.0, rect.bottom() - 5.0),
            );
            let seg_resp = ui.interact(seg_rect, egui::Id::new(("crumb", i)), egui::Sense::click());
            if seg_resp.hovered() && !last {
                ui.painter().rect_filled(seg_rect, CornerRadius::same(5), f.hover);
            }
            ui.painter().galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, f.text);
            if seg_resp.clicked() && !last && !target.as_os_str().is_empty() {
                goto = Some(target.clone());
            }
            x += w + 8.0;
            if !last {
                let chev = Rect::from_center_size(
                    egui::pos2(x + 3.0, rect.center().y),
                    egui::vec2(11.0, 11.0),
                );
                chess_ui::draw_icon(ui.painter(), chev, Icon::ChevronRight, f.faint, false);
                x += 16.0;
            }
        }
        if let Some(target) = goto {
            self.navigate(target);
        } else if resp.clicked() {
            // Clicking the empty pill edits the path (Ctrl+L does too).
            self.path_input = self.current.to_string_lossy().into_owned();
            self.editing_path = true;
            self.path_focus = true;
        }
    }

    fn sidebar_ui(&mut self, ui: &mut egui::Ui, f: &chess_ui::Flat) {
        ui.label(RichText::new("QUICK ACCESS").size(11.5).strong().color(f.weak));
        ui.add_space(6.0);
        let mut goto: Option<PathBuf> = None;
        let places = self.places.clone();
        for (label, path, icon) in &places {
            let selected = self.current == *path;
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::click());
            let p = ui.painter();
            if selected {
                p.rect_filled(rect, CornerRadius::same(6), f.selected);
                let bar = Rect::from_min_max(
                    egui::pos2(rect.left(), rect.top() + 8.0),
                    egui::pos2(rect.left() + 3.0, rect.bottom() - 8.0),
                );
                p.rect_filled(bar, CornerRadius::same(2), f.accent);
            } else if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(6), f.hover);
            }
            let ir = Rect::from_center_size(
                egui::pos2(rect.left() + 22.0, rect.center().y),
                egui::vec2(18.0, 18.0),
            );
            chess_ui::draw_icon(p, ir, *icon, if selected { f.text } else { f.weak }, false);
            p.text(
                egui::pos2(rect.left() + 44.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::new(14.0, FontFamily::Proportional),
                f.text,
            );
            if resp.clicked() {
                goto = Some(path.clone());
            }
            let _ = resp.on_hover_text(path.to_string_lossy().into_owned());
        }

        ui.add_space(16.0);
        // Disk usage blocks (real df numbers).
        let disks = self.disks.clone();
        let mut disk_goto: Option<PathBuf> = None;
        for disk in &disks {
            let active = self.current.starts_with(&disk.path)
                && disks
                    .iter()
                    .filter(|d| self.current.starts_with(&d.path))
                    .map(|d| d.path.as_os_str().len())
                    .max()
                    == Some(disk.path.as_os_str().len());
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 62.0), egui::Sense::click());
            let p = ui.painter();
            if active {
                p.rect_filled(rect, CornerRadius::same(8), f.selected);
                let bar = Rect::from_min_max(
                    egui::pos2(rect.left(), rect.top() + 10.0),
                    egui::pos2(rect.left() + 3.0, rect.bottom() - 10.0),
                );
                p.rect_filled(bar, CornerRadius::same(2), f.accent);
            } else if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(8), f.hover);
            }
            let ir = Rect::from_center_size(
                egui::pos2(rect.left() + 22.0, rect.top() + 19.0),
                egui::vec2(19.0, 19.0),
            );
            chess_ui::draw_icon(p, ir, Icon::Drive, f.weak, false);
            p.text(
                egui::pos2(rect.left() + 44.0, rect.top() + 19.0),
                Align2::LEFT_CENTER,
                &disk.label,
                FontId::new(13.5, FontFamily::Proportional),
                f.text,
            );
            let frac = if disk.total > 0 {
                ((disk.total - disk.free) as f32 / disk.total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let track = Rect::from_min_max(
                egui::pos2(rect.left() + 44.0, rect.top() + 32.0),
                egui::pos2(rect.right() - 14.0, rect.top() + 36.0),
            );
            p.rect_filled(track, CornerRadius::same(2), f.bar_track);
            let fill = Rect::from_min_max(
                track.min,
                egui::pos2(track.left() + track.width() * frac, track.bottom()),
            );
            p.rect_filled(fill, CornerRadius::same(2), f.accent);
            p.text(
                egui::pos2(rect.left() + 44.0, rect.top() + 48.0),
                Align2::LEFT_CENTER,
                format!(
                    "{} free of {}",
                    chess_ui::fmt_bytes(disk.free),
                    chess_ui::fmt_bytes(disk.total)
                ),
                FontId::new(12.0, FontFamily::Proportional),
                f.weak,
            );
            if resp.clicked() {
                disk_goto = Some(disk.path.clone());
            }
        }
        if let Some(path) = goto.or(disk_goto) {
            if path.is_dir() {
                self.navigate(path);
            } else {
                self.set_status(format!("Folder does not exist yet: {}", path.display()), true);
            }
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.label(
                RichText::new("Ctrl+L  path    F5  refresh\nDelete  trash    Enter  open")
                    .size(11.5)
                    .color(f.faint),
            );
        });
    }
}

impl FileManager {
    fn handle_keys(&mut self, ctx: &egui::Context) {
        let typing = ctx.memory(|m| m.focused().is_some());
        let (ctrl_l, f5, del, enter, copy, cut, paste, back, fwd) = ctx.input(|i| {
            (
                i.modifiers.ctrl && i.key_pressed(egui::Key::L),
                i.key_pressed(egui::Key::F5),
                i.key_pressed(egui::Key::Delete),
                i.key_pressed(egui::Key::Enter),
                // egui translates Ctrl+C/X/V into Copy/Cut/Paste events
                // and does not deliver Key::C/X/V — checking only the
                // keys meant the advertised shortcuts never fired.
                // Paste event only arrives when the system clipboard has
                // text, so keep the raw key as a fallback (one bool, so
                // both arriving in a frame still pastes exactly once).
                i.events.iter().any(|e| matches!(e, egui::Event::Copy))
                    || (i.modifiers.ctrl && i.key_pressed(egui::Key::C)),
                i.events.iter().any(|e| matches!(e, egui::Event::Cut))
                    || (i.modifiers.ctrl && i.key_pressed(egui::Key::X)),
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))
                    || (i.modifiers.ctrl && i.key_pressed(egui::Key::V)),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight),
            )
        });
        let (ctrl_t, ctrl_w) = ctx.input(|i| {
            (
                i.modifiers.ctrl && i.key_pressed(egui::Key::T),
                i.modifiers.ctrl && i.key_pressed(egui::Key::W),
            )
        });
        let (ctrl_f, f2, new_folder, up_key, down_key, backspace) = ctx.input(|i| (
            i.modifiers.ctrl && i.key_pressed(egui::Key::F),
            i.key_pressed(egui::Key::F2),
            i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::N),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Backspace),
        ));
        let (home_key, end_key, copy_path_key) = ctx.input(|i| (
            i.key_pressed(egui::Key::Home),
            i.key_pressed(egui::Key::End),
            // egui turns Ctrl+Shift+C into a Copy event too (no Key::C),
            // so accept either shape as long as Shift is held.
            i.modifiers.shift && (i.events.iter().any(|e| matches!(e, egui::Event::Copy))
                || (i.modifiers.ctrl && i.key_pressed(egui::Key::C))),
        ));
        // A modal dialog owns the keyboard.
        if self.dialog.is_some() {
            return;
        }
        if ctrl_f && !self.editing_path { self.search_open = true; self.search_focus = true; }
        if ctrl_t && !typing {
            self.new_tab();
        }
        if ctrl_w && !typing {
            let i = self.active_tab;
            self.close_tab(i);
        }
        if ctrl_l && !self.editing_path {
            self.path_input = self.current.to_string_lossy().into_owned();
            self.editing_path = true;
            self.path_focus = true;
        }
        if f5 && !typing {
            self.reload();
            self.set_status("Refreshed", false);
        }
        // Alt+arrows are word-jump while typing in search/path.
        if back && !typing {
            self.go_back();
        }
        if fwd && !typing {
            self.go_forward();
        }
        // The rest must not fire while typing in search / path entry.
        if typing {
            return;
        }
        if f2 {
            if let Some(sel) = self.selected.clone() {
                let name = sel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.dialog = Some(Dialog::Rename(sel, name, false));
            }
        } else if new_folder {
            self.dialog = Some(Dialog::NewFolder("New Folder".into(), false));
        } else if backspace {
            self.go_up();
        } else if up_key || down_key {
            let idx = self.visible_indices();
            if !idx.is_empty() {
                let pos = self.selected.as_ref().and_then(|sel| idx.iter().position(|&i| &self.entries[i].path == sel));
                let next = match (pos, down_key) {
                    (None, true) => 0,
                    (None, false) => idx.len() - 1,
                    (Some(p), true) => (p + 1).min(idx.len() - 1),
                    (Some(p), false) => p.saturating_sub(1),
                };
                self.selected = Some(self.entries[idx[next]].path.clone());
                self.props_stats = None;
            }
        } else if copy_path_key {
            if let Some(sel) = self.selected.clone() {
                ctx.copy_text(sel.to_string_lossy().into_owned());
                self.set_status("Path copied", false);
            }
        } else if home_key || end_key {
            let idx = self.visible_indices();
            if let Some(&i) = if home_key { idx.first() } else { idx.last() } {
                self.selected = Some(self.entries[i].path.clone());
                self.props_stats = None;
            }
        } else if del {
            self.do_delete();
        } else if enter {
            if let Some(sel) = self.selected.clone() {
                self.open_path(sel);
            }
        } else if copy {
            self.do_copy(false);
        } else if cut {
            self.do_copy(true);
        } else if paste {
            self.do_paste();
        }
    }

    fn list_ui(&mut self, ui: &mut egui::Ui, f: &chess_ui::Flat) {
        let indices = self.visible_indices();
        if indices.is_empty() {
            ui.add_space(120.0);
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(54.0, 42.0), egui::Sense::hover());
                chess_ui::draw_folder(ui.painter(), rect);
                ui.add_space(10.0);
                ui.label(RichText::new("This folder is empty.").size(15.0).color(f.weak));
                if !self.search.is_empty() {
                    ui.label(RichText::new("No items match the search.").size(13.0).color(f.faint));
                }
            });
            return;
        }
        if self.grid_view {
            self.grid_ui(ui, f, &indices);
            return;
        }

        // Column geometry: Name | Date modified | Type | Size.
        let total_w = ui.available_width();
        let size_w = 96.0;
        let type_w = 152.0;
        let date_w = 196.0;
        let name_w = (total_w - size_w - type_w - date_w).max(220.0);
        let cols: [(SortKey, &str, f32, bool); 4] = [
            (SortKey::Name, "Name", name_w, false),
            (SortKey::Date, "Date modified", date_w, false),
            (SortKey::Type, "Type", type_w, false),
            (SortKey::Size, "Size", size_w, true),
        ];

        // Header row.
        let mut header_act: Option<SortKey> = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (key, label, w, right) in cols {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 36.0), egui::Sense::click());
                let sorted = self.sort == key;
                let p = ui.painter();
                if resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(4), f.hover);
                }
                let color = if sorted { f.text } else { f.weak };
                let font = FontId::new(13.0, FontFamily::Proportional);
                let text_w = p.layout_no_wrap(label.to_string(), font.clone(), color).size().x;
                let tx = if right {
                    rect.right() - 18.0 - text_w
                } else if key == SortKey::Name {
                    rect.left() + 16.0
                } else {
                    rect.left() + 8.0
                };
                p.text(egui::pos2(tx, rect.center().y), Align2::LEFT_CENTER, label, font, color);
                if sorted {
                    // Small filled triangle: down = descending, up = ascending.
                    let cx = tx + text_w + 11.0;
                    let cy = rect.center().y;
                    let tri = if self.sort_asc {
                        vec![
                            egui::pos2(cx - 4.0, cy + 2.5),
                            egui::pos2(cx + 4.0, cy + 2.5),
                            egui::pos2(cx, cy - 3.0),
                        ]
                    } else {
                        vec![
                            egui::pos2(cx - 4.0, cy - 2.5),
                            egui::pos2(cx + 4.0, cy - 2.5),
                            egui::pos2(cx, cy + 3.0),
                        ]
                    };
                    p.add(egui::Shape::convex_polygon(tri, f.text, Stroke::NONE));
                }
                if resp.clicked() {
                    header_act = Some(key);
                }
            }
        });
        if let Some(key) = header_act {
            if self.sort == key {
                self.sort_asc = !self.sort_asc;
            } else {
                self.sort = key;
                self.sort_asc = key != SortKey::Date;
            }
        }

        enum Act {
            Select(PathBuf),
            Open(PathBuf),
            Copy(PathBuf),
            Cut(PathBuf),
            Rename(PathBuf),
            Delete(PathBuf),
            Props(PathBuf),
        }
        let mut act: Option<Act> = None;
        let cut_path = match &self.clipboard {
            Some((p, true)) => Some(p.clone()),
            _ => None,
        };
        // No per-frame clone of every entry; rows are virtualized so a
        // 10k-file folder only draws the visible ~20 rows.
        let entries = &self.entries;
        let selected = self.selected.clone();
        let tz = self.tz_offset;
        let dark = self.dark;
        let area = ui.available_rect_before_wrap();
        let mut sx = area.left();
        for (_, _, w, _) in cols.iter().take(3) {
            sx += w;
            ui.painter().line_segment(
                [egui::pos2(sx, area.top()), egui::pos2(sx, area.bottom())],
                Stroke::new(1.0_f32, f.border),
            );
        }
        let scroll = egui::ScrollArea::vertical()
            .id_salt("fm_list")
            .auto_shrink([false, false])
            .show_rows(ui, 38.0, indices.len(), |ui, range| {
                for &ei in &indices[range] {
                    let e = &entries[ei];
                    let is_sel = selected.as_ref() == Some(&e.path);
                    let dim = cut_path.as_ref() == Some(&e.path);
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(total_w, 38.0),
                        egui::Sense::click(),
                    );
                    let p = ui.painter();
                    let inset = rect.shrink2(egui::vec2(4.0, 1.5));
                    if is_sel {
                        p.rect_filled(inset, CornerRadius::same(5), f.selected);
                    } else if resp.hovered() {
                        p.rect_filled(inset, CornerRadius::same(5), f.hover);
                    }
                    let name_color = if dim { f.faint } else { f.text };
                    if e.is_dir {
                        let ir = Rect::from_min_size(
                            egui::pos2(rect.left() + 16.0, rect.center().y - 8.0),
                            egui::vec2(22.0, 17.0),
                        );
                        chess_ui::draw_folder(p, ir);
                    } else {
                        let ir = Rect::from_min_size(
                            egui::pos2(rect.left() + 18.0, rect.center().y - 11.0),
                            egui::vec2(18.0, 22.0),
                        );
                        let ext = e
                            .path
                            .extension()
                            .map(|x| x.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        chess_ui::draw_file(p, ir, &ext, dark);
                    }
                    let name_font = FontId::new(14.0, FontFamily::Proportional);
                    // Truncate long names to the column.
                    let max_name_w = name_w - 58.0;
                    let mut name = e.name.clone();
                    while p.layout_no_wrap(name.clone(), name_font.clone(), name_color).size().x
                        > max_name_w
                        && name.chars().count() > 4
                    {
                        name = name.chars().take(name.chars().count() - 2).collect();
                        name.push('…');
                        if name.ends_with("……") {
                            name = name.trim_end_matches('…').to_string() + "…";
                            break;
                        }
                    }
                    p.text(
                        egui::pos2(rect.left() + 48.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        &name,
                        name_font,
                        name_color,
                    );
                    let cell_font = FontId::new(13.5, FontFamily::Proportional);
                    let date_x = rect.left() + name_w + 8.0;
                    p.text(
                        egui::pos2(date_x, rect.center().y),
                        Align2::LEFT_CENTER,
                        fmt_date_relative(e.modified, tz),
                        cell_font.clone(),
                        f.weak,
                    );
                    let type_x = rect.left() + name_w + date_w + 8.0;
                    p.text(
                        egui::pos2(type_x, rect.center().y),
                        Align2::LEFT_CENTER,
                        &e.kind,
                        cell_font.clone(),
                        f.weak,
                    );
                    if !e.is_dir {
                        p.text(
                            egui::pos2(rect.right() - 18.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            chess_ui::fmt_bytes(e.size),
                            cell_font,
                            f.weak,
                        );
                    }
                    if resp.double_clicked() {
                        act = Some(Act::Open(e.path.clone()));
                    } else if resp.clicked() {
                        act = Some(Act::Select(e.path.clone()));
                    }
                    let menu_path = e.path.clone();
                    resp.context_menu(|ui| {
                        ui.set_min_width(190.0);
                        if ui.button("Open").clicked() {
                            act = Some(Act::Open(menu_path.clone()));
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Cut").clicked() {
                            act = Some(Act::Cut(menu_path.clone()));
                            ui.close_menu();
                        }
                        if ui.button("Copy").clicked() {
                            act = Some(Act::Copy(menu_path.clone()));
                            ui.close_menu();
                        }
                        if ui.button("Rename").clicked() {
                            act = Some(Act::Rename(menu_path.clone()));
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Properties").clicked() {
                            act = Some(Act::Props(menu_path.clone()));
                            ui.close_menu();
                        }
                        if ui
                            .button(RichText::new("Move to Trash").color(Color32::from_rgb(255, 130, 130)))
                            .clicked()
                        {
                            act = Some(Act::Delete(menu_path.clone()));
                            ui.close_menu();
                        }
                    });
                }
            });
        let _ = scroll;

        match act {
            Some(Act::Select(p)) => {
                self.selected = Some(p);
                self.props_stats = None;
            }
            Some(Act::Open(p)) => {
                self.selected = Some(p.clone());
                self.open_path(p);
            }
            Some(Act::Copy(p)) => {
                self.selected = Some(p);
                self.do_copy(false);
            }
            Some(Act::Cut(p)) => {
                self.selected = Some(p);
                self.do_copy(true);
            }
            Some(Act::Rename(p)) => {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.selected = Some(p.clone());
                self.dialog = Some(Dialog::Rename(p, name, false));
            }
            Some(Act::Delete(p)) => {
                self.selected = Some(p);
                self.do_delete();
            }
            Some(Act::Props(p)) => {
                self.selected = Some(p);
                self.show_props = true;
                self.props_stats = None;
            }
            None => {}
        }
    }

    fn grid_ui(&mut self, ui: &mut egui::Ui, f: &chess_ui::Flat, indices: &[usize]) {
        // Virtualized by row: a 10k-file folder previously allocated and
        // laid out every cell on every frame.
        let cols = ((ui.available_width() - 16.0) / 122.0).floor().max(1.0) as usize;
        let rows = (indices.len() + cols - 1) / cols;
        let entries = &self.entries;
        let selected = self.selected.clone();
        let dark = self.dark;
        let mut act: Option<(PathBuf, bool)> = None; // (path, open)
        egui::ScrollArea::vertical()
            .id_salt("fm_grid")
            .auto_shrink([false, false])
            .show_rows(ui, 110.0, rows, |ui, range| {
                for row in range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        ui.add_space(8.0);
                        for &ei in &indices[row * cols..((row + 1) * cols).min(indices.len())] {
                            let e = &entries[ei];
                        let is_sel = selected.as_ref() == Some(&e.path);
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(116.0, 104.0), egui::Sense::click());
                        let p = ui.painter();
                        if is_sel {
                            p.rect_filled(rect, CornerRadius::same(8), f.selected);
                        } else if resp.hovered() {
                            p.rect_filled(rect, CornerRadius::same(8), f.hover);
                        }
                        if e.is_dir {
                            let ir = Rect::from_center_size(
                                egui::pos2(rect.center().x, rect.top() + 36.0),
                                egui::vec2(56.0, 43.0),
                            );
                            chess_ui::draw_folder(p, ir);
                        } else {
                            let ir = Rect::from_center_size(
                                egui::pos2(rect.center().x, rect.top() + 36.0),
                                egui::vec2(42.0, 54.0),
                            );
                            let ext = e
                                .path
                                .extension()
                                .map(|x| x.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            chess_ui::draw_file(p, ir, &ext, dark);
                        }
                        // Centred name, up to two lines.
                        let font = FontId::new(12.5, FontFamily::Proportional);
                        let galley = p.layout(
                            e.name.clone(),
                            font,
                            f.text,
                            104.0,
                        );
                        let gy = (rect.top() + 68.0).min(rect.bottom() - galley.size().y - 4.0);
                        p.galley(
                            egui::pos2(rect.center().x - galley.size().x / 2.0, gy),
                            galley,
                            f.text,
                        );
                            if resp.double_clicked() {
                                act = Some((e.path.clone(), true));
                            } else if resp.clicked() {
                                act = Some((e.path.clone(), false));
                            }
                        }
                    });
                }
            });
        if let Some((path, open)) = act {
            self.selected = Some(path.clone());
            self.props_stats = None;
            if open {
                self.open_path(path);
            }
        }
    }

    fn properties_ui(&mut self, ui: &mut egui::Ui, sel: &Path, f: &chess_ui::Flat) {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Properties").strong().size(16.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_btn(ui, Icon::Close, true, "Close properties", f).clicked() {
                    self.show_props = false;
                }
            });
        });
        ui.separator();
        let name = sel
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| sel.to_string_lossy().into_owned());
        ui.label(RichText::new(&name).strong().size(15.0));
        ui.label(RichText::new(sel.to_string_lossy().into_owned()).small().weak());
        ui.add_space(6.0);

        let link_md = std::fs::symlink_metadata(sel).ok();
        let md = std::fs::metadata(sel).ok();
        let is_dir = md.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let is_link = link_md
            .as_ref()
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);

        egui::Grid::new("fm_props_grid")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Type").weak());
                ui.label(kind_of(sel, is_dir, is_link));
                ui.end_row();
                if is_link {
                    if let Ok(target) = std::fs::read_link(sel) {
                        ui.label(RichText::new("Links to").weak());
                        ui.label(target.to_string_lossy().into_owned());
                        ui.end_row();
                    }
                }
                ui.label(RichText::new("Size").weak());
                if is_dir {
                    match &self.props_stats {
                        Some((p, size, count, errors)) if p == sel => {
                            ui.label(format!(
                                "{} ({} items inside{})",
                                chess_ui::fmt_bytes(*size),
                                count,
                                if *errors > 0 {
                                    format!(", {} unreadable — size is a lower bound", errors)
                                } else {
                                    String::new()
                                }
                            ));
                        }
                        _ => {
                            ui.label("Not calculated");
                        }
                    }
                } else {
                    let size = md.as_ref().map(|m| m.len()).unwrap_or(0);
                    ui.label(format!("{} ({} bytes)", chess_ui::fmt_bytes(size), size));
                }
                ui.end_row();
                ui.label(RichText::new("Modified").weak());
                ui.label(fmt_time(
                    md.as_ref().and_then(|m| m.modified().ok()),
                    self.tz_offset,
                ));
                ui.end_row();
                ui.label(RichText::new("Created").weak());
                ui.label(fmt_time(
                    md.as_ref().and_then(|m| m.created().ok()),
                    self.tz_offset,
                ));
                ui.end_row();
                if let Some(m) = &md {
                    ui.label(RichText::new("Permissions").weak());
                    ui.label(format!(
                        "{:o}{}",
                        m.permissions().mode() & 0o7777,
                        if m.permissions().readonly() { " (read-only)" } else { "" }
                    ));
                    ui.end_row();
                    ui.label(RichText::new("Owner").weak());
                    let uid = m.uid();
                    let owner = std::fs::read_to_string("/etc/passwd")
                        .ok()
                        .and_then(|text| {
                            text.lines().find_map(|line| {
                                let f: Vec<&str> = line.split(':').collect();
                                if f.len() >= 3 && f[2].parse::<u32>().ok() == Some(uid) {
                                    Some(f[0].to_string())
                                } else {
                                    None
                                }
                            })
                        })
                        .map(|name| format!("{} ({})", name, uid))
                        .unwrap_or_else(|| uid.to_string());
                    ui.label(owner);
                    ui.end_row();
                }
            });

        ui.add_space(8.0);
        if is_dir {
            let stale = !matches!(&self.props_stats, Some((p, _, _, _)) if p == sel);
            if ui
                .button(if stale { "Calculate folder size" } else { "Recalculate size" })
                .clicked()
            {
                let (size, count, errors) = dir_stats(sel);
                self.props_stats = Some((sel.to_path_buf(), size, count, errors));
            }
        }
        if !is_dir {
            if !matches!(&self.props_preview, Some((p, _)) if p == sel) {
                self.props_preview = Some((sel.to_path_buf(), file_preview(sel)));
            }
            if let Some((_, Some(preview))) = &self.props_preview {
                ui.add_space(8.0);
                ui.label(RichText::new("Preview").weak());
                egui::Frame::new()
                    .fill(f.card)
                    .stroke(egui::Stroke::new(1.0_f32, f.border))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(preview.clone())
                                .monospace()
                                .size(12.0)
                                .color(f.text),
                        );
                    });
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Open").clicked() {
                self.open_path(sel.to_path_buf());
            }
            if ui.button("Copy path").clicked() {
                self.pending_clipboard_text = Some(sel.to_string_lossy().into_owned());
                self.status = "Path copied.".into();
                self.status_err = false;
            }
        });
    }

    fn dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.dialog.take() else { return };
        let mut keep = true;
        let mut action: Option<Result<String, String>> = None;
        let title = match &dlg {
            Dialog::NewFolder(_, _) => "New Folder",
            Dialog::Rename(_, _, _) => "Rename",
            Dialog::ConfirmDelete(_, _) => "Delete permanently?",
            Dialog::EmptyTrash => "Empty Trash?",
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                match &mut dlg {
                    Dialog::NewFolder(name, focused) => {
                        ui.label("Folder name:");
                        let resp = ui.add(
                            egui::TextEdit::singleline(name).desired_width(320.0),
                        );
                        if !*focused {
                            resp.request_focus();
                            *focused = true;
                        }
                        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.horizontal(|ui| {
                            if ui.button("Create").clicked() || enter {
                                action = Some(match valid_name(name) {
                                    Ok(n) => {
                                        let dst = self.current.join(&n);
                                        if std::fs::symlink_metadata(&dst).is_ok() {
                                            Err(format!("\"{}\" already exists", n))
                                        } else {
                                            std::fs::create_dir(&dst)
                                                .map(|_| format!("Created folder \"{}\"", n))
                                                .map_err(|e| e.to_string())
                                        }
                                    }
                                    Err(e) => Err(e),
                                });
                                keep = false;
                            }
                            if ui.button("Cancel").clicked() {
                                keep = false;
                            }
                        });
                    }
                    Dialog::Rename(path, name, focused) => {
                        ui.label(format!("Rename \"{}\" to:", path.display()));
                        let resp = ui.add(
                            egui::TextEdit::singleline(name).desired_width(320.0),
                        );
                        if !*focused {
                            resp.request_focus();
                            *focused = true;
                        }
                        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.horizontal(|ui| {
                            if ui.button("Rename").clicked() || enter {
                                action = Some(match valid_name(name) {
                                    Ok(n) => {
                                        let parent = path
                                            .parent()
                                            .map(|p| p.to_path_buf())
                                            .unwrap_or_else(|| PathBuf::from("/"));
                                        let dst = parent.join(&n);
                                        if dst == *path {
                                            Ok("Name unchanged".into())
                                        } else if std::fs::symlink_metadata(&dst).is_ok() {
                                            Err(format!("\"{}\" already exists", n))
                                        } else {
                                            std::fs::rename(path, &dst)
                                                .map(|_| format!("Renamed to \"{}\"", n))
                                                .map_err(|e| e.to_string())
                                        }
                                    }
                                    Err(e) => Err(e),
                                });
                                keep = false;
                            }
                            if ui.button("Cancel").clicked() {
                                keep = false;
                            }
                        });
                    }
                    Dialog::EmptyTrash => {
                        ui.label("Permanently delete everything in the Trash?\nThis cannot be undone.");
                        ui.horizontal(|ui| {
                            if ui
                                .button(RichText::new("Empty Trash").color(Color32::from_rgb(255, 120, 120)))
                                .clicked()
                            {
                                action = Some((|| -> Result<String, String> {
                                    let trash = home_dir().join(".local/share/Trash");
                                    let mut removed = 0usize;
                                    for sub in ["files", "info"] {
                                        let dir = trash.join(sub);
                                        if let Ok(rd) = std::fs::read_dir(&dir) {
                                            for entry in rd.flatten() {
                                                delete_path(&entry.path())?;
                                                removed += 1;
                                            }
                                        }
                                    }
                                    Ok(format!("Trash emptied ({} item(s) removed)", removed))
                                })());
                                keep = false;
                            }
                            if ui.button("Cancel").clicked() {
                                keep = false;
                            }
                        });
                    }
                    Dialog::ConfirmDelete(path, why) => {
                        ui.label(format!(
                            "Trash is unavailable ({}).\n\nPermanently delete {}?\nThis cannot be undone.",
                            why,
                            path.display()
                        ));
                        ui.horizontal(|ui| {
                            if ui
                                .button(RichText::new("Delete permanently").color(Color32::from_rgb(255, 120, 120)))
                                .clicked()
                            {
                                action = Some(
                                    delete_path(path)
                                        .map(|_| format!("Deleted {}", path.display())),
                                );
                                keep = false;
                            }
                            if ui.button("Cancel").clicked() {
                                keep = false;
                            }
                        });
                    }
                }
            });
        if keep {
            self.dialog = Some(dlg);
        }
        if let Some(result) = action {
            match result {
                Ok(msg) => self.set_status(msg, false),
                Err(e) => self.set_status(e, true),
            }
            self.reload();
        }
    }
}

// ---------------------------------------------------------------- selftest

fn selftest() -> Result<(), String> {
    let base = std::env::temp_dir().join(format!(
        "chess-file-manager-selftest-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let run = (|| -> Result<(), String> {
        let src_dir = base.join("src");
        let dst_dir = base.join("dst");
        std::fs::create_dir_all(src_dir.join("sub")).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&dst_dir).map_err(|e| e.to_string())?;
        std::fs::write(src_dir.join("hello.txt"), b"chess os").map_err(|e| e.to_string())?;
        std::fs::write(src_dir.join("sub").join("nested.txt"), b"nested")
            .map_err(|e| e.to_string())?;

        // Copy a file and a whole folder.
        copy_path(&src_dir.join("hello.txt"), &dst_dir.join("hello.txt"))?;
        if std::fs::read(dst_dir.join("hello.txt")).map_err(|e| e.to_string())? != b"chess os" {
            return Err("copied file content mismatch".into());
        }
        copy_path(&src_dir, &dst_dir.join("src-copy"))?;
        if !dst_dir.join("src-copy").join("sub").join("nested.txt").is_file() {
            return Err("recursive copy missing nested file".into());
        }
        // Unique destination naming.
        let uniq = unique_dest(&dst_dir, &src_dir.join("hello.txt"));
        if uniq.file_name().map(|n| n.to_string_lossy().into_owned())
            != Some("hello (copy).txt".to_string())
        {
            return Err(format!("unique_dest wrong: {}", uniq.display()));
        }
        // Rename.
        let renamed = dst_dir.join("renamed.txt");
        std::fs::rename(dst_dir.join("hello.txt"), &renamed).map_err(|e| e.to_string())?;
        if !renamed.is_file() {
            return Err("rename failed".into());
        }
        // Move (cut/paste path).
        let moved = base.join("moved.txt");
        move_path(&renamed, &moved)?;
        if renamed.exists() || !moved.is_file() {
            return Err("move failed".into());
        }
        // Folder stats + delete.
        let (size, count, errors) = dir_stats(&src_dir);
        if size == 0 || count != 3 || errors != 0 {
            return Err(format!("dir_stats wrong: size={} count={} errors={}", size, count, errors));
        }
        // Details preview: text lines + image header dimensions.
        std::fs::write(src_dir.join("notes.txt"), b"line one\nline two\n")
            .map_err(|e| e.to_string())?;
        let prev = file_preview(&src_dir.join("notes.txt")).unwrap_or_default();
        if !prev.contains("line one") || !prev.contains("line two") {
            return Err(format!("text preview wrong: {:?}", prev));
        }
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&[0, 0, 0, 13]);
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&1920u32.to_be_bytes());
        png.extend_from_slice(&1080u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        if image_dimensions(&png) != Some((1920, 1080, "PNG")) {
            return Err("PNG dimensions wrong".into());
        }
        if image_dimensions(b"not an image at all........").is_some() {
            return Err("non-image reported as image".into());
        }
        if valid_name("a/b").is_ok() || valid_name("").is_ok() || valid_name("ok name").is_err() {
            return Err("valid_name wrong".into());
        }
        delete_path(&dst_dir.join("src-copy"))?;
        if dst_dir.join("src-copy").exists() {
            return Err("delete failed".into());
        }
        if natural_cmp("file2.txt", "file10.txt") != Ordering::Less { return Err("natural_cmp wrong".into()); }
        // Time formatting sanity.
        if fmt_time(Some(UNIX_EPOCH), 0) != "1970-01-01 00:00" {
            return Err("fmt_time epoch mismatch".into());
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&base);
    run
}

fn main() {
    let cli = chess_ui::parse_cli(
        "chess-file-manager",
        env!("CARGO_PKG_VERSION"),
        "Usage: chess-file-manager [FOLDER|FILE]\n  --selftest  run built-in checks",
    );
    if cli.selftest {
        match selftest() {
            Ok(()) => {
                println!("PASS");
            }
            Err(e) => {
                eprintln!("FAIL: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(e) = chess_ui::run_app(
        "File Manager",
        [1200.0, 760.0],
        FileManager::new(cli.positional.into_iter().next()),
    ) {
        eprintln!("File Manager: {}", e);
        std::process::exit(1);
    }
}
