// A small painter for windows that have no browser in them: the installers and
// SYNQ. It knows flat shapes with cut corners, light, blur and the letters of the
// family, and asks nothing of the system but its fonts. No library, no exceptions.
#pragma once
#ifndef UNICODE
#define UNICODE
#endif
#ifndef _UNICODE
#define _UNICODE
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include "shapes.h"
#include "themes.h"

namespace plate {

// ---------------------------------------------------------------- numbers

static inline float lo(float a, float b) { return a < b ? a : b; }
static inline float hi(float a, float b) { return a > b ? a : b; }
static inline float in01(float v) { return v < 0 ? 0 : v > 1 ? 1 : v; }
static inline float mix(float a, float b, float k) { return a + (b - a) * k; }
/// Quick at first, then settling.
static inline float ease(float k) { k = 1 - in01(k); return 1 - k * k * k; }

struct Colour { float r, g, b, a; };
static inline Colour rgb(unsigned v, float a = 1) { return {(v >> 16 & 255) / 255.f, (v >> 8 & 255) / 255.f, (v & 255) / 255.f, a}; }
static inline Colour mix(Colour a, Colour b, float k) { return {mix(a.r, b.r, k), mix(a.g, b.g, k), mix(a.b, b.b, k), mix(a.a, b.a, k)}; }
static inline Colour fade(Colour c, float k) { c.a *= k; return c; }

/// Memory that is given back when the block ends.
template <class T> struct Block {
    T *p; size_t n;
    explicit Block(size_t n) : p((T *)calloc(n ? n : 1, sizeof(T))), n(n) {}
    ~Block() { free(p); }
    Block(const Block &) = delete;
    Block &operator=(const Block &) = delete;
    T &operator[](size_t i) { return p[i]; }
};

// ---------------------------------------------------------------- paint

struct Stop { float at; Colour c; };
/// One colour, or light along a line, or around a point. Places are in pixels.
struct Paint {
    enum Kind { Flat, Line, Round } kind;
    Colour c;
    float x, y, dx, dy, rx, ry;
    Stop s[5]; int n;

    Paint(Colour c) : kind(Flat), c(c), x(0), y(0), dx(0), dy(0), rx(1), ry(1), n(0) {}
    static Paint line(float x0, float y0, float x1, float y1) {
        Paint p({0, 0, 0, 0}); p.kind = Line; p.x = x0; p.y = y0;
        float l = (x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0);
        p.dx = (x1 - x0) / l; p.dy = (y1 - y0) / l; return p;
    }
    static Paint round(float x, float y, float rx, float ry) { Paint p({0, 0, 0, 0}); p.kind = Round; p.x = x; p.y = y; p.rx = rx; p.ry = ry; return p; }
    Paint &stop(float at, Colour c) { if (n < 5) s[n++] = {at, c}; return *this; }

    Colour at(float px, float py) const {
        if (kind == Flat) return c;
        float k = kind == Line ? (px - x) * dx + (py - y) * dy : sqrtf((px - x) / rx * ((px - x) / rx) + (py - y) / ry * ((py - y) / ry));
        if (k <= s[0].at) return s[0].c;
        for (int i = 1; i < n; i++) if (k < s[i].at) {
            // mixed with their strength taken in, or a light that goes out would turn grey on its way
            float t = (k - s[i - 1].at) / (s[i].at - s[i - 1].at);
            const Colour &a = s[i - 1].c, &b = s[i].c;
            float al = mix(a.a, b.a, t);
            if (al <= 0) return {0, 0, 0, 0};
            return {mix(a.r * a.a, b.r * b.a, t) / al, mix(a.g * a.a, b.g * b.a, t) / al, mix(a.b * a.a, b.b * b.a, t) / al, al};
        }
        return s[n - 1].c;
    }
};

// ---------------------------------------------------------------- outlines

struct Outline {
    enum { MOST = 1400 };
    float x[MOST], y[MOST]; int n = 0;
    int ends[80]; int count = 0;
    void to(float px, float py) { if (n < MOST) { x[n] = px; y[n++] = py; } }
    void close() { if (count < 80) ends[count++] = n; }

    /// A plate with two corners cut: where a line of text begins and where it ends.
    /// `back`: turned around, as a hole or for the rim.
    Outline &cut(float l, float t, float w, float h, float c, bool flip, bool back = false) {
        float r = l + w, b = t + h, px[6], py[6];
        if (!flip) { float a[] = {l + c, r, r, r - c, l, l}, e[] = {t, t, b - c, b, b, t + c}; memcpy(px, a, sizeof a); memcpy(py, e, sizeof e); }
        else { float a[] = {l, r - c, r, r, l + c, l}, e[] = {t, t, t + c, b, b, b - c}; memcpy(px, a, sizeof a); memcpy(py, e, sizeof e); }
        for (int i = 0; i < 6; i++) to(px[back ? 5 - i : i], py[back ? 5 - i : i]);
        close(); return *this;
    }
    Outline &box(float l, float t, float w, float h) { to(l, t); to(l + w, t); to(l + w, t + h); to(l, t + h); close(); return *this; }
    /// Only the edge of a plate.
    Outline &rim(float l, float t, float w, float h, float c, bool flip, float thick) {
        cut(l, t, w, h, c, flip);
        return cut(l + thick, t + thick, w - 2 * thick, h - 2 * thick, hi(0, c - thick * 0.586f), flip, true);
    }
    Outline &shape(const short *d, float px, float py, float k) {
        for (;; d++) {
            if (*d == -32768) { close(); return *this; }
            if (*d == 32767) { close(); continue; }
            to(px + d[0] * k / 100, py + d[1] * k / 100); d++;
        }
    }
};

/// How much of each pixel something covers.
struct Mask {
    int x = 0, y = 0, w = 0, h = 0; float *p = nullptr;
    Mask() {}
    Mask(int x, int y, int w, int h) : x(x), y(y), w(w > 0 ? w : 0), h(h > 0 ? h : 0) { p = (float *)calloc((size_t)this->w * this->h + 1, sizeof(float)); }
    ~Mask() { free(p); }
    Mask(const Mask &) = delete;
    Mask &operator=(const Mask &) = delete;

    /// Three plain averages in a row are as good as a bell.
    void blur(float radius) {
        int r = (int)(radius / 2 + 0.5f); if (r < 1 || !w || !h) return;
        int most = w > h ? w : h; Block<float> line(most);
        for (int pass = 0; pass < 3; pass++) {
            for (int j = 0; j < h; j++) average(p + (size_t)j * w, 1, w, r, line.p);
            for (int i = 0; i < w; i++) average(p + i, w, h, r, line.p);
        }
    }
private:
    static void average(float *v, int step, int n, int r, float *line) {
        for (int i = 0; i < n; i++) line[i] = v[(size_t)i * step];
        float sum = 0, k = 1.f / (2 * r + 1);
        for (int i = -r; i <= r; i++) if (i >= 0 && i < n) sum += line[i];
        for (int i = 0; i < n; i++) {
            v[(size_t)i * step] = sum * k;
            if (i + r + 1 < n) sum += line[i + r + 1];
            if (i - r >= 0) sum -= line[i - r];
        }
    }
};

/// Exact cover of an outline: every edge adds its area to the right of it.
static void cover(const Outline &o, Mask &m) {
    if (!m.w || !m.h) return;
    int wide = m.w + 2; Block<float> acc((size_t)wide * m.h);
    int from = 0;
    for (int c = 0; c < o.count; c++) {
        int to = o.ends[c];
        for (int i = from; i < to; i++) {
            int j = i + 1 < to ? i + 1 : from;
            float x0 = o.x[i] - m.x, y0 = o.y[i] - m.y, x1 = o.x[j] - m.x, y1 = o.y[j] - m.y;
            if (y0 == y1) continue;
            float sign = 1;
            if (y0 > y1) { float t = x0; x0 = x1; x1 = t; t = y0; y0 = y1; y1 = t; sign = -1; }
            float slope = (x1 - x0) / (y1 - y0);
            if (y0 < 0) { x0 -= y0 * slope; y0 = 0; }
            float end = lo(y1, (float)m.h);
            for (int row = (int)y0; row < m.h && row < end; row++) {
                float a = hi(y0, (float)row), b = lo(end, (float)row + 1); if (b <= a) continue;
                float xa = x0 + (a - y0) * slope, xb = x0 + (b - y0) * slope, d = (b - a) * sign;
                float l = lo(hi(lo(xa, xb), 0), (float)m.w), r = lo(hi(hi(xa, xb), 0), (float)m.w);
                float *line = acc.p + (size_t)row * wide;
                int il = (int)l, ir = (int)ceilf(r);
                if (ir <= il + 1) {
                    float k = 0.5f * (l + r) - il;
                    line[il] += d * (1 - k); line[il + 1] += d * k;
                } else {
                    float s = 1 / (r - l), f = l - il, a0 = 0.5f * s * (1 - f) * (1 - f), g = r - ir + 1, am = 0.5f * s * g * g;
                    line[il] += d * a0;
                    if (ir == il + 2) line[il + 1] += d * (1 - a0 - am);
                    else {
                        float a1 = s * (1.5f - f); line[il + 1] += d * (a1 - a0);
                        for (int i2 = il + 2; i2 < ir - 1; i2++) line[i2] += d * s;
                        float a2 = a1 + (ir - il - 3) * s; line[ir - 1] += d * (1 - a2 - am);
                    }
                    line[ir] += d * am;
                }
            }
        }
        from = to;
    }
    for (int j = 0; j < m.h; j++) {
        float sum = 0; float *line = acc.p + (size_t)j * wide, *out = m.p + (size_t)j * m.w;
        for (int i = 0; i < m.w; i++) { sum += line[i]; out[i] = in01(fabsf(sum)); }
    }
}

// ---------------------------------------------------------------- the picture

struct Canvas {
    int w = 0, h = 0; float *p = nullptr;  // red, green, blue, strength; already multiplied
    Canvas() {}
    Canvas(int w, int h) : w(w), h(h) { p = (float *)calloc((size_t)w * h * 4, sizeof(float)); }
    ~Canvas() { free(p); }
    Canvas(const Canvas &) = delete;
    Canvas &operator=(const Canvas &) = delete;
    void take(const Canvas &o) { if (w != o.w || h != o.h) { free(p); w = o.w; h = o.h; p = (float *)malloc((size_t)w * h * 16); } memcpy(p, o.p, (size_t)w * h * 16); }

    void put(int x, int y, const Colour &c, float k) {
        k *= c.a; if (k <= 0) return;
        float *q = p + ((size_t)y * w + x) * 4, u = 1 - k;
        q[0] = c.r * k + q[0] * u; q[1] = c.g * k + q[1] * u; q[2] = c.b * k + q[2] * u; q[3] = k + q[3] * u;
    }
    /// Lays paint through a mask; `within` cuts it to another one.
    void lay(const Mask &m, const Paint &paint, float strength = 1, const Mask *within = nullptr) {
        int x0 = m.x < 0 ? 0 : m.x, y0 = m.y < 0 ? 0 : m.y, x1 = m.x + m.w > w ? w : m.x + m.w, y1 = m.y + m.h > h ? h : m.y + m.h;
        for (int y = y0; y < y1; y++) for (int x = x0; x < x1; x++) {
            float k = m.p[(size_t)(y - m.y) * m.w + x - m.x] * strength; if (k <= 0.0005f) continue;
            if (within) {
                int i = x - within->x, j = y - within->y;
                if (i < 0 || j < 0 || i >= within->w || j >= within->h) continue;
                k *= within->p[(size_t)j * within->w + i];
            }
            put(x, y, paint.at(x + 0.5f, y + 0.5f), k);
        }
    }
    void fill(const Outline &o, const Paint &paint, float strength = 1, const Mask *within = nullptr) {
        if (!o.n || strength <= 0) return;
        float l = 1e9, t = 1e9, r = -1e9, b = -1e9;
        for (int i = 0; i < o.n; i++) { l = lo(l, o.x[i]); r = hi(r, o.x[i]); t = lo(t, o.y[i]); b = hi(b, o.y[i]); }
        int x0 = (int)hi(0, floorf(l)), y0 = (int)hi(0, floorf(t)), x1 = (int)lo((float)w, ceilf(r)), y1 = (int)lo((float)h, ceilf(b));
        if (x1 <= x0 || y1 <= y0) return;
        Mask m(x0, y0, x1 - x0, y1 - y0); cover(o, m); lay(m, paint, strength, within);
    }
    /// Light, or shade, around something.
    void glow(const Outline &o, Colour c, float radius, float dx = 0, float dy = 0, float grow = 0, const Mask *without = nullptr) {
        float l = 1e9, t = 1e9, r = -1e9, b = -1e9;
        for (int i = 0; i < o.n; i++) { l = lo(l, o.x[i]); r = hi(r, o.x[i]); t = lo(t, o.y[i]); b = hi(b, o.y[i]); }
        int e = (int)(radius * 1.7f) + 2;
        Mask m((int)floorf(l) - e, (int)floorf(t) - e, (int)ceilf(r - l) + 2 * e + 1, (int)ceilf(b - t) + 2 * e + 1);
        cover(o, m); m.blur(radius * 0.72f); m.x += (int)dx; m.y += (int)dy; (void)grow;
        if (without) for (int y = 0; y < m.h; y++) for (int x = 0; x < m.w; x++) {
            int i = x + m.x - without->x, j = y + m.y - without->y;
            if (i >= 0 && j >= 0 && i < without->w && j < without->h) m.p[(size_t)y * m.w + x] *= 1 - without->p[(size_t)j * without->w + i];
        }
        lay(m, Paint(c));
    }
    /// Pixels as Windows wants them. The dark tones are so close to each other that
    /// a little noise is needed, or they would show steps.
    void bytes(unsigned *out, float strength = 1) const {
        unsigned seed = 0x9e3779b9;
        for (size_t i = 0, n = (size_t)w * h; i < n; i++) {
            const float *q = p + i * 4;
            float a = q[3] * strength;
            if (a <= 0) { out[i] = 0; continue; }
            seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
            float d = ((seed & 0xffff) + (seed >> 16)) / 65536.f - 1;  // -1…1, mostly near 0
            int A = (int)(a * 255 + 0.5f); int v[3];
            for (int k = 0; k < 3; k++) { int c = (int)(q[k] * strength * 255 + 0.5f + (A == 255 ? d * 0.5f : 0)); v[k] = c < 0 ? 0 : c > A ? A : c; }
            out[i] = (unsigned)A << 24 | v[0] << 16 | v[1] << 8 | v[2];
        }
    }
};

// ---------------------------------------------------------------- letters

enum Face { Text, Title };
static const wchar_t *kFaces[2] = {L"Plate Text", L"Plate Title"};
static inline void load_letters(const void *text, DWORD text_size, const void *title, DWORD title_size) {
    DWORD n = 0; AddFontMemResourceEx((void *)text, text_size, nullptr, &n); AddFontMemResourceEx((void *)title, title_size, nullptr, &n);
}

/// Letters drawn once stay drawn: a window says the same things in every frame.
struct Lettering {
    static constexpr int MOST = 40, FINER = 4;
    struct Line { unsigned key; Mask *m; int height; unsigned used; } lines[MOST] = {};
    unsigned clock = 0;
    ~Lettering() { clear(); }
    void clear() { for (Line &l : lines) { delete l.m; l = {}; } }

    /// Never wider than `limit`; what does not fit gets a second line when `wrap` is set.
    const Mask &draw(const wchar_t *s, float size, Face face, bool rtl, float limit, bool wrap = false) {
        unsigned key = 2166136261u;
        for (const wchar_t *c = s; *c; c++) key = (key ^ *c) * 16777619u;
        const unsigned more[] = {(unsigned)(size * 16), (unsigned)face, (unsigned)rtl, (unsigned)limit, (unsigned)wrap};
        for (unsigned v : more) key = (key ^ (v + 0x9e37u)) * 16777619u;
        Line *slot = lines;
        for (Line &l : lines) {
            if (l.m && l.key == key) { l.used = ++clock; return *l.m; }
            if (l.used < slot->used) slot = &l;
        }
        delete slot->m; slot->m = make(s, size, face, rtl, limit, wrap); slot->key = key; slot->used = ++clock;
        return *slot->m;
    }

private:
    static Mask *make(const wchar_t *s, float size, Face face, bool rtl, float limit, bool wrap) {
        auto font = [&](const wchar_t *name, int weight) {
            return CreateFontW(-(int)(size * FINER + 0.5f), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, name);
        };
        HDC dc = CreateCompatibleDC(nullptr); HFONT f = font(kFaces[face], 400); HGDIOBJ before = SelectObject(dc, f);
        int n = lstrlenW(s);
        Block<WORD> glyphs(n + 1);
        bool strange = GetGlyphIndicesW(dc, s, n, glyphs.p, GGI_MARK_NONEXISTING_GLYPHS) == GDI_ERROR;
        for (int i = 0; i < n; i++) if (glyphs[i] == 0xffff && !(s[i] >= 0x2066 && s[i] <= 0x2069) && s[i] != L'\n') strange = true;
        if (strange) { SelectObject(dc, before); DeleteObject(f); f = font(L"Segoe UI", face == Title ? 600 : 400); SelectObject(dc, f); }
        UINT how = DT_NOPREFIX | (rtl ? DT_RTLREADING | DT_RIGHT : 0) | (wrap ? DT_WORDBREAK : DT_SINGLELINE | DT_END_ELLIPSIS);
        RECT r = {0, 0, (LONG)(limit * FINER), 0};
        DrawTextW(dc, s, n, &r, (how & ~DT_END_ELLIPSIS) | DT_CALCRECT);
        int width = (int)ceilf(lo((float)(r.right - r.left) / FINER, limit)) + 2, height = (int)ceilf((float)(r.bottom - r.top) / FINER);
        BITMAPINFO bi = {}; bi.bmiHeader.biSize = sizeof bi.bmiHeader; bi.bmiHeader.biWidth = width * FINER; bi.bmiHeader.biHeight = -height * FINER; bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32;
        unsigned *px = nullptr; HBITMAP bm = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, (void **)&px, nullptr, 0);
        Mask *m = new_mask(width, height);
        if (bm) {
            HGDIOBJ old = SelectObject(dc, bm); SetBkMode(dc, TRANSPARENT); SetTextColor(dc, 0xffffff);
            RECT to = {0, 0, width * FINER, height * FINER}; DrawTextW(dc, s, n, &to, how); GdiFlush();
            for (int y = 0; y < height; y++) for (int x = 0; x < width; x++) {
                unsigned sum = 0;
                for (int j = 0; j < FINER; j++) for (int i = 0; i < FINER; i++) sum += px[(size_t)(y * FINER + j) * width * FINER + x * FINER + i] >> 8 & 255;
                m->p[(size_t)y * width + x] = sum / (255.f * FINER * FINER);
            }
            SelectObject(dc, old); DeleteObject(bm);
        }
        SelectObject(dc, before); DeleteObject(f); DeleteDC(dc);
        return m;
    }
    static Mask *new_mask(int w, int h) { return new Mask(0, 0, w, h); }
};

// ---------------------------------------------------------------- pictures

/// The icon of a program, straight from its file, at the size it is wanted.
static void icon(Canvas &c, const wchar_t *file, float x, float y, float size) {
    HICON ic = nullptr; UINT id = 0;
    if (PrivateExtractIconsW(file, 0, 256, 256, &ic, &id, 1, 0) == 0 || !ic) return;
    ICONINFO about = {}; if (!GetIconInfo(ic, &about)) { DestroyIcon(ic); return; }
    constexpr int N = 256; Block<unsigned> px(N * N);
    BITMAPINFO bi = {}; bi.bmiHeader.biSize = sizeof bi.bmiHeader; bi.bmiHeader.biWidth = N; bi.bmiHeader.biHeight = -N; bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32;
    HDC dc = GetDC(nullptr); GetDIBits(dc, about.hbmColor, 0, N, px.p, &bi, DIB_RGB_COLORS); ReleaseDC(nullptr, dc);
    DeleteObject(about.hbmColor); DeleteObject(about.hbmMask); DestroyIcon(ic);
    // every pixel is the average of all it stands for
    float k = N / size; int x0 = (int)floorf(x), y0 = (int)floorf(y), n = (int)ceilf(size) + 1;
    for (int j = 0; j < n; j++) for (int i = 0; i < n; i++) {
        float l = (x0 + i - x) * k, t = (y0 + j - y) * k, r = l + k, b = t + k, s[4] = {0, 0, 0, 0}, sum = 0;
        for (int v = (int)floorf(t); v < b; v++) for (int u = (int)floorf(l); u < r; u++) {
            float part = (lo(u + 1.f, r) - hi((float)u, l)) * (lo(v + 1.f, b) - hi((float)v, t)); sum += part;
            if (u < 0 || v < 0 || u >= N || v >= N) continue;
            unsigned q = px[(size_t)v * N + u]; float a = (q >> 24) / 255.f;
            s[0] += (q >> 16 & 255) / 255.f * a * part; s[1] += (q >> 8 & 255) / 255.f * a * part; s[2] += (q & 255) / 255.f * a * part; s[3] += a * part;
        }
        int px0 = x0 + i, py0 = y0 + j; float a = s[3] / sum;
        if (a <= 0 || px0 < 0 || py0 < 0 || px0 >= c.w || py0 >= c.h) continue;
        c.put(px0, py0, {s[0] / s[3], s[1] / s[3], s[2] / s[3], 1}, a);
    }
}

/// Shows a picture with soft edges as the window itself.
static void show(HWND window, const Canvas &c, int x, int y, float strength) {
    BITMAPINFO bi = {}; bi.bmiHeader.biSize = sizeof bi.bmiHeader; bi.bmiHeader.biWidth = c.w; bi.bmiHeader.biHeight = -c.h; bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32;
    HDC dc = CreateCompatibleDC(nullptr); unsigned *px = nullptr; HBITMAP bm = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, (void **)&px, nullptr, 0);
    if (bm) {
        c.bytes(px); HGDIOBJ old = SelectObject(dc, bm);
        POINT at = {x, y}, zero = {0, 0}; SIZE size = {c.w, c.h}; BLENDFUNCTION blend = {AC_SRC_OVER, 0, (BYTE)(in01(strength) * 255 + 0.5f), AC_SRC_ALPHA};
        UpdateLayeredWindow(window, nullptr, &at, &size, dc, &zero, 0, &blend, ULW_ALPHA);
        SelectObject(dc, old); DeleteObject(bm);
    }
    DeleteDC(dc);
}

// ---------------------------------------------------------------- the family

struct Theme {
    Colour ink, mute, dim, major, line, track, hole, deep, panel, facet[4], rim, sig[4], horizon, go, go_deep, on_go;
    explicit Theme(const unsigned *v) {
        Colour *all[] = {&hole, &deep, &panel, &facet[0], &facet[1], &facet[2], &facet[3], &rim, &line, &major, &track, &dim, &mute, &ink, &sig[0], &sig[1], &sig[2], &sig[3], &horizon, &go, &go_deep, &on_go};
        for (unsigned i = 0; i < sizeof all / sizeof *all; i++) *all[i] = rgb(v[i]);
    }
};
static const Colour kWhite = {1, 1, 1, 1}, kDanger = rgb(0xff6a5e), kDangerDeep = rgb(0xd93a2e);

/// Draws in the units of the design; `s` is how many pixels one of them has. In
/// Hebrew the whole window is turned around, `width` is that of the window.
struct Pen {
    Canvas &c; Lettering &type; const Theme &t; float s, mx, my, width; bool rtl;

    float X(float x, float w = 0) const { return mx + (rtl ? width - x - w : x) * s; }
    float Y(float y) const { return my + y * s; }
    float hair() const { return hi(1, floorf(s + 0.25f)); }

    void plate(float x, float y, float w, float h, float cut, const Paint &p, float k = 1) const { Outline o; o.cut(X(x, w), Y(y), w * s, h * s, cut * s, rtl); c.fill(o, p, k); }
    void rim(float x, float y, float w, float h, float cut, const Paint &p, float k = 1) const { Outline o; o.rim(X(x, w), Y(y), w * s, h * s, cut * s, rtl, hair()); c.fill(o, p, k); }
    void box(float x, float y, float w, float h, const Paint &p, float k = 1) const { Outline o; o.box(X(x, w), Y(y), w * s, h * s); c.fill(o, p, k); }
    /// A sign that fills a box of its own; signs are not turned around.
    void sign(const short *d, float x, float y, float size, const Paint &p, float k = 1) const { Outline *o = new Outline; o->shape(d, X(x, size), Y(y), size * s / 100); c.fill(*o, p, k); delete o; }

    float wide(const wchar_t *text, float size, Face face = Text) const { return (type.draw(text, size * s, face, rtl, 4000 * s).w - 2) / s; }
    /// Where the line begins, or its middle, or its end.
    enum Hold { Start, Middle, End };
    /// `y` is the middle of the line. Returns how wide it came out.
    float text(const wchar_t *text, float x, float y, float size, const Paint &p, Face face = Text, Hold hold = Start, float limit = 4000, float k = 1, bool wrap = false) const {
        const Mask &m = type.draw(text, size * s, face, rtl, limit * s, wrap);
        float w = m.w / s, left = hold == Start ? x : hold == Middle ? x - w / 2 : x - w;
        Mask &at = const_cast<Mask &>(m);
        at.x = (int)floorf(X(left, w) + 0.5f); at.y = (int)floorf(Y(y) - m.h / 2.f + 0.5f);
        c.lay(m, p, k); return w - 2 / s;
    }
    /// The name of the program, `h` high; `x` is its start or, with `middle`, its middle.
    void mark(int which, float x, float y, float h, bool middle = false, float k = 1) const {
        const Wordmark &m = kMarks[which]; float z = h / 20, w = m.width * z, left = middle ? x - w / 2 : x;
        Outline *o = new Outline; o->shape(m.plain, X(left, w), Y(y), z * s); c.fill(*o, t.ink, k); delete o;
        o = new Outline; o->shape(m.lit, X(left, w), Y(y), z * s); c.fill(*o, t.sig[2], k); delete o;
        if (m.tail) { o = new Outline; o->shape(m.tail, X(left, w), Y(y), z * s); c.fill(*o, kWhite, k); delete o; }
    }
    /// The line of the horizon, lit in its middle.
    void horizon(float y, float x0, float x1, float k = 1) const {
        Paint p = Paint::line(X(x0), 0, X(x1), 0); p.stop(0, t.line).stop(0.5f, t.horizon).stop(1, t.line);
        Outline o; o.box(lo(X(x0), X(x1)), floorf(Y(y)), fabsf(X(x1) - X(x0)), hair()); c.fill(o, p, k);
    }
    /// The main button: two facets of flat colour. `lit` from 0 to 1 when somebody points at it.
    void go(float x, float y, float w, float h, float lit, bool pressed, bool danger = false, float k = 1) const {
        Colour a = danger ? kDangerDeep : t.go, b = danger ? mix(kDangerDeep, t.hole, 0.2f) : t.go_deep;
        Outline o; o.cut(X(x, w), Y(y), w * s, h * s, 11 * s, rtl);
        if (lit > 0) { Mask m((int)X(x, w) - 1, (int)Y(y) - 1, (int)(w * s) + 3, (int)(h * s) + 3); cover(o, m); c.glow(o, fade(a, 0.62f * lit * k), 16 * s, 0, 0, 0, &m); }
        c.fill(o, pressed ? b : a, k);
        if (!pressed) {
            Mask m((int)X(x, w) - 1, (int)Y(y) - 1, (int)(w * s) + 3, (int)(h * s) + 3); cover(o, m);
            // the second facet leans like the figures on the panel
            float at = x + w * 0.63f, lean = h * 0.43f; Outline q;
            q.to(X(at + lean), Y(y) - 1); q.to(X(x + w + 2), Y(y) - 1); q.to(X(x + w + 2), Y(y + h) + 1); q.to(X(at - lean), Y(y + h) + 1); q.close();
            c.fill(q, b, k, &m);
        }
    }
    void outline(float x, float y, float w, float h, float lit, bool pressed, float k = 1) const {
        if (lit > 0 || pressed) plate(x, y, w, h, 9, fade(t.facet[3], pressed ? 1 : 0.52f * lit), k);
        rim(x, y, w, h, 9, mix(t.dim, t.sig[2], pressed ? 1 : lit), k);
    }
    /// The slanted switch, 50 wide and 22 high.
    void toggle(float x, float y, float on, float lit, float k = 1) const {
        const float w = 50, h = 22, q = 9.2f;
        auto slant = [&](Outline &o, float l, float r, float in, bool back) {
            float pts[4][2] = {{l + q + in * 1.25f - 0, y + in}, {r - in * 0.85f, y + in}, {r - q - in * 1.25f, y + h - in}, {l + in * 0.85f, y + h - in}};
            for (int i = 0; i < 4; i++) { int j = back ? 3 - i : i; o.to(X(pts[j][0]), Y(pts[j][1])); } o.close();
        };
        Outline body; slant(body, x, x + w, 0, false);
        if (on > 0) { c.glow(body, fade(t.sig[1], 0.42f * on * k), 9 * s); c.fill(body, t.go, on * k); }
        Outline edge; slant(edge, x, x + w, 0, false); slant(edge, x, x + w, hair() / s, true);
        c.fill(edge, mix(t.major, t.sig[2], lit), (1 - on) * k);
        float kx = mix(x + 5.4f, x + 24.4f, on); Outline knob;
        const float kq = q * 0.62f, kw = 19.6f, top = y + 5, kh = h - 10;
        knob.to(X(kx + kq), Y(top)); knob.to(X(kx + kw), Y(top)); knob.to(X(kx + kw - kq), Y(top + kh)); knob.to(X(kx), Y(top + kh)); knob.close();
        c.fill(knob, mix(t.mute, t.on_go, on), k);
    }

    /// The large facets behind everything, that meet in one point, as in the sheets of the windows.
    void facets(const Mask &within, float w, float h) const {
        const float cx = X(w * 0.64f), cy = Y(h * 0.44f), away = (w + h) * 2 * s;
        const float at[] = {0, 46, 96, 142, 198, 250, 292, 326, 360};
        const Colour deep = mix(t.facet[0], t.hole, 0.4f);
        const Colour all[] = {t.facet[0], deep, t.facet[1], t.facet[2], t.facet[1], t.facet[2], t.facet[1], t.facet[0]};
        for (int i = 0; i < 8; i++) {
            Outline o; o.to(cx, cy);
            for (int j = 0; j <= 4; j++) {
                float a = (24 + mix(at[i], at[i + 1] + 0.12f, j / 4.f)) * 3.14159265f / 180;
                o.to(cx + (rtl ? -1 : 1) * sinf(a) * away, cy - cosf(a) * away);
            }
            o.close(); c.fill(o, all[i], 1, &within);
        }
    }

    /// The strip of the maker, on the band below the horizon; `x` and `right` are its sides.
    void maker(float x, float y, float size = 56, float k = 1) const {
        sign(kGc, x, y, size, kWhite, k);
        text(L"Gamer Centre", x + size + 17, y + size / 2, 20, t.ink, Title, Start, 4000, k);
    }
    /// A link that looks like a button, with its sign; returns its width.
    float link(const short *d, const wchar_t *label, float x, float y, float h, float lit, bool pressed, float k = 1, float w = 0) const {
        const float in = 14, gap = 8, z = 16; float all = in + z + gap + wide(label, 13.5f) + in; if (w <= 0) w = all;
        float from = x + (w - all) / 2;
        outline(x, y, w, h, lit, pressed, k); sign(d, from + in, y + (h - z) / 2, z, t.ink, k);
        text(label, from + in + z + gap, y + h / 2, 13.5f, t.ink, Text, Start, 4000, k);
        return w;
    }
};

/// The window itself: shade, facets, light in its sky, the horizon and the band below it.
static void ground(const Pen &p, float w, float h, float horizon, float sun_x, float sun_y, float cut = 24) {
    const Theme &t = p.t; Outline o; o.cut(p.X(0, w), p.Y(0), w * p.s, h * p.s, cut * p.s, p.rtl);
    Mask in((int)p.mx - 2, (int)p.my - 2, (int)(w * p.s) + 5, (int)(h * p.s) + 5); cover(o, in);
    p.c.glow(o, {0, 0, 0, 0.66f}, 26 * p.s, 0, 9 * p.s, 0, &in);
    p.c.fill(o, t.line);  // the edge
    Outline inner; float e = p.hair(); inner.cut(p.X(0, w) + e, p.Y(0) + e, w * p.s - 2 * e, h * p.s - 2 * e, cut * p.s - e * 0.586f, p.rtl);
    Mask body(in.x, in.y, in.w, in.h); cover(inner, body);
    p.facets(body, w, h);
    Paint veil = Paint::line(0, p.Y(0), 0, p.Y(h)); veil.stop(0, fade(t.panel, 0.2f)).stop(0.62f, t.panel); p.c.fill(inner, veil, 1, &body);
    Paint sun = Paint::round(p.X(sun_x), p.Y(sun_y), w * 0.5f * p.s, horizon * 0.86f * p.s); sun.stop(0, fade(t.sig[0], 0.34f)).stop(1, fade(t.sig[0], 0)); p.c.fill(inner, sun, 1, &body);
    // the band below, with the light of the horizon in it
    Outline band; band.box(p.X(0, w), p.Y(horizon), w * p.s, (h - horizon) * p.s);
    Paint dark = Paint::line(0, p.Y(horizon), 0, p.Y(h)); dark.stop(0, t.deep).stop(1, t.hole); p.c.fill(band, dark, 1, &body);
    Paint light = Paint::round(p.X(w / 2), p.Y(horizon), w * 0.62f * p.s, (h - horizon) * 1.7f * p.s);
    light.stop(0, t.facet[3]).stop(0.46f, fade(t.facet[1], 0.6f)).stop(0.74f, fade(t.facet[1], 0)); p.c.fill(band, light, 1, &body);
    // a bright line along the upper edge
    Outline top; top.box(p.X(0, w), p.Y(0), w * p.s, e);
    Paint beam = Paint::line(p.X(0), 0, p.X(w), 0); beam.stop(0.04f, fade(t.horizon, 0)).stop(0.46f, t.horizon).stop(0.96f, fade(t.horizon, 0)); p.c.fill(top, beam, 1, &in);
}

}  // namespace plate
