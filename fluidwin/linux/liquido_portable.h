// VERBATIM from FluidWin liquido.h lines 20-113 (MIT, (c) 2026 Clooudy).
// cattura() runs unmodified: winshim.h BitBlt copies from the Linux framebuffer.
namespace liquido {

inline double ora() {
    LARGE_INTEGER q, f; QueryPerformanceCounter(&q); QueryPerformanceFrequency(&f);
    return (double)q.QuadPart / (double)f.QuadPart;
}
// orologio delle animazioni di menu e anteprime: scorre un po' piu' in fretta di quello vero, cosi' aperture,
// chiusure, cascate e molle accelerano tutte insieme e restano in proporzione (l'utente le voleva un poco piu' rapide)
inline constexpr double VELOCITA = 1.15;
inline double tempo() { return ora() * VELOCITA; }

// molla smorzata da 0 a 1: supera l'arrivo del 7% circa e si ferma in ~0,55 s (l'apertura a molla del disegno)
inline double molla(double t) {
    if (t <= 0) return 0;
    if (t >= 0.8) return 1;   // (a 0,8 s manca un millesimo: si ferma qui, chi aspetta la fine sa quando)
    constexpr double z = 0.65, w = 13.0;
    const double wd = w * std::sqrt(1 - z * z);
    return 1 - std::exp(-z * w * t) * (std::cos(wd * t) + z * w / wd * std::sin(wd * t));
}
// la stessa molla stirata su una durata (s): arriva intorno a meta' e si ferma verso la fine
inline double mollaIn(double t, double durata) { return durata > 0 ? molla(t * 0.56 / durata) : 1.0; }
inline double esce(double k) { k = std::clamp(k, 0.0, 1.0); return 1 - (1 - k) * (1 - k) * (1 - k); }

// Sfondo copiato dallo schermo (r) prima che la finestra compaia, rimpicciolito di 4, sfocato (tre passate di media
// mobile: quasi una gaussiana di ~18 px) e piu' saturo, come il backdrop-filter del disegno. lum: quanto e' chiaro
struct Sfondo { std::vector<uint32_t> px; int w = 0, h = 0; float lum = 0.5f; RECT r{}; };
inline bool cattura(const RECT& r, Sfondo& s) {
    s.px.clear(); s.w = s.h = 0; s.r = r;
    const int w = r.right - r.left, h = r.bottom - r.top;
    if (w <= 0 || h <= 0 || w > 8192 || h > 8192) return false;
    HDC sc = GetDC(nullptr);
    if (!sc) return false;
    HDC m = CreateCompatibleDC(sc);
    BITMAPINFO bi{};
    bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER); bi.bmiHeader.biWidth = w; bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32; bi.bmiHeader.biCompression = BI_RGB;
    void* px = nullptr;
    HBITMAP b = CreateDIBSection(sc, &bi, DIB_RGB_COLORS, &px, nullptr, 0);
    bool ok = false;
    if (m && b && px) {
        HGDIOBJ prima = SelectObject(m, b);
        ok = BitBlt(m, 0, 0, w, h, sc, r.left, r.top, SRCCOPY | CAPTUREBLT) != FALSE;
        GdiFlush();
        SelectObject(m, prima);
    }
    ReleaseDC(nullptr, sc);
    if (ok) {
        constexpr int F = 4, R = 4;
        const int sw = (w + F - 1) / F, sh = (h + F - 1) / F;
        std::vector<float> c((size_t)sw * sh * 3), t2(c.size());
        const uint8_t* src = (const uint8_t*)px;
        for (int y = 0; y < sh; y++) for (int x = 0; x < sw; x++) {
            float a0 = 0, a1 = 0, a2 = 0; int n = 0;
            for (int yy = y * F; yy < std::min(h, y * F + F); yy++)
                for (int xx = x * F; xx < std::min(w, x * F + F); xx++) {
                    const uint8_t* q = src + ((size_t)yy * w + xx) * 4;
                    a0 += q[0]; a1 += q[1]; a2 += q[2]; n++;
                }
            float* o = &c[((size_t)y * sw + x) * 3];
            o[0] = a0 / (float)n; o[1] = a1 / (float)n; o[2] = a2 / (float)n;   // (n >= 1: x < sw, y < sh)
        }
        // media mobile su 2R+1 pixel, in orizzontale o in verticale; ai bordi si ripete l'ultimo pixel
        auto passata = [&](const std::vector<float>& a, std::vector<float>& o, bool orizz) {
            const int L = orizz ? sw : sh, N = orizz ? sh : sw;
            for (int j = 0; j < N; j++) {
                auto at = [&](int i) { const int ic = std::clamp(i, 0, L - 1); return (orizz ? (size_t)j * sw + ic : (size_t)ic * sw + j) * 3; };
                float s0 = 0, s1 = 0, s2 = 0;
                for (int i = -R; i <= R; i++) { const size_t q = at(i); s0 += a[q]; s1 += a[q + 1]; s2 += a[q + 2]; }
                for (int i = 0; i < L; i++) {
                    const size_t q = at(i);
                    o[q] = s0 / (2 * R + 1); o[q + 1] = s1 / (2 * R + 1); o[q + 2] = s2 / (2 * R + 1);
                    const size_t piu = at(i + R + 1), meno = at(i - R);
                    s0 += a[piu] - a[meno]; s1 += a[piu + 1] - a[meno + 1]; s2 += a[piu + 2] - a[meno + 2];
                }
            }
        };
        for (int k = 0; k < 3; k++) { passata(c, t2, true); passata(t2, c, false); }
        s.px.resize((size_t)sw * sh);
        double lum = 0;
        for (size_t i = 0; i < s.px.size(); i++) {
            const float bb = c[i * 3], g = c[i * 3 + 1], rr = c[i * 3 + 2];
            const float l = 0.0722f * bb + 0.7152f * g + 0.2126f * rr;
            lum += l;
            auto sat = [l](float v) { return (uint32_t)std::clamp(l + (v - l) * 1.6f, 0.0f, 255.0f); };
            s.px[i] = 0xFF000000u | (sat(rr) << 16) | (sat(g) << 8) | sat(bb);
        }
        s.lum = (float)(lum / ((double)s.px.size() * 255.0));
        s.w = sw; s.h = sh;
    }
    if (b) DeleteObject(b);
    if (m) DeleteDC(m);
    return ok;
}

} // namespace liquido
