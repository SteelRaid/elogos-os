#!/usr/bin/env python3
"""Build the Chess OS hicolor icon theme from Heitik's 150 icons.

Sources: icons-50/src (01..50, 1024px) + icons-51-150/src128 (100).
Output: icons-theme/hicolor/{48,64,128,256}/{apps,places,mimetypes,
actions,status,devices,categories}/<name>.png

Every one of the 150 is installed under its own name (apps/), plus
correct aliases so each app/dock/settings/mimetype/place/status slot
shows the matching icon — never a wrong one. Mapping table is also
written to icons/ICON-MAPPING.md. Re-runnable.
"""
import pathlib, shutil
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "icons-theme" / "hicolor"
SIZES = [48, 64, 128, 256]

src = {}
for p in sorted((ROOT / "icons-50" / "src").glob("*.png")):
    src[p.stem.split("-", 1)[1]] = p          # 01-settings -> settings
for p in sorted((ROOT / "icons-51-150" / "src128").glob("*.png")):
    src[p.stem] = p
assert len(src) == 150, f"expected 150 icons, found {len(src)}"

# alias -> source icon name. Only slots whose meaning matches the art.
ALIASES = {
    "apps": {
        # Chess OS apps (egui)
        "chess-settings": "settings", "chess-file-manager": "files",
        "chess-task-manager": "task-manager", "chess-updater": "software-updater",
        "chess-archive-manager": "archive-manager", "chess-pdf-viewer": "pdf-viewer",
        "chess-media-player": "media-player", "chess-disk-manager": "disk-manager",
        "chess-welcome": "welcome", "chess-os": "chess-os-logo",
        # Renamed suite apps (upstream Crabby, MIT; Chess names shown)
        "chess-calculator": "calculator", "chess-notes": "notes",
        "chess-clock": "clock", "chess-paint": "app-drawing",
        "chess-image-viewer": "image-viewer", "chess-calendar": "calendar",
        "chess-text-editor": "text-editor", "chess-terminal": "terminal",
        "chess-files": "files",
        # Binary-name aliases so launchers grouping by binary still match
        "crabby-calculator": "calculator", "crabby-notes": "notes",
        "crabby-clock": "clock", "crabby-paint": "app-drawing",
        "crabby-image-viewer": "image-viewer", "crabby-calendar": "calendar",
        "crabby-text-editor": "text-editor", "crabby-terminal": "terminal",
        "crabbyfiles": "files", "crabby-task-manager": "task-manager",
        # KDE / common apps shipped in the ISO
        "firefox": "browser", "org.mozilla.firefox": "browser",
        "chromium": "browser", "google-chrome": "browser",
        "konsole": "terminal", "org.kde.konsole": "terminal",
        "dolphin": "files", "org.kde.dolphin": "files",
        "systemsettings": "settings", "org.kde.systemsettings": "settings",
        "plasma-discover": "app-store", "org.kde.discover": "app-store",
        "spectacle": "screenshot", "org.kde.spectacle": "screenshot",
        "gwenview": "image-viewer", "org.kde.gwenview": "image-viewer",
        "kate": "text-editor", "org.kde.kate": "text-editor",
        "mpv": "media-player", "vlc": "media-player",
        "thunderbird": "mail", "org.kde.kmail": "mail",
        "org.kde.kcalc": "calculator", "org.kde.kclock": "clock",
        "org.kde.korganizer": "calendar", "org.kde.okular": "pdf-viewer",
        "org.kde.ark": "archive-manager", "org.kde.partitionmanager": "disk-manager",
        "org.kde.plasma-systemmonitor": "task-manager",
        "utilities-terminal": "terminal", "accessories-text-editor": "text-editor",
        "accessories-calculator": "calculator", "system-file-manager": "files",
        "preferences-system": "settings", "software-update-available": "software-updater",
    },
    "places": {
        "folder": "folder", "inode-directory": "folder",
        "user-home": "home-folder", "folder-home": "home-folder",
        "folder-documents": "documents-folder", "folder-download": "downloads",
        "folder-downloads": "folder-downloads", "folder-pictures": "pictures-folder",
        "folder-music": "folder-music", "folder-videos": "videos-folder",
        "folder-desktop": "desktop-folder", "user-desktop": "desktop-folder",
        "user-trash": "trash", "user-trash-full": "trash",
        "drive-harddisk": "drive-internal", "drive-removable-media": "usb-drive",
        "drive-removable-media-usb": "drive-usb", "media-flash": "drive-sd",
        "network-server": "app-cloud",
    },
    "mimetypes": {
        "text-x-generic": "file-text", "text-plain": "file-text",
        "application-pdf": "file-pdf", "image-x-generic": "file-image",
        "audio-x-generic": "file-audio", "video-x-generic": "file-video",
        "application-zip": "file-archive", "application-x-tar": "file-archive",
        "application-x-compressed-tar": "file-archive",
        "application-x-7z-compressed": "file-archive",
        "application-x-executable": "file-exe", "application-x-msdownload": "file-exe",
        "application-vnd.debian.binary-package": "file-deb",
        "application-x-deb": "file-deb",
        "application-x-cd-image": "file-iso", "application-x-iso9660": "file-iso",
        "application-x-android-package-archive": "file-apk",
        "font-x-generic": "file-font", "text-x-script": "file-code",
        "text-x-python": "file-code", "application-x-shellscript": "file-code",
        "application-msword": "file-doc",
        "application-vnd.openxmlformats-officedocument.wordprocessingml.document": "file-doc",
        "application-vnd.ms-excel": "file-sheet",
        "application-vnd.openxmlformats-officedocument.spreadsheetml.sheet": "file-sheet",
        "application-vnd.ms-powerpoint": "file-slides",
        "application-vnd.openxmlformats-officedocument.presentationml.presentation": "file-slides",
    },
    "actions": {
        "edit-copy": "action-copy", "edit-paste": "action-paste",
        "edit-delete": "action-delete", "document-edit": "action-edit",
        "document-open": "folder", "folder-new": "folder",
        "view-refresh": "action-refresh", "edit-find": "action-search",
        "system-search": "search", "document-share": "action-share",
        "emblem-favorite": "action-star", "emblem-favorite-symbolic": "action-star",
        "help-contents": "action-help", "system-lock-screen": "lock",
        "object-locked": "action-lock", "object-unlocked": "action-unlock",
        "document-save": "action-download", "go-down": "action-download",
        "go-up": "action-upload", "configure": "action-settings-gear",
        "emblem-favorite-filled": "action-heart",
    },
    "status": {
        "network-wireless": "wi-fi", "network-wireless-connected": "status-wifi-on",
        "network-wireless-offline": "status-wifi-off",
        "network-wireless-acquiring": "status-wifi-on",
        "audio-volume-high": "status-volume", "audio-volume-medium": "sound",
        "audio-volume-muted": "status-mute", "microphone-sensitivity-high": "status-microphone",
        "battery-full": "status-battery-full", "battery-good": "battery",
        "battery-low": "status-battery-low", "battery-caution": "status-battery-low",
        "battery-full-charging": "status-battery-charging",
        "bluetooth-active": "status-bluetooth-on", "bluetooth": "bluetooth",
        "airplane-mode": "status-airplane", "weather-clear-night": "status-night-mode",
        "display-brightness": "status-brightness",
        "software-update-available": "status-update",
        "network-vpn": "status-vpn-on", "dialog-information": "status-notification",
        "notification": "status-notification", "system-shutdown": "power",
        "system-reboot": "action-refresh", "system-log-out": "action-unlock",
    },
    "devices": {
        "input-keyboard": "keyboard", "input-mouse": "mouse",
        "printer": "printer", "camera-photo": "camera", "camera-web": "device-webcam",
        "audio-headphones": "device-headphones", "audio-speakers": "device-speaker",
        "video-display": "device-monitor", "computer-laptop": "device-laptop",
        "phone": "device-phone", "input-gaming": "device-gamepad",
        "drive-harddisk-usb": "usb-drive",
    },
    "categories": {
        "preferences-desktop": "settings-appearance",
        "preferences-desktop-display": "settings-display",
        "preferences-desktop-sound": "settings-sound",
        "preferences-desktop-wallpaper": "settings-wallpaper",
        "preferences-desktop-accessibility": "settings-accessibility",
        "preferences-desktop-notification": "settings-notifications",
        "preferences-desktop-locale": "settings-language",
        "preferences-desktop-keyboard": "settings-keyboard",
        "preferences-desktop-mouse": "settings-mouse",
        "preferences-system-network": "settings-network",
        "preferences-system-bluetooth": "settings-bluetooth",
        "preferences-system-power": "settings-power",
        "preferences-system-privacy": "settings-privacy",
        "preferences-system-users": "settings-users",
        "preferences-system-backup": "settings-backup",
        "preferences-system-time": "settings-date-time",
        "system-software-update": "software-updater",
        "applications-games": "app-games", "applications-multimedia": "media-player",
        "applications-office": "app-books", "applications-internet": "browser",
        "applications-graphics": "app-drawing", "applications-development": "app-code-editor",
        "applications-system": "settings", "applications-utilities": "app-cleaner",
        "applications-education": "app-books", "applications-science": "app-translate",
    },
}

if OUT.exists():
    shutil.rmtree(OUT)
cache = {}
def resized(name, size):
    if (name, size) not in cache:
        im = Image.open(src[name]).convert("RGBA")
        im = im.resize((size, size), Image.LANCZOS) if im.size != (size, size) else im
        cache[(name, size)] = im
    return cache[(name, size)]

counts = {}
# All 150 under their own names in apps/, plus chess50-<name> aliases
# (the name the current ISO overlay/dock already references).
for size in SIZES:
    d = OUT / f"{size}x{size}" / "apps"
    d.mkdir(parents=True, exist_ok=True)
    for name in src:
        resized(name, size).save(d / f"{name}.png", optimize=True)
        resized(name, size).save(d / f"chess50-{name}.png", optimize=True)
counts["apps (150 own + 150 chess50-*)"] = 300

for ctx, table in ALIASES.items():
    n = 0
    for alias, name in table.items():
        assert name in src, f"{ctx}/{alias}: source {name} missing"
        for size in SIZES:
            d = OUT / f"{size}x{size}" / ctx
            d.mkdir(parents=True, exist_ok=True)
            resized(name, size).save(d / f"{alias}.png", optimize=True)
        n += 1
    counts[ctx] = counts.get(ctx, 0) + n

total = sum(1 for _ in OUT.rglob("*.png"))
print("sources:", len(src))
for k, v in counts.items():
    print(f"  {k}: {v} names x {len(SIZES)} sizes")
print("total png files:", total)

lines = ["# Chess OS icon mapping — Heitik's 150 icons", "",
         "Built by `scripts/build-icon-theme.py` into `icons-theme/hicolor/`.",
         "All 150 installed under their own name + `chess50-<name>` in apps/,",
         "at 48/64/128/256. Aliases below point each slot at the matching icon.", ""]
for ctx, table in ALIASES.items():
    lines += [f"## {ctx}", "", "| Slot | Icon |", "|---|---|"]
    lines += [f"| {a} | {n} |" for a, n in sorted(table.items())]
    lines.append("")
(ROOT / "icons" / "ICON-MAPPING.md").write_text("\n".join(lines))
print("wrote icons/ICON-MAPPING.md")
