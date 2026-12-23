# FluidWin on Chess OS — audit, code reuse, Linux port

Upstream: https://github.com/clooudfn/FluidWin cloned (depth 1) to
`~/workspace/chess-os/upstream/fluidwin`. Version in README: 1.6.2 series,
2.0.0 announced. It is not just a glass effect: it is a full Windows 11
desktop layer (dock, notch, control center, genie/jelly window animation,
search/overview, snapping, cursors) in one C++20 program, 41,767 lines of
`.cpp/.h`, built with MSYS2/MinGW (`compila.ps1`, links d3d11/dxgi/dcomp/
d2d1/dwrite/dwmapi/winhttp/...). Original Windows binary/scripts were NOT
run or built here; only the portable headers below were compiled on Linux
through our shim, per Heitik's direction to reuse FluidWin's own code.

## License / security review

- **MIT**, `LICENSE`: "Copyright (c) 2026 Clooudy". Reuse/port/redistribute
  allowed with copyright + license notice kept. We keep it in
  `NOTICE-fluidwin.md`, `NOTICE-fluidwin-LICENSE.txt`, the .deb doc dir,
  and header comments on every extracted file. FluidWin name/logo not used
  as Chess branding; binary is `fluidwin-linux` as a credit-bearing proof.
- Text-only audit of the rest: no process injection found
  (`WriteProcessMemory`/`VirtualAllocEx`/`CreateRemoteThread`: 0 hits;
  README: no admin, no system-file changes, no injection — consistent).
  It does install low-level mouse/keyboard hooks (`WH_MOUSE_LL`,
  `WH_KEYBOARD_LL`, fluidwin.cpp) for snapping/shortcuts — expected for a
  shell layer, and a keylogger-shaped surface to know about. Network
  (WinHTTP): GitHub update check + self-download of `FluidWin.exe`,
  Open-Meteo weather/geocoding, ANSA/BBC/Guardian/Al Jazeera news RSS,
  Steam/SteamGridDB lookups, Google search. Registry: reads theme, one
  `RegDeleteValueW` in notification cleanup. Screen capture via `BitBlt`
  for glass backdrop/genie. None of that network/hook/registry code is
  ported or shipped in Chess OS.

## How the effect actually works (upstream)

Three layers, not one acrylic call:
1. `vetro.h` — plain windows: DWM system backdrop type 3 (acrylic) via
   `DwmSetWindowAttribute(38)`, `DwmExtendFrameIntoClientArea`, Direct2D.
2. `liquido.h` — menus/previews: capture screen behind window (`BitBlt`),
   downscale x4, 3-pass moving-average blur (~18px), saturation x1.6,
   veil by backdrop luminance, layered window. Spring `molla()`
   (z=0.65, w=13, ~7% overshoot, settles ~0.55s).
3. `vetro_liquido.h` — dock/control-center liquid glass: SDF scene
   (rounded boxes + tapered-drop cusps + polynomial smooth-union) for the
   viscous dock↔panel split in 6 phases, one HLSL MRT pass drawing the
   refractive crown (convex-squircle profile, Snell refraction IOR 1.85,
   chromatic dispersion 0.053, specular rim, inner/outer shadow) plus an
   alpha mask for DWM's live `BackdropBrush` (DirectComposition swap
   chains). Backdrop texture captured with `BitBlt`, dock area patched out.

Windows-only blockers, exact: `windows.h`/HWND shell hooks, DWM backdrop +
DirectComposition, D3D11 + runtime `D3DCompile` HLSL, Direct2D/DirectWrite,
WinHTTP/registry/taskbar APIs. None exist on Linux; the math does.

## Code reused vs rewritten (counted lines)

| Part | Lines | Status |
|---|---:|---|
| `vetro_liquido.h:21-623` → `linux/vetro_liquido_portable.h` | 603 | **verbatim**, compiles via shim (SDF, split math, optics, HLSL text) |
| `liquido.h:20-113` → `linux/liquido_portable.h` | 94 | **verbatim** (spring, capture+blur; `BitBlt` shimmed to Linux framebuffer) |
| `linux/winshim.h` | 107 | new shim (RECT/D2D types, GDI/QPC subset) |
| `linux/main.cpp` | 249 | new CPU rasterizer = line-by-line translation of HLSL `psMain` + scenes/icons |
| `linux/fluid_glass.frag` | 101 | new GLSL translation of the HLSL for future KWin/egui use, not yet wired |
| Config/scripts | ~125 | new KWin/Plasma candidates (below) |

Honest percentages: verbatim reuse is **697 lines = 59% of the glass engine**
(`vetro_liquido.h` 897 + `liquido.h` 282 = 1,179; the rest is the D3D11
`Motore` class and Direct2D `Vetro/Tela`, rewritten as CPU/GLSL + KWin
blur) and **1.7% of all FluidWin** (41,767 lines). The other ~98% is
Windows shell logic (dock.h 6,109, launcher.h 5,465, centro.h 2,877,
notch.h 1,719, genio.h 1,455, menu.h 1,349, fluidwin.cpp 6,683, ...) whose
Win32 calls have no shim short of reimplementing Win32; those features map
to KDE built-ins instead (next table). Claiming more reuse would be fake.
Regenerate extracts anytime: `linux/extract-upstream.sh`.

## Feature map: FluidWin → Chess KDE

Prepared here, **ISO not rebuilt** (coordinate with traffic-light agent;
their decoration section in kwinrc is preserved verbatim in our candidate).

| FluidWin | Chess Linux equivalent | State |
|---|---|---|
| Liquid glass dock/panel | FluidWin SDF/Snell code above + KWin blur/translucency (already in kwinrc) | proof binary + screenshots; GLSL not yet a KWin effect |
| Dock, previews, badges | Plasma panel + icontasks (hover thumbnails, launchers already seeded) | existing seeded panel; floating/centered dock layout NOT verified in QEMU yet |
| Downloads stack / Trash | folderview / trash plasmoids | candidate only, applet ids unverified — do not merge blind |
| Notch (time/volume/notif/music/timer) | top panel digitalclock + systemtray (volume, notifications, mediacontroller already seeded) | existing tray; expanding-notch animation + shelf drag-park NOT ported |
| Control center (wifi/bt/dark/calendar/weather/mixer/clipboard) | plasma-nm, bluedevil, digitalclock calendar, plasma-pa per-app mixer, clipboard plasmoid (all already in ISO packages/tray) | mostly already present; one unified glass panel NOT built; weather applet unverified, no network weather by default |
| Genie minimize | KWin magiclamp effect | full-profile candidate `kwinrc.fluidwin-full` (replaces squash) |
| Jelly drag | KWin wobblywindows | full-profile candidate |
| Bounce open/close | KWin scale+fade (InScale 0.88, 180ms); true spring overshoot only in FluidWin `molla()` code | candidate; built-in has no overshoot |
| Right-click menu | Plasma desktop menu; Chess file manager menu | no Explorer-menu port (no Dolphin in ISO) |
| Search / overview | KRunner (Alt+Space) / KWin Overview (Meta+W) | shortcut candidate, verify action names in QEMU |
| Snapping layouts | KWin quick-tile Meta+arrows + tile editor | shortcut candidate |
| Custom cursors | KDE cursor themes/settings | `kcminputrc.fluidwin`; FluidWin zip-pack auto-mapper NOT ported |
| Settings | System Settings + `apply-fluidwin.sh [--full]` | script syntax-checked, not run on KDE here |
| Multi-monitor dock hop, mic/cam dot, shelf, search wave, cursor restore, update self-download | — | NOT ported |

## Proof

- Build: `g++ -O2 -std=c++20 -Wall -Wextra -o fluidwin-linux main.cpp`
  (60,480 bytes, no warnings shown). `--selftest PASS`
  (molla(0.25)=1.030 overshoot, blur 320x200 lum=0.163, HLSL 9,360 bytes).
- Screenshots (real rendered frames, 1280x800, FluidWin SDF at progress
  0 / 0.45 neck / 0.75 split-wave / 1.0, notch closed/open):
  `screenshots/contact-sheet.png` + individual PNGs. Icons/tiles are
  placeholder discs — this proves the glass/split math, not a finished dock.
- .deb prepared (not in ISO): `dist-chess-fluidwin-linux_0.1.0_amd64.deb`,
  zero Conflicts/Replaces, perms 755/644.
- No QEMU/KDE screenshot: ISO rebuild is coordinated with the traffic-light
  agent and was explicitly not to run simultaneously. Panel/dock layout,
  magiclamp/wobbly, shortcut names all still need that QEMU pass.

## RAM / perf on HD 400 (honest)

Proof binary: 12.7 MB max RSS, but CPU raster is 480-1,290 ms/frame at
1280x800 on this VM — that is a proof path, never ship it as the renderer.
Ship path is GPU: KWin blur (already tuned BlurStrength=6) + GLSL frag
(one fullscreen-ish quad over dock/panel area only, ~16-tap blur in
upstream HLSL reduced by KWin's own blur). Magiclamp + wobblywindows are
the two heaviest KWin effects and were previously disabled for HD 400;
full profile may drop frames on Celeron N3060 — measure in QEMU/on device
before defaulting. Light profile (current kwinrc: squash, blur 6) stays
the safe default. No HD 400 numbers are claimed; none were measured.

## Merge notes

- No edits to `crates/chess-ui/src/lib.rs` (liquid-rust agent's file) or
  ISO overlay. Everything new is under `chess-os/fluidwin/` + upstream clone.
- Merge order: traffic-light kwinrc first, then apply fluidwin-full diff
  (Plugins + Effect-Scale only), QEMU-verify panel layout/shortcuts/effects,
  then decide light vs full default on N3060 evidence.
