// Chess OS Linux shim for FluidWin's portable headers (original code, MIT
// project). Provides just the Win32/Direct2D value types and GDI calls that
// vetro_liquido.h (lines 21-623) and liquido.h (lines 20-113) use, so those
// files compile UNMODIFIED on Linux. BitBlt copies from a framebuffer the
// Linux side fills (X11 XGetImage / Wayland screencopy / synthetic in the
// proof binary) instead of the Windows screen DC.
#pragma once
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <ctime>
#include <vector>

struct RECT { long left = 0, top = 0, right = 0, bottom = 0; };
struct POINT { long x = 0, y = 0; };
struct SIZE { long cx = 0, cy = 0; };
struct D2D1_COLOR_F { float r = 0, g = 0, b = 0, a = 1; };
struct D2D1_RECT_F { float left = 0, top = 0, right = 0, bottom = 0; };

inline bool IsRectEmpty(const RECT* r) { return !r || r->right <= r->left || r->bottom <= r->top; }
inline bool UnionRect(RECT* dst, const RECT* a, const RECT* b) {
    if (IsRectEmpty(a)) { *dst = *b; return !IsRectEmpty(dst); }
    if (IsRectEmpty(b)) { *dst = *a; return !IsRectEmpty(dst); }
    dst->left = std::min(a->left, b->left); dst->top = std::min(a->top, b->top);
    dst->right = std::max(a->right, b->right); dst->bottom = std::max(a->bottom, b->bottom);
    return true;
}
inline bool IntersectRect(RECT* dst, const RECT* a, const RECT* b) {
    dst->left = std::max(a->left, b->left); dst->top = std::max(a->top, b->top);
    dst->right = std::min(a->right, b->right); dst->bottom = std::min(a->bottom, b->bottom);
    if (IsRectEmpty(dst)) { *dst = {}; return false; }
    return true;
}

// --- GDI subset used by liquido::cattura ---
using HDC = void*;
using HBITMAP = void*;
using HGDIOBJ = void*;
constexpr int BI_RGB = 0;
constexpr unsigned DIB_RGB_COLORS = 0;
constexpr unsigned SRCCOPY = 0x00CC0020u;
constexpr unsigned CAPTUREBLT = 0x40000000u;
struct BITMAPINFOHEADER {
    unsigned biSize = 0; long biWidth = 0, biHeight = 0;
    unsigned short biPlanes = 1, biBitCount = 32; unsigned biCompression = 0;
    unsigned biSizeImage = 0; long biXPelsPerMeter = 0, biYPelsPerMeter = 0;
    unsigned biClrUsed = 0, biClrImportant = 0;
};
struct BITMAPINFO { BITMAPINFOHEADER bmiHeader; };

// Linux-side screen source: BGRA pixels, top-down. Set before cattura().
inline std::vector<uint32_t>& shimScreen() { static std::vector<uint32_t> px; return px; }
inline int& shimScreenW() { static int w = 0; return w; }
inline int& shimScreenH() { static int h = 0; return h; }

struct ShimBitmap { std::vector<uint32_t> px; int w = 0, h = 0; };
inline ShimBitmap*& shimLastBitmapRef() { static ShimBitmap* p = nullptr; return p; }
inline HDC GetDC(void*) { return (HDC)(uintptr_t)1; }
inline int ReleaseDC(void*, HDC) { return 1; }
inline HDC CreateCompatibleDC(HDC) { return (HDC)(uintptr_t)2; }
inline bool DeleteDC(HDC) { return true; }
inline bool DeleteObject(HGDIOBJ o) { if (shimLastBitmapRef() == (ShimBitmap*)o) shimLastBitmapRef() = nullptr; delete (ShimBitmap*)o; return true; }
inline HGDIOBJ SelectObject(HDC, HGDIOBJ o) { return o; }
inline bool GdiFlush() { return true; }
inline HBITMAP CreateDIBSection(HDC, const BITMAPINFO* bi, unsigned, void** bits, void*, unsigned) {
    auto* b = new ShimBitmap();
    b->w = (int)bi->bmiHeader.biWidth;
    b->h = (int)std::labs(bi->bmiHeader.biHeight);
    b->px.assign((size_t)b->w * b->h, 0);
    *bits = b->px.data();
    shimLastBitmapRef() = b;
    return (HBITMAP)b;
}
// The one real adaptation: "screen" = shimScreen() framebuffer.
inline bool BitBlt(HDC, int dx, int dy, int w, int h, HDC, int sx, int sy, unsigned) {
    (void)dx; (void)dy;
    // Destination DIB pointer is not passed to BitBlt in GDI; the shim keeps
    // the last created bitmap here via a thread-local set in SelectObject
    // replacement below. Simpler: cattura creates exactly one DIB, so we
    // stash it in a static when CreateDIBSection ran. See shimLastBitmap.
    ShimBitmap* shimLastBitmap = shimLastBitmapRef();
    if (!shimLastBitmap) return false;
    for (int y = 0; y < h; y++) {
        int yy = std::clamp(sy + y, 0, std::max(0, shimScreenH() - 1));
        for (int x = 0; x < w; x++) {
            int xx = std::clamp(sx + x, 0, std::max(0, shimScreenW() - 1));
            shimLastBitmap->px[(size_t)y * shimLastBitmap->w + x] =
                shimScreen().empty() ? 0xFF202830u : shimScreen()[(size_t)yy * shimScreenW() + xx];
        }
    }
    return true;
}

// --- QPC subset used by liquido::ora ---
struct LARGE_INTEGER { long long QuadPart = 0; };
inline bool QueryPerformanceCounter(LARGE_INTEGER* v) {
    timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts);
    v->QuadPart = (long long)ts.tv_sec * 1000000000LL + ts.tv_nsec;
    return true;
}
inline bool QueryPerformanceFrequency(LARGE_INTEGER* v) { v->QuadPart = 1000000000LL; return true; }
constexpr int FALSE = 0;
constexpr int TRUE = 1;
namespace Microsoft { namespace WRL {
template <typename T> struct ComPtr { T* p = nullptr; T* Get() const { return p; } explicit operator bool() const { return p; } };
} }
