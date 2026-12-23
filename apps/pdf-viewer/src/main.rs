//! Elogos OS PDF Viewer.
//! Rendering is delegated to poppler-utils (`pdfinfo`, `pdftoppm`,
//! `pdftotext`); pages are rendered to PNG at the chosen DPI and shown as
//! an egui texture. Missing tools are reported, not hidden.

use chess_ui::{apply_theme, flat_header, run_app, run_cmd, safe_path_arg, Icon, Shot, ACCENT};
use std::path::PathBuf;

fn tool_available(cmd: &str) -> bool {
    run_cmd("which", &[cmd]).map(|s| !s.trim().is_empty()).unwrap_or(false)
}

#[derive(Default)]
struct DocInfo {
    pages: u32,
    fields: Vec<(String, String)>,
}

fn pdf_info(path: &PathBuf) -> Result<DocInfo, String> {
    let p = safe_path_arg(&path.to_string_lossy());
    // Checked: pdfinfo on a corrupt/encrypted file can print fields to
    // stdout and still exit non-zero; that is not a successful read.
    let out = chess_ui::run_cmd_checked("pdfinfo", &[&p])?;
    let mut info = DocInfo::default();
    for line in out.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let (k, v) = (k.trim().to_string(), v.trim().to_string());
            if k == "Pages" {
                info.pages = v.parse::<u32>().unwrap_or(0);
            }
            if !v.is_empty() {
                info.fields.push((k, v));
            }
        }
    }
    if info.pages == 0 {
        return Err("pdfinfo did not report a page count (corrupt or encrypted PDF?)".to_string());
    }
    Ok(info)
}

/// Render one page to a PNG in the temp dir; returns the PNG path.
fn render_page_png(path: &PathBuf, page: u32, dpi: f32) -> Result<PathBuf, String> {
    // Unique private directory per render. The old predictable
    // /tmp/chess-pdf-<pid>-p<page>.png could be pre-planted as a symlink
    // so pdftoppm overwrote an arbitrary file.
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("chess-pdf-{}-{}-{}", std::process::id(), n, nanos));
    std::fs::create_dir(&dir).map_err(|e| format!("cannot create temp dir: {e}"))?;
    let prefix = dir.join(format!("p{}", page));
    let prefix_s = prefix.to_string_lossy().to_string();
    let p = safe_path_arg(&path.to_string_lossy());
    let dpi_s = format!("{}", dpi.round() as i32);
    let page_s = page.to_string();
    // -singlefile: output is exactly <prefix>.png (no -01 suffix).
    let out = std::process::Command::new("pdftoppm")
        .args(["-png", "-r", &dpi_s, "-f", &page_s, "-l", &page_s, "-singlefile", &p, &prefix_s])
        .output()
        .map_err(|e| format!("pdftoppm: {e} (is poppler-utils installed?)"))?;
    let png = PathBuf::from(format!("{prefix_s}.png"));
    if out.status.success() && png.exists() {
        Ok(png)
    } else {
        let _ = std::fs::remove_dir_all(&dir);
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("pdftoppm failed for page {page}")
        } else {
            format!("pdftoppm: {err}")
        })
    }
}

fn load_texture(ctx: &egui::Context, png: &PathBuf) -> Result<(egui::TextureHandle, [usize; 2]), String> {
    let img = image::open(png).map_err(|e| format!("cannot decode rendered page: {e}"))?.to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    // A huge-format page at 300 dpi can be >100 Mpx: uploading that as a
    // texture can OOM a 4 GB laptop. Ask for a lower DPI instead.
    if (w as u64).saturating_mul(h as u64) > 48_000_000 {
        return Err(format!(
            "Rendered page is {}x{} px — too large to display safely. Lower the zoom DPI and retry.",
            w, h
        ));
    }
    let color = egui::ColorImage::from_rgba_unmultiplied([w, h], img.as_raw());
    let tex = ctx.load_texture("pdf-page", color, egui::TextureOptions::LINEAR);
    Ok((tex, [w, h]))
}

/// Full text split by page (pdftotext separates pages with form feeds).
fn extract_text(path: &PathBuf) -> Result<Vec<String>, String> {
    let p = safe_path_arg(&path.to_string_lossy());
    let out = std::process::Command::new("pdftotext")
        .args(["-layout", &p, "-"])
        .output()
        .map_err(|e| format!("pdftotext: {e} (is poppler-utils installed?)"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "pdftotext failed".to_string() } else { err });
    }
    Ok(String::from_utf8_lossy(&out.stdout).split('\u{000c}').map(|s| s.to_string()).collect())
}

struct App {
    dark: bool,
    shot: Shot,
    path_input: String,
    path: Option<PathBuf>,
    info: DocInfo,
    page: u32, // 1-based
    page_input: String,
    dpi: f32,
    fit_width: bool,
    texture: Option<egui::TextureHandle>,
    tex_size: [usize; 2],
    rendered: Option<(PathBuf, u32, i32)>, // (path, page, dpi) currently in texture
    render_error: Option<String>,
    search_input: String,
    search_results: Vec<(u32, String)>,
    search_note: String,
    show_info: bool,
    fit_page: bool,
    text_cache: Option<(PathBuf, Vec<String>)>,
    status: String,
    tools: Vec<(&'static str, bool)>,
}

impl App {
    fn new(arg: Option<String>) -> Self {
        let mut app = App {
            dark: chess_ui::load_dark(),
            shot: Shot::new(),
            path_input: String::new(),
            path: None,
            info: DocInfo::default(),
            page: 1,
            page_input: "1".to_string(),
            dpi: 130.0,
            fit_width: true,
            texture: None,
            tex_size: [0, 0],
            rendered: None,
            render_error: None,
            search_input: String::new(),
            search_results: Vec::new(),
            search_note: String::new(),
            show_info: false,
            fit_page: false,
            text_cache: None,
            status: "Open a PDF by typing its path (or pass it as an argument).".to_string(),
            tools: ["pdfinfo", "pdftoppm", "pdftotext"].iter().map(|t| (*t, tool_available(t))).collect(),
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
            self.path = None;
            return;
        }
        if !path.is_file() {
            self.status = format!("Not a file: {}", path.display());
            self.path = None;
            return;
        }
        match pdf_info(&path) {
            Ok(info) => {
                self.status = format!(
                    "{} — {} page{}",
                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                    info.pages,
                    if info.pages == 1 { "" } else { "s" }
                );
                self.info = info;
                self.path = Some(path);
                self.page = 1;
                self.page_input = "1".to_string();
                self.rendered = None;
                self.texture = None;
                self.search_results.clear();
                self.search_note.clear();
                self.text_cache = None;
            }
            Err(e) => {
                // pdfinfo missing/failing does not have to block viewing:
                // still try to render page 1 with pdftoppm.
                if tool_available("pdftoppm") {
                    self.status = format!("{e} — trying to render anyway (page count unknown).");
                    self.info = DocInfo::default();
                    self.path = Some(path);
                    self.page = 1;
                    self.page_input = "1".to_string();
                    self.rendered = None;
                    self.texture = None;
                } else {
                    self.status = format!("{e} — install poppler-utils (pdfinfo/pdftoppm) to view PDFs.");
                    self.path = None;
                }
            }
        }
    }

    fn goto_page(&mut self, page: u32) {
        let max = if self.info.pages > 0 { self.info.pages } else { u32::MAX };
        self.page = page.clamp(1, max);
        self.page_input = self.page.to_string();
    }

    fn ensure_rendered(&mut self, ctx: &egui::Context) {
        let Some(path) = self.path.clone() else { return };
        let key = (path.clone(), self.page, self.dpi.round() as i32);
        if self.rendered.as_ref() == Some(&key) {
            return;
        }
        // While the zoom slider is being dragged, keep showing the current
        // render instead of re-running pdftoppm for every intermediate DPI.
        if let Some((rpath, rpage, _)) = &self.rendered {
            if *rpath == path && *rpage == self.page && ctx.input(|i| i.pointer.any_down()) {
                return;
            }
        }
        match render_page_png(&path, self.page, self.dpi).and_then(|png| {
            let r = load_texture(ctx, &png);
            // Do not leak page PNGs (or their temp dir) in /tmp.
            if let Some(dir) = png.parent() {
                let _ = std::fs::remove_dir_all(dir);
            }
            r
        }) {
            Ok((tex, size)) => {
                self.texture = Some(tex);
                self.tex_size = size;
                self.rendered = Some(key);
                self.render_error = None;
            }
            Err(e) => {
                self.render_error = Some(e);
                // Mark as attempted so we do not re-run pdftoppm every frame;
                // changing page/dpi or reopening retries.
                self.rendered = Some(key);
                self.texture = None;
            }
        }
    }

    fn run_search(&mut self) {
        let Some(path) = self.path.clone() else {
            self.search_note = "Open a PDF first.".to_string();
            return;
        };
        let query = self.search_input.trim().to_lowercase();
        if query.is_empty() {
            self.search_note = "Type text to search for.".to_string();
            return;
        }
        // Take the cache out instead of cloning every page of text on
        // each search; it is put back below.
        let cached = match self.text_cache.take() {
            Some((p, pages)) if p == path => Ok(pages),
            _ => extract_text(&path),
        };
        match cached {
            Ok(pages) => {
                let mut results = Vec::new();
                for (i, text) in pages.iter().enumerate() {
                    for line in text.lines() {
                        if line.to_lowercase().contains(&query) {
                            let clean = line.trim();
                            let shown: String = clean.chars().take(140).collect();
                            results.push(((i + 1) as u32, shown));
                            if results.len() >= 200 {
                                break;
                            }
                        }
                    }
                    if results.len() >= 200 {
                        break;
                    }
                }
                self.search_note = if results.is_empty() {
                    format!("No matches for \"{}\" (scanned/image PDFs have no text layer).", self.search_input.trim())
                } else {
                    format!("{} match{} — click one to jump to its page.", results.len(), if results.len() == 1 { "" } else { "es" })
                };
                self.search_results = results;
                self.text_cache = Some((path, pages));
            }
            Err(e) => {
                self.search_results.clear();
                self.search_note = e;
            }
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { chess_ui::glass_clear_color(self.dark) }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(ctx, self.dark);
        self.shot.tick(ctx);
        self.ensure_rendered(ctx);

        // Keyboard page navigation (not while typing in a text field).
        let typing = ctx.memory(|m| m.focused().is_some());
        if !typing && self.path.is_some() {
            let (next, prev) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::PageDown) || i.key_pressed(egui::Key::Space),
                    i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::PageUp),
                )
            });
            let (zin, zout, zfit, home, end) = ctx.input(|i| (
                i.modifiers.ctrl && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)),
                i.modifiers.ctrl && i.key_pressed(egui::Key::Minus),
                i.modifiers.ctrl && i.key_pressed(egui::Key::Num0),
                i.key_pressed(egui::Key::Home),
                i.key_pressed(egui::Key::End),
            ));
            if zin { self.dpi = (self.dpi + 20.0).clamp(50.0, 300.0); self.fit_width = false; self.fit_page = false; }
            else if zout { self.dpi = (self.dpi - 20.0).clamp(50.0, 300.0); self.fit_width = false; self.fit_page = false; }
            else if zfit { self.fit_width = true; self.fit_page = false; }
            else if home { self.goto_page(1); }
            else if end && self.info.pages > 0 { self.goto_page(self.info.pages); }
            else if next {
                self.goto_page(self.page.saturating_add(1));
            } else if prev {
                self.goto_page(self.page.saturating_sub(1));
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

        if !self.search_results.is_empty() || !self.search_note.is_empty() {
            egui::SidePanel::right("search-results")
                .resizable(true)
                .default_width(300.0)
                .show(ctx, |ui| {
                    ui.heading("Search results");
                    if !self.search_note.is_empty() {
                        ui.label(egui::RichText::new(&self.search_note).small().weak());
                    }
                    let mut jump: Option<u32> = None;
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for (page, line) in &self.search_results {
                            let label = format!("p.{page}: {line}");
                            if ui.selectable_label(*page == self.page, label).clicked() {
                                jump = Some(*page);
                            }
                        }
                    });
                    if let Some(p) = jump {
                        self.goto_page(p);
                    }
                });
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            flat_header(ui, "PDF Viewer", "Elogos OS \u{00b7} fast pages, zoom and text search", "pdf-viewer", &mut self.dark);

            ui.horizontal(|ui| {
                ui.label("PDF:");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.path_input)
                        .hint_text("/path/to/document.pdf")
                        .desired_width(420.0),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Open").clicked() || enter {
                    let p = PathBuf::from(self.path_input.trim());
                    if p.as_os_str().is_empty() {
                        self.status = "Type a PDF path first.".to_string();
                    } else {
                        self.open(p);
                    }
                }
                ui.checkbox(&mut self.show_info, "Document info");
            });

            ui.horizontal(|ui| {
                let has_doc = self.path.is_some();
                if ui.add_enabled(has_doc && self.page > 1, egui::Button::new("< Prev")).clicked() {
                    self.goto_page(self.page.saturating_sub(1));
                }
                ui.label("Page");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.page_input).desired_width(52.0),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if let Ok(n) = self.page_input.trim().parse::<u32>() {
                        self.goto_page(n);
                    } else {
                        self.page_input = self.page.to_string();
                    }
                }
                ui.label(if self.info.pages > 0 {
                    format!("of {}", self.info.pages)
                } else {
                    "of ?".to_string()
                });
                let can_next = has_doc && (self.info.pages == 0 || self.page < self.info.pages);
                if ui.add_enabled(can_next, egui::Button::new("Next >")).clicked() {
                    self.goto_page(self.page.saturating_add(1));
                }
                ui.separator();
                // Zoom must clear fit mode: with Fit width on (the
                // default) the displayed size ignores DPI, so Zoom
                // buttons/slider appeared to do nothing.
                if ui.button("Zoom -").clicked() {
                    self.dpi = (self.dpi - 20.0).clamp(50.0, 300.0);
                    self.fit_width = false;
                    self.fit_page = false;
                }
                if ui.add(egui::Slider::new(&mut self.dpi, 50.0..=300.0).suffix(" dpi").show_value(true)).changed() {
                    self.fit_width = false;
                    self.fit_page = false;
                }
                if ui.button("Zoom +").clicked() {
                    self.dpi = (self.dpi + 20.0).clamp(50.0, 300.0);
                    self.fit_width = false;
                    self.fit_page = false;
                }
                if ui.checkbox(&mut self.fit_width, "Fit width").changed() && self.fit_width {
                    self.fit_page = false;
                }
                if ui.checkbox(&mut self.fit_page, "Fit page").changed() && self.fit_page {
                    self.fit_width = false;
                }
            });

            ui.horizontal(|ui| {
                ui.label("Search text:");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.search_input)
                        .hint_text("words in the document…")
                        .desired_width(300.0),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Search").clicked() || enter {
                    self.run_search();
                }
                if ui.button("Clear").clicked() {
                    self.search_input.clear();
                    self.search_results.clear();
                    self.search_note.clear();
                }
                if ui.add_enabled(self.path.is_some(), egui::Button::new("Copy page text")).clicked() {
                    if let Some(path) = self.path.clone() {
                        match extract_text(&path) {
                            Ok(pages) => {
                                let text = pages.get((self.page.saturating_sub(1)) as usize).cloned().unwrap_or_default();
                                if text.trim().is_empty() {
                                    self.status = format!("Page {} has no text layer to copy.", self.page);
                                } else {
                                    ui.ctx().copy_text(text.trim().to_string());
                                    self.status = format!("Page {} text copied.", self.page);
                                }
                            }
                            Err(e) => self.status = e,
                        }
                    }
                }
            });
            ui.separator();

            if self.show_info && !self.info.fields.is_empty() {
                egui::Grid::new("pdf-info").striped(true).num_columns(2).show(ui, |ui| {
                    for (k, v) in &self.info.fields {
                        ui.strong(k);
                        ui.label(v);
                        ui.end_row();
                    }
                });
                ui.separator();
            }

            if let Some(err) = &self.render_error {
                ui.label(egui::RichText::new(err).color(egui::Color32::from_rgb(240, 120, 120)));
            }

            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                match &self.texture {
                    Some(tex) => {
                        let (tw, th) = (self.tex_size[0] as f32, self.tex_size[1] as f32);
                        let avail = ui.available_width();
                        let avail_h = ui.available_height();
                        let size = if self.fit_page && tw > 0.0 && th > 0.0 {
                            let scale = (avail / tw).min(avail_h / th);
                            egui::vec2(tw * scale, th * scale)
                        } else if self.fit_width && tw > 0.0 {
                            egui::vec2(avail, avail * th / tw)
                        } else {
                            // 1 rendered pixel = 1 point at 72dpi baseline scaled
                            // by the chosen render DPI, so Zoom really zooms.
                            egui::vec2(tw, th)
                        };
                        ui.vertical_centered(|ui| {
                            ui.add(egui::Image::from_texture(tex).fit_to_exact_size(size));
                        });
                        ui.label(
                            egui::RichText::new(format!(
                                "Page {} · rendered {}x{} px at {} dpi",
                                self.page, self.tex_size[0], self.tex_size[1], self.dpi.round() as i32
                            ))
                            .small()
                            .weak()
                            .color(ACCENT),
                        );
                    }
                    None => {
                        ui.vertical_centered(|ui| {
                            ui.add_space(60.0);
                            ui.label(
                                egui::RichText::new(if self.path.is_none() {
                                    "No PDF open."
                                } else {
                                    "Page could not be rendered (see message above)."
                                })
                                .size(16.0)
                                .weak(),
                            );
                            ui.label(
                                egui::RichText::new("Needs poppler-utils: pdfinfo + pdftoppm (+ pdftotext for search).")
                                    .small()
                                    .weak(),
                            );
                        });
                    }
                }
            });
        });
    }
}

fn selftest(sample: Option<String>) -> i32 {
    if !tool_available("pdftoppm") {
        println!("PASS-SKIP (pdftoppm not on PATH — install poppler-utils)");
        return 0;
    }
    // pdftoppm -v prints its version to stderr; presence is what matters.
    let _ = run_cmd("pdftoppm", &["-v"]);
    match sample {
        None => {
            println!("PASS (pdftoppm present{})", if tool_available("pdfinfo") { ", pdfinfo present" } else { ", pdfinfo missing" });
            0
        }
        Some(p) => {
            let path = PathBuf::from(&p);
            if !path.exists() {
                println!("FAIL: sample PDF not found: {p}");
                return 1;
            }
            match render_page_png(&path, 1, 100.0) {
                Ok(png) => {
                    let dir = png.parent().map(|d| d.to_path_buf());
                    let result = match image::open(&png) {
                    Ok(img) => {
                        let pages = pdf_info(&path).map(|i| i.pages).unwrap_or(0);
                        println!("PASS (rendered page 1 of {p} to {}x{} px, {} pages)", img.width(), img.height(), pages);
                        0
                    }
                    Err(e) => {
                        println!("FAIL: rendered PNG does not decode: {e}");
                        1
                    }
                    };
                    if let Some(dir) = dir {
                        let _ = std::fs::remove_dir_all(dir);
                    }
                    result
                }
                Err(e) => {
                    println!("FAIL: {e}");
                    1
                }
            }
        }
    }
}

fn main() {
    let cli = chess_ui::parse_cli(
        "chess-pdf-viewer",
        env!("CARGO_PKG_VERSION"),
        "Usage: chess-pdf-viewer [FILE.pdf]\n  --selftest [FILE.pdf]  run built-in checks",
    );
    if cli.selftest {
        std::process::exit(selftest(cli.positional.into_iter().next()));
    }
    let arg = cli.positional.into_iter().next();
    if let Err(e) = run_app("PDF Viewer", [980.0, 720.0], App::new(arg)) {
        eprintln!("pdf-viewer: {e}");
        std::process::exit(1);
    }
}
