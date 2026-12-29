// "About the program" for a program that has no windows of its own: the same card
// as in the others of the family. Lives in the thread that has called it and takes
// nothing along when it is closed.
#include "plate.h"
#include <shellapi.h>
using namespace plate;

#ifndef PLATE_GUEST  // in a program of its own language there is no C++ library to do this
void *operator new(size_t n) { return calloc(1, n ? n : 1); }
void operator delete(void *p) noexcept { free(p); }
void operator delete(void *p, size_t) noexcept { free(p); }
#endif

/// What it says, already in the language of the program.
struct About { int which; BOOL rtl; const wchar_t *title, *tagline, *version, *licenses, *licenses_file; HWND owner; };

namespace {
const float W = 440, H = 450.5f, HORIZON = 255, MARGIN = 40;  // as kit/About.svelte comes out
enum Id { None, Close, Telegram, Site, Licenses, IDS };

struct Card {
    HWND window = nullptr; float s = 1, strength = 0, lit[IDS] = {}; int over = 0, down = 0, focus = 0; bool keys = false; DWORD last = 0;
    int which; bool rtl; wchar_t text[5][300]; HWND owner; Canvas base, frame; Lettering type; Theme theme;
    struct { float x, y, w, h; } hits[IDS] = {};

    explicit Card(const About &a) : which(a.which), rtl(a.rtl), owner(a.owner), theme(kThemes[a.which]) {
        const wchar_t *all[] = {a.title, a.tagline, a.version, a.licenses, a.licenses_file};
        for (int i = 0; i < 5; i++) lstrcpynW(text[i], all[i], 300);
    }
    Pen pen(Canvas &c) { return Pen{c, type, theme, s, floorf(MARGIN * s), floorf(MARGIN * s), W, rtl}; }
    void hit(int id, float x, float y, float w, float h) { hits[id] = {x, y, w, h}; }
    void ring(const Pen &p, int id) { if (keys && focus == id) p.rim(hits[id].x - 4, hits[id].y - 4, hits[id].w + 8, hits[id].h + 8, 12, theme.sig[2]); }

    void ground() {
        int cw = (int)((W + 2 * MARGIN) * s), ch = (int)((H + 2 * MARGIN) * s);
        base.w = cw; base.h = ch; base.p = (float *)calloc((size_t)cw * ch * 4, sizeof(float));
        Pen p = pen(base); plate::ground(p, W, H, HORIZON, W / 2, 92); p.horizon(HORIZON, 1, W - 1);
        wchar_t file[MAX_PATH]; GetModuleFileNameW(nullptr, file, MAX_PATH);
        icon(base, file, p.X(W / 2 - 46, 92), p.Y(34), 92 * s);
        p.mark(which, W / 2, 146, 25, true);
        p.text(text[1], W / 2, 195, 15, theme.ink, Text, Pen::Middle, W - 40);
        p.text(text[2], W / 2, 219, 14, theme.mute, Text, Pen::Middle);
        p.maker(28, 279, 62);
    }
    void draw() {
        if (!base.p) ground();
        frame.take(base); Pen p = pen(frame);
        hit(Close, W - 46, 14, 32, 32); if (lit[Close] > 0) p.plate(W - 46, 14, 32, 32, 9, fade(theme.rim, 0.78f), lit[Close]);
        p.sign(kCross, W - 46 + 9.5f, 23.5f, 13, mix(theme.mute, theme.ink, lit[Close])); ring(p, Close);
        // both together are as wide as the window
        const wchar_t *tg = L"t.me/Gamer_Centre", *site = L"logo.ua"; const float y = 361, h = 36, in = 52;
        float wt = in + p.wide(tg, 13.5f), ws = in + p.wide(site, 13.5f), more = (W - 56 - 10 - wt - ws) / 2; wt += more; ws += more;
        hit(Telegram, 28, y, wt, h); p.link(kPlane, tg, 28, y, h, lit[Telegram], down == Telegram, 1, wt); ring(p, Telegram);
        hit(Site, 38 + wt, y, ws, h); p.link(kGlobe, site, 38 + wt, y, h, lit[Site], down == Site, 1, ws); ring(p, Site);
        float wl = p.wide(text[3], 13); hit(Licenses, 24, 407.5f, wl + 8, 26);
        p.text(text[3], 28, 420.5f, 13, mix(theme.sig[2], theme.sig[3], lit[Licenses]));
        if (lit[Licenses] > 0) p.box(28, 429.5f, wl, p.hair() / s, theme.sig[3], lit[Licenses]);
        ring(p, Licenses);
    }
    void paint() { draw(); RECT r; GetWindowRect(window, &r); show(window, frame, r.left, r.top, strength); }
    bool live() {
        DWORD now = GetTickCount(); float dt = lo((now - last) / 1000.f, 0.1f); last = now; bool moves = false;
        BOOL still = TRUE; SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &still, 0);
        auto go = [&](float &v, float to, float speed) { if (!still || fabsf(to - v) < 0.004f) { v = to; return; } v += (to - v) * (1 - expf(-dt * speed)); moves = true; };
        go(strength, 1, 14); for (int i = 1; i < IDS; i++) go(lit[i], over == i && (!down || down == i) ? 1.f : 0.f, 22);
        return moves;
    }
    void wake() { last = GetTickCount(); SetTimer(window, 1, 15, nullptr); paint(); }
    int at(LPARAM l) {
        float x = ((short)LOWORD(l) - floorf(MARGIN * s)) / s, y = ((short)HIWORD(l) - floorf(MARGIN * s)) / s; if (rtl) x = W - x;
        for (int i = 1; i < IDS; i++) if (x >= hits[i].x && x < hits[i].x + hits[i].w && y >= hits[i].y && y < hits[i].y + hits[i].h) return i;
        return None;
    }
    void press(int id) {
        if (id == Close) SendMessageW(window, WM_CLOSE, 0, 0);
        else if (id == Telegram || id == Site) ShellExecuteW(nullptr, L"open", id == Telegram ? L"https://t.me/Gamer_Centre" : L"https://logo.ua", nullptr, nullptr, SW_SHOWNORMAL);
        else if (id == Licenses) ShellExecuteW(nullptr, L"open", text[4], nullptr, nullptr, SW_SHOWNORMAL);
    }
} *g = nullptr;

LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    Card *c = g; if (!c || (c->window && c->window != h)) return DefWindowProcW(h, m, w, l);
    switch (m) {
    case WM_TIMER: if (!c->live()) KillTimer(h, 1); c->paint(); return 0;
    case WM_MOUSEMOVE: { int id = c->at(l); if (id != c->over) { c->over = id; c->wake(); } TRACKMOUSEEVENT t = {sizeof t, TME_LEAVE, h, 0}; TrackMouseEvent(&t); return 0; }
    case WM_MOUSELEAVE: if (c->over) { c->over = 0; c->wake(); } return 0;
    case WM_LBUTTONDOWN: { c->keys = false; int id = c->at(l); if (!id) { ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION, 0); return 0; } c->down = id; SetCapture(h); c->wake(); return 0; }
    case WM_LBUTTONUP: { int id = c->at(l), was = c->down; c->down = 0; ReleaseCapture(); c->wake(); if (id && id == was) c->press(id); return 0; }
    case WM_SETCURSOR: SetCursor(LoadCursorW(nullptr, (LPCWSTR)IDC_ARROW)); return TRUE;
    case WM_KEYDOWN:
        if (w == VK_ESCAPE) SendMessageW(h, WM_CLOSE, 0, 0);
        else if (w == VK_TAB) { c->keys = true; c->focus = GetKeyState(VK_SHIFT) < 0 ? (c->focus + IDS - 3) % (IDS - 1) + 1 : c->focus % (IDS - 1) + 1; c->wake(); }
        else if ((w == VK_RETURN || w == VK_SPACE) && c->focus) c->press(c->focus);
        return 0;
    // the window it belongs to waits meanwhile, and has to be awake again before this one goes, or another program would come to the front
    case WM_CLOSE: if (c->owner) EnableWindow(c->owner, TRUE); DestroyWindow(h); return 0;
    case WM_DESTROY: g = nullptr; delete c; return 0;
    }
    return DefWindowProcW(h, m, w, l);
}
}  // namespace

extern "C" void plate_about(const About *about, float scale) {
    if (g) { SetForegroundWindow(g->window); return; }
    HINSTANCE self = GetModuleHandleW(nullptr); static bool known = false;
    if (!known) {
        known = true; WNDCLASSEXW c = {}; c.cbSize = sizeof c; c.lpfnWndProc = proc; c.hInstance = self; c.lpszClassName = L"PlateAbout"; c.hCursor = LoadCursorW(nullptr, (LPCWSTR)IDC_ARROW);
        wchar_t file[MAX_PATH]; GetModuleFileNameW(nullptr, file, MAX_PATH); ExtractIconExW(file, 0, &c.hIcon, &c.hIconSm, 1); RegisterClassExW(&c);
    }
    Card *c = new Card(*about); c->s = scale; g = c;
    int cw = (int)((W + 2 * MARGIN) * scale), ch = (int)((H + 2 * MARGIN) * scale);
    // in the middle of the window that has opened it, or else of the screen where the mouse is
    HWND owner = about->owner; POINT p = {}; GetCursorPos(&p); MONITORINFO m = {}; m.cbSize = sizeof m;
    GetMonitorInfoW(owner ? MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) : MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &m); RECT a = m.rcWork, r = a; if (owner) GetWindowRect(owner, &r);
    int x = (r.left + r.right - cw) / 2, y = (r.top + r.bottom - ch) / 2, edge = (int)(MARGIN * scale);
    if (owner) { if (x + cw > a.right + edge) x = a.right + edge - cw; if (x < a.left - edge) x = a.left - edge; if (y + ch > a.bottom + edge) y = a.bottom + edge - ch; if (y < a.top - edge) y = a.top - edge; }
    HWND window = CreateWindowExW(WS_EX_LAYERED | (owner ? 0 : WS_EX_APPWINDOW), L"PlateAbout", about->title, WS_POPUP | WS_SYSMENU, x, y, cw, ch, owner, nullptr, self, nullptr);
    if (!window) { g = nullptr; delete c; return; }
    if (owner) EnableWindow(owner, FALSE);
    c->window = window; c->paint(); ShowWindow(window, SW_SHOW); SetForegroundWindow(window); c->wake();
}
