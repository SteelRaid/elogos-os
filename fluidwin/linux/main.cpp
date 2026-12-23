// Chess OS FluidWin-on-Linux proof binary (new Linux code).
// What is FluidWin's own code, compiled unmodified via winshim.h:
//   vetro_liquido_portable.h  vetro_liquido.h:21-623  SDF scene, viscous
//     dock->control-center split (calcolaFotogramma), distanzaCpu, optics
//     defaults, and the HLSL shader text (CODICE_HLSL, kept verbatim).
//   liquido_portable.h        liquido.h:20-113  spring molla(), backdrop
//     capture+downscale+3-pass blur+saturation cattura() (BitBlt shimmed).
// What is new here: the CPU rasterizer below. It is a line-by-line CPU
// translation of FluidWin's HLSL psMain (squircle profile, Snell refraction
// + chromatic dispersion, specular rim, inner shadow, tint) because Linux
// has no D3D11/DWM BackdropBrush; on KDE the same math belongs in a KWin
// GLSL effect (fluid_glass.frag) and KWin blur replaces the backdrop brush.
// Usage: fluidwin-linux [--scene dock|notch|control] [--progress 0..1]
//        [--out file.ppm] [--selftest] [--bench]
#include "winshim.h"
#include "vetro_liquido_portable.h"
#include "liquido_portable.h"
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>

namespace {
constexpr int W = 1280, H = 800;
struct RGB { float r, g, b; };
RGB clampRgb(RGB c) {
    return {std::clamp(c.r, 0.f, 1.f), std::clamp(c.g, 0.f, 1.f), std::clamp(c.b, 0.f, 1.f)};
}
// Synthetic Chess wallpaper: deep ground + colour blobs (so refraction and
// blur are visible). Real use: shimScreen() = X11/Wayland capture.
void makeWallpaper() {
    shimScreenW() = W; shimScreenH() = H;
    shimScreen().assign((size_t)W * H, 0);
    const struct { float x, y, r; RGB c; } blobs[] = {
        {180, 120, 420, {0.15f, 0.39f, 0.92f}}, {1120, 80, 380, {0.49f, 0.23f, 0.93f}},
        {900, 470, 460, {0.05f, 0.58f, 0.53f}}, {230, 690, 400, {0.86f, 0.15f, 0.47f}},
        {1220, 760, 340, {0.96f, 0.62f, 0.04f}}};
    for (int y = 0; y < H; y++)
        for (int x = 0; x < W; x++) {
            RGB c{0.04f, 0.055f, 0.10f};
            for (auto& bl : blobs) {
                float d = std::hypot(x - bl.x, y - bl.y) / bl.r;
                float wgt = std::max(0.f, 1.f - d); wgt *= wgt;
                c.r += bl.c.r * wgt * 0.85f; c.g += bl.c.g * wgt * 0.85f; c.b += bl.c.b * wgt * 0.85f;
            }
            c = clampRgb(c);
            shimScreen()[(size_t)y * W + x] = 0xFF000000u | ((uint32_t)(c.r * 255) << 16) |
                                              ((uint32_t)(c.g * 255) << 8) | (uint32_t)(c.b * 255);
        }
}
RGB sampleScreen(float x, float y) {
    int xi = std::clamp((int)x, 0, W - 1), yi = std::clamp((int)y, 0, H - 1);
    uint32_t p = shimScreen()[(size_t)yi * W + xi];
    return {((p >> 16) & 255) / 255.f, ((p >> 8) & 255) / 255.f, (p & 255) / 255.f};
}
RGB sampleBlurred(const liquido::Sfondo& s, float x, float y) {
    // Sfondo is downscaled x4 by FluidWin's cattura; bilinear sample it.
    float fx = std::clamp(x / 4.f, 0.f, (float)s.w - 1.001f);
    float fy = std::clamp(y / 4.f, 0.f, (float)s.h - 1.001f);
    int x0 = (int)fx, y0 = (int)fy;
    float tx = fx - x0, ty = fy - y0;
    auto px = [&](int xx, int yy) {
        uint32_t p = s.px[(size_t)std::min(yy, s.h - 1) * s.w + std::min(xx, s.w - 1)];
        return RGB{((p >> 16) & 255) / 255.f, ((p >> 8) & 255) / 255.f, (p & 255) / 255.f};
    };
    RGB a = px(x0, y0), b = px(x0 + 1, y0), c = px(x0, y0 + 1), d = px(x0 + 1, y0 + 1);
    return {a.r * (1 - tx) * (1 - ty) + b.r * tx * (1 - ty) + c.r * (1 - tx) * ty + d.r * tx * ty,
            a.g * (1 - tx) * (1 - ty) + b.g * tx * (1 - ty) + c.g * (1 - tx) * ty + d.g * tx * ty,
            a.b * (1 - tx) * (1 - ty) + b.b * tx * (1 - ty) + c.b * (1 - tx) * ty + d.b * tx * ty};
}
// --- CPU translation of FluidWin HLSL helpers (vetro_liquido.h psMain) ---
void profiloSuperficie(float t, float& h, float& dh) {
    float s = std::clamp(1.f - t, 0.002f, 0.9995f);
    float base = std::max(1.f - s * s * s * s, 1e-6f);
    h = std::pow(base, 0.25f);
    dh = s * s * s * std::pow(base, -0.75f);
}
float spostamentoSnell(float h, float dh, float spessore, float bezel, float ior) {
    float angolo = std::atan(dh * (spessore / std::max(bezel, 1.f)));
    float thetaR = std::asin(std::clamp(std::sin(angolo) / std::max(ior, 1.01f), -0.999f, 0.999f));
    return h * spessore * (std::tan(angolo) - std::tan(thetaR));
}
float smoothstep(float a, float b, float x) {
    float t = std::clamp((x - a) / (b - a), 0.f, 1.f);
    return t * t * (3 - 2 * t);
}

std::vector<uint32_t> render(const vetroliquido::Scena& scena, const liquido::Sfondo& blur) {
    using namespace vetroliquido;
    CostantiGpu c = calcolaFotogramma(scena);  // FluidWin's own scene math
    std::vector<uint32_t> out((size_t)W * H);
    const float bezel = std::max(4.f, c.bezel);
    for (int y = 0; y < H; y++)
        for (int x = 0; x < W; x++) {
            float sd = distanzaCpu((float)x, (float)y, c);  // FluidWin SDF
            RGB bg = sampleScreen((float)x, (float)y);
            float mask = 1.f - smoothstep(-0.75f, 0.75f, sd);
            RGB col = bg;
            if (mask <= 0.001f) {  // outside: FluidWin outer shadow only
                float sigma = 14.f;
                float sh = c.ombraEst * std::exp(-(sd * sd) / (sigma * sigma)) * 0.52f;
                col = {bg.r * (1 - sh), bg.g * (1 - sh), bg.b * (1 - sh)};
            } else {
                float dist = std::max(-sd, 0.f);
                float t = std::clamp(dist / bezel, 0.f, 1.f);
                float eps = 0.65f;
                float gx = distanzaCpu(x + eps, (float)y, c) - distanzaCpu(x - eps, (float)y, c);
                float gy = distanzaCpu((float)x, y + eps, c) - distanzaCpu((float)x, y - eps, c);
                float gl = std::hypot(gx, gy);
                float nx = gl > 1e-5f ? gx / gl : 0.f, ny = gl > 1e-5f ? gy / gl : -1.f;
                float h, dh; profiloSuperficie(t, h, dh);
                // Snell refraction of the blurred backdrop, RGB dispersion
                float dR = spostamentoSnell(h, dh, c.spessore, bezel, std::max(1.02f, c.ior - c.dispersione));
                float dG = spostamentoSnell(h, dh, c.spessore, bezel, c.ior);
                float dB = spostamentoSnell(h, dh, c.spessore, bezel, c.ior + c.dispersione);
                RGB refr{sampleBlurred(blur, x - nx * dR, y - ny * dR).r,
                         sampleBlurred(blur, x - nx * dG, y - ny * dG).g,
                         sampleBlurred(blur, x - nx * dB, y - ny * dB).b};
                float lum = refr.r * 0.2126f + refr.g * 0.7152f + refr.b * 0.0722f;
                refr = {lum + (refr.r - lum) * 1.22f, lum + (refr.g - lum) * 1.22f, lum + (refr.b - lum) * 1.22f};
                // inner thickness shadow + tint + specular rim (psMain chain)
                float aInt = std::clamp((1 - smoothstep(0, bezel * 0.62f, dist)) * c.ombraInt * 0.45f, 0.f, 1.f);
                refr = {refr.r * (1 - aInt), refr.g * (1 - aInt), refr.b * (1 - aInt)};
                refr = {refr.r * (1 - c.opacitaTinta) + c.tintaR * c.opacitaTinta,
                        refr.g * (1 - c.opacitaTinta) + c.tintaG * c.opacitaTinta,
                        refr.b * (1 - c.opacitaTinta) + c.tintaB * c.opacitaTinta};
                float dotAlto = std::clamp(nx * -0.38f + ny * -0.925f, 0.f, 1.f);
                float dotContro = std::clamp(nx * 0.45f + ny * 0.89f, 0.f, 1.f) * 0.45f;
                float rim = 1 - smoothstep(0, bezel * 0.46f, dist);
                float spec = std::pow(std::clamp(dotAlto + dotContro, 0.f, 1.f) * rim, 1.35f) * c.speculare;
                float filo = (1 - smoothstep(0, 1.8f, dist)) * c.luceBordo *
                             (0.36f + 0.59f * std::clamp(-ny, 0.f, 1.f));
                float aSpec = std::clamp(spec * 0.78f + filo * 0.85f, 0.f, 1.f);
                refr = {refr.r * (1 - aSpec) + 0.97f * aSpec, refr.g * (1 - aSpec) + 0.98f * aSpec,
                        refr.b * (1 - aSpec) + 1.0f * aSpec};
                col = {bg.r * (1 - mask) + refr.r * mask, bg.g * (1 - mask) + refr.g * mask,
                       bg.b * (1 - mask) + refr.b * mask};
            }
            col = clampRgb(col);
            out[(size_t)y * W + x] = 0xFF000000u | ((uint32_t)(col.r * 255) << 16) |
                                     ((uint32_t)(col.g * 255) << 8) | (uint32_t)(col.b * 255);
        }
    return out;
}
// Dock icons / notch glyphs: simple shapes over the glass (new code).
void disc(std::vector<uint32_t>& img, float cx, float cy, float r, RGB c) {
    for (int y = (int)(cy - r); y <= cy + r; y++)
        for (int x = (int)(cx - r); x <= cx + r; x++) {
            if (x < 0 || y < 0 || x >= W || y >= H) continue;
            float d = std::hypot(x - cx, y - cy);
            if (d > r) continue;
            float a = std::clamp(r - d, 0.f, 1.f);
            uint32_t p = img[(size_t)y * W + x];
            RGB bg{((p >> 16) & 255) / 255.f, ((p >> 8) & 255) / 255.f, (p & 255) / 255.f};
            RGB o{bg.r * (1 - a) + c.r * a, bg.g * (1 - a) + c.g * a, bg.b * (1 - a) + c.b * a};
            img[(size_t)y * W + x] = 0xFF000000u | ((uint32_t)(o.r * 255) << 16) |
                                     ((uint32_t)(o.g * 255) << 8) | (uint32_t)(o.b * 255);
        }
}
bool writePpm(const char* path, const std::vector<uint32_t>& img) {
    FILE* f = std::fopen(path, "wb");
    if (!f) return false;
    std::fprintf(f, "P6\n%d %d\n255\n", W, H);
    for (uint32_t p : img) {
        unsigned char b[3] = {(unsigned char)(p >> 16), (unsigned char)(p >> 8), (unsigned char)p};
        std::fwrite(b, 1, 3, f);
    }
    std::fclose(f);
    return true;
}
}  // namespace

int main(int argc, char** argv) {
    std::string scene = "dock", out = "fluidwin.ppm";
    float progress = 1.0f;
    bool selftest = false, bench = false;
    for (int i = 1; i < argc; i++) {
        std::string a = argv[i];
        if (a == "--scene" && i + 1 < argc) scene = argv[++i];
        else if (a == "--progress" && i + 1 < argc) progress = (float)std::atof(argv[++i]);
        else if (a == "--out" && i + 1 < argc) out = argv[++i];
        else if (a == "--selftest") selftest = true;
        else if (a == "--bench") bench = true;
        else if (a == "-h" || a == "--help") {
            std::printf("fluidwin-linux [--scene dock|notch|control] [--progress 0..1] [--out f.ppm] [--selftest] [--bench]\n");
            return 0;
        } else { std::fprintf(stderr, "unknown arg: %s\n", a.c_str()); return 2; }
    }
    makeWallpaper();
    if (selftest) {
        // FluidWin's own spring + SDF, checked on Linux.
        bool ok = liquido::molla(0) == 0 && liquido::molla(0.8) == 1 && liquido::molla(0.25) > 1.0;
        vetroliquido::Scena s; s.larghezza = W; s.altezza = H; s.dividi = true; s.progresso = 0.5f;
        s.dock = {340, 716, 940, 780}; s.centro = {440, 300, 840, 700};
        auto c = vetroliquido::calcolaFotogramma(s);
        ok = ok && vetroliquido::distanzaCpu(640, 748, c) < 0;   // inside dock
        ok = ok && vetroliquido::distanzaCpu(640, 100, c) > 0;   // outside
        liquido::Sfondo sf;
        ok = ok && liquido::cattura({0, 0, W, H}, sf) && sf.w == W / 4 && sf.lum > 0 && sf.lum < 1;
        std::printf("selftest %s (molla(0.25)=%.3f, blur %dx%d lum=%.3f, HLSL %zu bytes kept verbatim)\n",
                    ok ? "PASS" : "FAIL", liquido::molla(0.25), sf.w, sf.h, sf.lum,
                    std::strlen(vetroliquido::CODICE_HLSL));
        return ok ? 0 : 1;
    }
    liquido::Sfondo blur;
    if (!liquido::cattura({0, 0, W, H}, blur)) { std::fprintf(stderr, "cattura failed\n"); return 1; }
    vetroliquido::Scena s;
    s.larghezza = W; s.altezza = H; s.dpi = 1.0f;
    if (scene == "notch") {  // top pill expanding (single united shape)
        s.lato = 1; s.dividi = false; s.progresso = progress;
        s.dock = {540, 14, 740, 58}; s.centro = {440, 14, 840, 190};
        s.raggioDock = 22; s.raggioCentro = 28;
    } else {  // dock + control center, viscous split (FluidWin's 6-phase)
        s.lato = 0; s.dividi = true; s.progresso = progress;
        s.dock = {340, 716, 940, 780};
        s.centro = {440, 296, 840, 700};
        s.raggioDock = 18; s.raggioCentro = 22;
    }
    auto t0 = std::chrono::steady_clock::now();
    auto img = render(s, blur);
    auto t1 = std::chrono::steady_clock::now();
    double ms = std::chrono::duration<double, std::milli>(t1 - t0).count();
    if (scene != "notch") {
        const RGB icons[] = {{0.25f,0.61f,1.f},{0.37f,0.86f,0.75f},{0.98f,0.45f,0.09f},
                             {0.55f,0.36f,0.96f},{0.13f,0.77f,0.37f},{0.92f,0.26f,0.21f},
                             {0.96f,0.62f,0.04f},{0.85f,0.85f,0.88f}};
        for (int i = 0; i < 8; i++) disc(img, 392.f + i * 70.f, 748.f, 24.f, icons[i]);
        if (progress > 0.9f)  // control-center tiles
            for (int r = 0; r < 3; r++)
                for (int colI = 0; colI < 4; colI++)
                    disc(img, 500.f + colI * 95.f, 380.f + r * 105.f, 34.f,
                         icons[(r * 4 + colI) % 8]);
    } else {
        disc(img, 600, 36, 10, {0.95f, 0.95f, 0.97f});
        disc(img, 680, 36, 10, {0.25f, 0.61f, 1.f});
        if (progress > 0.5f) {
            disc(img, 520, 120, 26, {0.92f, 0.26f, 0.21f});
            disc(img, 640, 120, 26, {0.37f, 0.86f, 0.75f});
            disc(img, 760, 120, 26, {0.96f, 0.62f, 0.04f});
        }
    }
    if (!writePpm(out.c_str(), img)) { std::fprintf(stderr, "cannot write %s\n", out.c_str()); return 1; }
    std::printf("%s progress=%.2f -> %s (CPU raster %.0f ms/frame at %dx%d; GPU/KWin path is the ship path)\n",
                scene.c_str(), progress, out.c_str(), ms, W, H);
    if (bench) std::printf("bench: %.0f ms CPU/frame; backdrop blur %dx%d (x4 downscale, FluidWin cattura)\n",
                           ms, blur.w, blur.h);
    return 0;
}
