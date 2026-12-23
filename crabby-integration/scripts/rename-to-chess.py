#!/usr/bin/env python3
"""Chess OS rebrand of the upstream Crabby suite (MIT, credit in NOTICE).

Heitik direction 2026-12-21: every user-visible window title / desktop
name / About / help text says Chess, not Crabby. Credit stays only in
NOTICE/copyright. Internal identifiers are NOT renamed (crate names,
binary names, config dirs, env vars, file formats) so nothing breaks.

Also: dark is the default theme, following the shared Chess OS theme
file ~/.config/chess-os/theme ("light" -> Light, anything else/absent
-> Dark). Each app keeps its in-app Light/Dark/Glass switcher.

Idempotent: safe to re-run on a fresh upstream clone.
"""
import pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parents[2] / "upstream" / "crabby"
CRATES = [
    "crates/app", "crates/core", "crates/crabby-calculator",
    "crates/crabby-calendar", "crates/crabby-clock",
    "crates/crabby-image-viewer", "crates/crabby-notes",
    "crates/crabby-paint", "crates/crabby-suite-ui",
    "crates/crabby-task-manager", "crates/crabby-terminal",
    "crates/crabby-text-editor", "crates/crabby-widgets", "crates/ui",
]
# Lines that must keep the upstream name: licence/credit, URLs, wire
# formats (iCalendar PRODID/TZID), config path components.
KEEP = ("github.com", "crabbyfiles/crabbyfiles", "Copyright", "PRODID",
        "TZID", "Crabby-Clock/", ".join(", "Roshan")

def rename_line(line: str) -> str:
    if any(k in line for k in KEEP):
        return line
    if line.lstrip().startswith("//"):
        return line  # comments are not user-visible; keep upstream history
    line = line.replace("CrabbyFiles", "Chess Files")
    line = line.replace("Crabby Files", "Chess Files")
    # "Crabby <Word>", standalone "Crabby", "Crabby." etc in strings/help.
    line = re.sub(r"Crabby(?=[\s\"'.,:;!?)\]\\])", "Chess", line)
    line = line.replace("crabbyfiles", "chess-files")
    # Demo/sample content shown in the apps themselves.
    # CLI usage / error prefixes show the shipped binary name.
    line = line.replace("Usage: crabby-", "Usage: chess-suite-")
    line = line.replace('eprintln!("crabby-', 'eprintln!("chess-suite-')
    line = line.replace('println!("crabby-', 'println!("chess-suite-')
    line = line.replace("CrabbyEditor", "ChessEditor").replace("CrabbyText", "ChessText")
    line = line.replace("CrabbyCam", "ChessCam").replace("crabby found", "chess found")
    return line

changed_files = changed_lines = 0
for crate in CRATES:
    for rs in sorted((ROOT / crate).rglob("*.rs")):
        if "target" in rs.parts:
            continue
        text = rs.read_text(encoding="utf-8", errors="strict")
        out = "\n".join(rename_line(l) for l in text.split("\n"))
        if out != text:
            changed_lines += sum(1 for a, b in zip(text.split("\n"), out.split("\n")) if a != b)
            changed_files += 1
            rs.write_text(out, encoding="utf-8")
print(f"rename: {changed_lines} lines in {changed_files} files")

def patch(rel, old, new, count=1):
    p = ROOT / rel
    t = p.read_text()
    if new in t:
        print(f"theme: already patched {rel}")
        return
    assert old in t, f"PATCH TARGET MISSING {rel}: {old[:80]!r}"
    p.write_text(t.replace(old, new, count))
    print(f"theme: patched {rel}")

# Central helper in suite-ui chrome.
patch("crates/crabby-suite-ui/src/chrome.rs",
      'pub fn theme_name(kind: ThemeKind) -> &\'static str {',
      '''/// Chess OS default theme: dark, unless the shared Chess OS theme
/// file (~/.config/chess-os/theme, written by Chess Settings ->
/// Appearance) says "light". In-app switchers still override.
pub fn chess_default_theme() -> ThemeKind {
    if let Some(home) = std::env::var_os("HOME") {
        let path = std::path::PathBuf::from(home).join(".config/chess-os/theme");
        if let Ok(v) = std::fs::read_to_string(path) {
            if v.trim().eq_ignore_ascii_case("light") {
                return ThemeKind::Light;
            }
        }
    }
    ThemeKind::Dark
}

pub fn theme_name(kind: ThemeKind) -> &'static str {''')

# Light-default apps -> Chess default (dark).
patch("crates/crabby-calculator/src/main.rs",
      "                ThemeKind::Light\n            }),\n            _ => ThemeKind::Light,",
      "                chrome::chess_default_theme()\n            }),\n            _ => chrome::chess_default_theme(),")
patch("crates/crabby-clock/src/main.rs",
      ".unwrap_or(ThemeKind::Light);",
      ".unwrap_or_else(chrome::chess_default_theme);")
patch("crates/crabby-notes/src/main.rs",
      ".unwrap_or(ThemeKind::Light);",
      ".unwrap_or_else(suite::chess_default_theme);")
patch("crates/crabby-paint/src/main.rs",
      ".unwrap_or(ThemeKind::Light);",
      ".unwrap_or_else(chrome::chess_default_theme);")
patch("crates/crabby-calendar/src/main.rs",
      ".unwrap_or(ThemeChoice::Light);",
      ".unwrap_or_else(|| match suite::chess_default_theme() {\n            ThemeKind::Light => ThemeChoice::Light,\n            _ => ThemeChoice::Dark,\n        });")
# Glass/Dark-default apps -> follow the Chess theme file too.
patch("crates/crabby-task-manager/src/main.rs",
      ".unwrap_or(ThemeChoice::Glass);",
      ".unwrap_or_else(|| match suite::chess_default_theme() {\n            ThemeKind::Light => ThemeChoice::Light,\n            _ => ThemeChoice::Dark,\n        });")
patch("crates/crabby-terminal/src/main.rs",
      '            Ok("glass") => ThemeKind::Glass,\n            _ => ThemeKind::Dark,',
      '            Ok("glass") => ThemeKind::Glass,\n            Ok("dark") => ThemeKind::Dark,\n            _ => suite::chess_default_theme(),')
patch("crates/crabby-text-editor/src/main.rs",
      '        Ok("glass") => ThemeKind::Glass,\n        _ => ThemeKind::Dark,',
      '        Ok("glass") => ThemeKind::Glass,\n        Ok("dark") => ThemeKind::Dark,\n        _ => suite::chess_default_theme(),')
# Image viewer: two Glass fallbacks (env + --theme arg).
p = ROOT / "crates/crabby-image-viewer/src/main.rs"
t = p.read_text()
if "chess_default_theme" not in t:
    t = t.replace('            _ => ThemeKind::Glass,\n        },\n        render:',
                  '            _ => suite::chess_default_theme(),\n        },\n        render:')
    t = t.replace('''                    Some("dark") => ThemeKind::Dark,
                    _ => ThemeKind::Glass,
                }
            }
            "--render"''',
                  '''                    Some("dark") => ThemeKind::Dark,
                    Some("glass") => ThemeKind::Glass,
                    _ => suite::chess_default_theme(),
                }
            }
            "--render"''')
    p.write_text(t)
    print("theme: patched image-viewer")
# Files (crates/app): system detection reads the Chess theme file
# first and defaults to dark instead of light.
patch("crates/app/src/settings.rs",
      '''fn detect_system_dark() -> bool {
    if let Ok(v) = std::env::var("CRABBY_SYSTEM_THEME") {''',
      '''fn detect_system_dark() -> bool {
    // Chess OS: shared theme file wins; dark is the default.
    if let Some(home) = std::env::var_os("HOME") {
        let path = std::path::PathBuf::from(home).join(".config/chess-os/theme");
        if let Ok(v) = std::fs::read_to_string(path) {
            return !v.trim().eq_ignore_ascii_case("light");
        }
    }
    if let Ok(v) = std::env::var("CRABBY_SYSTEM_THEME") {''')
patch("crates/app/src/settings.rs",
      "        if let Ok(v) = std::env::var(\"GTK_THEME\") {\n            return v.to_ascii_lowercase().contains(\"dark\");\n        }\n    }\n    false\n}",
      "        if let Ok(v) = std::env::var(\"GTK_THEME\") {\n            return v.to_ascii_lowercase().contains(\"dark\");\n        }\n    }\n    true // Chess OS default: dark\n}")
# Help text defaults.
for crate in CRATES:
    for rs in (ROOT / crate).rglob("*.rs"):
        t = rs.read_text()
        if "(default: light" in t:
            rs.write_text(t.replace("(default: light", "(default: dark"))
            print(f"help: {rs.relative_to(ROOT)}")
print("OK")
