// The one window of all our installers. NSIS copies the files and writes the
// registry; everything that is seen is drawn here, in a thread of its own.
//
//   gc::start "app=torq|version=2.1.0|mode=install|lang=en|desktop=1"   waits for the answer
//       pushes the switch (0 or 1), the language and "go" or "leave"
//   gc::step 40          so much is done
//   gc::busy             nobody knows how long this takes: a component of Windows is fetched
//   gc::done             ready; waits, and pushes "open" or "leave"
//   gc::fail files       what went wrong (files, webview, start, need); waits, and pushes "again" or "leave"
//   gc::stop "C:\…\x.exe" 1    makes a running program leave: 1 asks it first, 0 only ends it.
//                              Pushes 1 when nothing runs any more
//   gc::word kind_archive uk staq    a text for the registry
//   gc::link "C:\\…\\x.lnk" "C:\\…\\x.exe" "what it is" "id"    a shortcut; the id, if any, is the one the
//                              program shows its messages under
//   gc::launch "C:\\…\\x.exe" "--hello" "bell" "C:\\…\\trouble.txt"    starts the program with the rights of the user.
//                              With the name of an event it waits until the program sets it, and pushes 1. 0: it could not be
//                              started, it has ended or it has written into the file what is wrong; gc::fail shows that.
//                              2: it is still at work after a long time, and nothing is known to be wrong
//   gc::close            puts the window away
#include "../native/plate.h"
#include "words.h"
#include <stdio.h>
#include <shellapi.h>
#include <tlhelp32.h>
#include <initguid.h>
#include <shlobj.h>
#include <propsys.h>
#include <exdisp.h>
#include <servprov.h>
#include <shldisp.h>
using namespace plate;

// the C++ library stays out of it
void *operator new(size_t n) { return calloc(1, n ? n : 1); }
void operator delete(void *p) noexcept { free(p); }
void operator delete(void *p, size_t) noexcept { free(p); }

// ---------------------------------------------------------------- what NSIS wants of a plugin

struct stack_t { stack_t *next; wchar_t text[1]; };
struct extra_parameters { void *flags; int (__stdcall *run)(int, HWND); void (__stdcall *path)(wchar_t *); int (__stdcall *RegisterPluginCallback)(HMODULE, UINT_PTR (*)(int)); };
static HMODULE self;
static unsigned g_size; static stack_t **g_stack;
static UINT_PTR stays(int) { return 0; }  // keeps the plugin loaded between the calls

static bool pop(wchar_t *to, int size) {
    if (!g_stack || !*g_stack) { *to = 0; return false; }
    stack_t *t = *g_stack; lstrcpynW(to, t->text, size); *g_stack = t->next; GlobalFree(t); return true;
}
static void push(const wchar_t *text) {
    if (!g_stack) return;
    stack_t *t = (stack_t *)GlobalAlloc(GPTR, sizeof(stack_t) + g_size * sizeof(wchar_t));
    lstrcpynW(t->text, text, g_size); t->next = *g_stack; *g_stack = t;
}

// ---------------------------------------------------------------- words

static const wchar_t *kCodes[5] = {L"en", L"uk", L"ru", L"ro", L"he"};
static const wchar_t *kTongues[5] = {L"English", L"Українська", L"Русский", L"Română", L"עברית"};
static const wchar_t *kApps[6] = {L"torq", L"staq", L"dropper", L"synq", L"optron", L"cockpit"};
static const wchar_t *kNames[6] = {L"TORQ", L"STAQ", L"DROPPER", L"SYNQ", L"OPTRON", L"COCKPIT"};

static int find(const wchar_t *what, const wchar_t *const *all, int n, int otherwise) {
    for (int i = 0; i < n; i++) if (!lstrcmpiW(what, all[i])) return i;
    return otherwise;
}
/// Puts a value into the hole of a text: {app}, {v}.
static void fill_in(wchar_t *out, int size, const wchar_t *text, const wchar_t *hole, const wchar_t *value) {
    const wchar_t *at = wcsstr(text, hole);
    if (!at) { lstrcpynW(out, text, size); return; }
    lstrcpynW(out, text, (int)lo((float)size, (float)(at - text + 1)));
    int n = lstrlenW(out); lstrcpynW(out + n, value, size - n);
    n = lstrlenW(out); lstrcpynW(out + n, at + lstrlenW(hole), size - n);
}

// ---------------------------------------------------------------- the window

static const float W = 640, H = 384, HORIZON = 276, MARGIN = 40;
static const float LEFT = 174, END = 600, START = 40;

enum State { Ask, Work, Done, Failed, STATES };
enum Id { None, Main, Second, Switch, Tongue0, Telegram = Tongue0 + 5, Site, Minimize, Close, IDS };
struct Hit { int id; float x, y, w, h; };

struct Setup {
    int app = 0, lang = 0; wchar_t version[32] = L"2.0"; bool remove = false, update = false, choice = false, on = false, waits_for_nobody = false;
    State state = Ask; int problem = W_failed_files; int status = W_installing; bool soon = false; wchar_t why[400] = L"";
    float target = 0, part = 0; bool lost = false;  // the progress; nobody knows how much is left

    HWND window = nullptr; HANDLE thread = nullptr, answered = nullptr, ready = nullptr; int answer = 0;
    float s = 1; float strength = 0; DWORD last = 0; double clock = 0;
    float seen[STATES] = {1, 0, 0, 0}, lit[IDS] = {}, slide = 0; float a = START, b = START; bool placed = false;
    int over = None, down = None, focus = None; bool keys = false;
    Hit hits[IDS]; int count = 0;
    Canvas base, frame; int base_lang = -1; Lettering type; Theme theme{kThemes[0]};

    bool rtl() const { return lang == 4; }
    const wchar_t *w(int id) const { return kWords[id][lang]; }
    void word(int id, wchar_t *out, int size) const { wchar_t half[300]; fill_in(half, 300, w(id), L"{app}", kNames[app]); fill_in(out, size, half, L"{v}", version); }
    void hit(int id, float x, float y, float wd, float h) { if (count < IDS) hits[count++] = {id, x, y, wd, h}; }
    bool calm() const { BOOL moves = TRUE; SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &moves, 0); return !moves; }

    // -------------------------------------------------------- drawing

    void ground() {
        int cw = (int)((W + 2 * MARGIN) * s), ch = (int)((H + 2 * MARGIN) * s);
        free(base.p); base.p = nullptr; base.w = cw; base.h = ch; base.p = (float *)calloc((size_t)cw * ch * 4, sizeof(float));
        Pen p{base, type, theme, s, floorf(MARGIN * s), floorf(MARGIN * s), W, rtl()};
        plate::ground(p, W, H, HORIZON, 90, 98);
        wchar_t file[MAX_PATH]; GetModuleFileNameW(nullptr, file, MAX_PATH);
#ifdef GC_VIEW
        extern wchar_t g_icon[MAX_PATH]; lstrcpyW(file, g_icon);
#endif
        // the light of the icon
        Paint halo = Paint::round(p.X(90), p.Y(98), 110 * s, 110 * s); halo.stop(0, fade(theme.sig[0], 0.5f)).stop(1, fade(theme.sig[0], 0));
        Outline around; around.box(p.X(0, 204), p.Y(1), 204 * s, 210 * s); Mask in((int)p.mx, (int)p.my, (int)(W * s), (int)(H * s)); { Outline o; o.cut(p.X(0, W), p.Y(0), W * s, H * s, 24 * s, rtl()); cover(o, in); }
        base.fill(around, halo, 1, &in);
        icon(base, file, p.X(START, 100), p.Y(48), 100 * s);
        p.mark(app, LEFT, 60, 30);
        p.maker(START, 302);
        base_lang = lang;
    }

    void caption(const Pen &p, int id, float x) {
        const float w46 = 46, h = 40; hit(id, x, 0, w46, h);
        if (lit[id] > 0) p.box(x + (id == Close ? 0 : 0), 1, w46 - (id == Close ? 1 : 0), h - 1, id == Close ? kDangerDeep : mix(theme.facet[3], theme.sig[0], 0.24f), lit[id]);
        float cx = x + w46 / 2, cy = h / 2, r = 5, e = p.hair() / s; Colour c = mix(theme.ink, kWhite, lit[id]);
        if (id == Minimize) p.box(cx - r, floorf(cy * s) / s, 2 * r, e, c);
        else {
            Outline o; float X = p.X(cx), Y = p.Y(cy), R = r * s, Q = hi(0.42f, 0.36f * s);
            float a1[] = {X - R - Q, Y - R + Q, X - R + Q, Y - R - Q, X + R + Q, Y + R - Q, X + R - Q, Y + R + Q}, a2[] = {X + R - Q, Y - R - Q, X + R + Q, Y - R + Q, X - R + Q, Y + R + Q, X - R - Q, Y + R - Q};
            for (int i = 0; i < 4; i++) o.to(a1[i * 2], a1[i * 2 + 1]);
            o.close(); p.c.fill(o, c); Outline o2;
            for (int i = 0; i < 4; i++) o2.to(a2[i * 2], a2[i * 2 + 1]);
            o2.close(); p.c.fill(o2, c);
        }
    }
    void ring(const Pen &p, int id, float x, float y, float wd, float h, float k) { if (keys && focus == id) p.rim(x - 4, y - 4, wd + 8, h + 8, 13, theme.sig[2], k); }

    float main_button(const Pen &p, const wchar_t *label, float x, float y, float k, bool danger = false) {
        float wd = hi(148, p.wide(label, 15, Title) + 56), h = 42; Pen q = p;
        q.go(x, y, wd, h, lit[Main], down == Main && over == Main, danger, k);
        q.text(label, x + wd / 2, y + h / 2, 15, danger ? kWhite : theme.on_go, Title, Pen::Middle, 4000, k);
        ring(p, Main, x, y, wd, h, k); if (k > 0.5f) hit(Main, x, y, wd, h); return wd;
    }
    float second_button(const Pen &p, const wchar_t *label, float x, float y, float k) {
        float wd = hi(110, p.wide(label, 14.5f) + 44), h = 42;
        p.outline(x, y, wd, h, lit[Second], down == Second && over == Second, k);
        p.text(label, x + wd / 2, y + h / 2, 14.5f, theme.ink, Text, Pen::Middle, 4000, k);
        ring(p, Second, x, y, wd, h, k); if (k > 0.5f) hit(Second, x, y, wd, h); return wd;
    }
    void toggle(const Pen &p, const wchar_t *label, float x, float y, float k) {
        p.toggle(x, y, slide, lit[Switch], k);
        float limit = END + 8 - (x + 62), wd = lo(limit, p.wide(label, 14));
        bool two = p.wide(label, 14) > limit;
        p.text(label, x + 62, y + 11, 14, mix(theme.mute, theme.ink, hi(slide * 0.6f, lit[Switch])), Text, Pen::Start, limit, k, two);
        ring(p, Switch, x, y, 50, 22, k); if (k > 0.5f) hit(Switch, x - 6, y - 10, 62 + wd + 8, 42);
    }

    /// A text of as many lines as it needs, under each other; returns where it ends.
    float lines(const Pen &p, const wchar_t *text, float top, float size, const Paint &c, float k) {
        const float limit = END - LEFT + 8, h = type.draw(text, size * s, Text, rtl(), limit * s, true).h / s;
        p.text(text, LEFT, top + h / 2, size, c, Text, Pen::Start, limit, k, true); return top + h;
    }

    void draw() {
        if (base_lang != lang || !base.p) ground();
        frame.take(base); count = 0;
        Pen p{frame, type, theme, s, floorf(MARGIN * s), floorf(MARGIN * s), W, rtl()};
        wchar_t t[400];

        float k = seen[Ask];
        if (k > 0) {
            if (!remove) {
                p.text(w(W_name_torq + app), LEFT, 114, 16, theme.ink, Text, Pen::Start, END - LEFT, k);
                word(W_version, t, 400); p.text(t, LEFT, 138, 13.5f, theme.mute, Text, Pen::Start, 300, k);
                float wd = main_button(p, w(update ? W_update : W_install), LEFT, 176, k);
                if (choice) toggle(p, w(W_desktop), LEFT + wd + 26, 186, k);
            } else {
                p.text(w(W_ask), LEFT, 118, 18, theme.ink, Text, Pen::Start, END - LEFT, k);
                float wd = main_button(p, w(W_remove), LEFT, 152, k, true);
                second_button(p, w(W_cancel), LEFT + wd + 12, 152, k);
                if (choice) toggle(p, w(W_forget), LEFT, 222, k);
            }
        }
        k = seen[Work];
        if (k > 0) {
            if (!remove) p.text(w(W_name_torq + app), LEFT, 114, 16, theme.ink, Text, Pen::Start, END - LEFT, k);
            word(W_version, t, 400); if (!remove) p.text(t, LEFT, 138, 13.5f, theme.mute, Text, Pen::Start, 300, k);
            p.text(w(status), START, 250, 15, theme.ink, Text, Pen::Start, 400, k);
            if (!lost) { wsprintfW(t, L"%d%%", (int)(part * 100)); p.text(t, END, 249, 20, theme.ink, Text, Pen::End, 200, k); }
        }
        k = seen[Done];
        if (k > 0) {
            bool hint = !remove && (app == 3 || app == 5);
            p.text(w(remove ? W_removed : W_ready), LEFT, 114, 18, theme.ink, Text, Pen::Start, END - LEFT, k);
            if (hint) p.text(w(app == 3 ? W_launch_synq : soon ? W_launch_cockpit_soon : W_launch_cockpit), LEFT, 142, 14, theme.mute, Text, Pen::Start, END - LEFT, k);
            word(remove || hint ? W_close : W_launch, t, 400); main_button(p, t, LEFT, 176, k);
        }
        k = seen[Failed];
        if (k > 0) {
            p.text(w(problem == W_need ? W_need : W_failed), LEFT, 114, 18, theme.ink, Text, Pen::Start, END - LEFT, k, true);
            float y = 184, x = LEFT;
            if (problem != W_need) {  // what it means, and then the reason if it is known; the buttons make room
                word(problem, t, 400); y = lines(p, t, 137, 14, theme.mute, k) + 18;
                if (*why) y = lines(p, why, y - 14, 13, theme.dim, k) + 16;
                y = hi(y, 184);
            }
            if (problem != W_need) x += main_button(p, w(W_again), LEFT, y, k) + 12;
            second_button(p, w(W_close), x, y, k);
        }

        // the languages stand on the horizon
        float tk = remove ? 0 : hi(seen[Ask], 0); float x = START, from = START, to = END;
        for (int i = 0; i < 5; i++) {
            float wd = p.wide(kTongues[i], 14);
            if (i == lang) { from = x - 2; to = x + wd + 2; }
            if (tk > 0) {
                Pen q = p; bool chosen = i == lang; int id = Tongue0 + i;
                if (chosen) {  // lit from below
                    Paint up = Paint::line(0, p.Y(HORIZON), 0, p.Y(HORIZON - 34)); up.stop(0, fade(theme.sig[0], 0.42f)).stop(1, fade(theme.sig[0], 0));
                    p.box(x - 12, HORIZON - 34, wd + 24, 34, up, tk);
                }
                // each language is written its own way, whatever the window does
                const Mask &m = type.draw(kTongues[i], 14 * s, Text, i == 4, 200 * s); Mask &at = const_cast<Mask &>(m);
                at.x = (int)floorf(p.X(x, m.w / s) + 0.5f); at.y = (int)floorf(p.Y(HORIZON - 19) - m.h / 2.f + 0.5f);
                frame.lay(m, mix(chosen ? theme.ink : theme.mute, theme.ink, lit[id]), tk);
                if (keys && focus == id) p.rim(x - 8, HORIZON - 34, wd + 16, 30, 9, theme.sig[2], tk);
                if (tk > 0.5f) hit(id, x - 14, HORIZON - 38, wd + 28, 38);
                (void)q;
            }
            x += wd + 30;
        }
        // where the light on the horizon wants to be
        float ta = 0, tb = 0; bool red = state == Failed;
        if (state == Ask) { ta = remove ? 0 : from; tb = remove ? 0 : to; } else if (state == Work) tb = lost ? 0 : part * W; else tb = W;
        want_a = ta; want_b = tb; if (!placed) { a = ta; b = tb; placed = true; }
        float y = HORIZON, thick = hi(2, floorf(2 * s + 0.5f)) / s;
        if (b - a > 0.5f) {
            Colour c0 = red ? kDangerDeep : theme.sig[0], c1 = red ? kDanger : theme.sig[1], c2 = red ? kDanger : theme.sig[2], c3 = red ? rgb(0xffb0a8) : theme.sig[3];
            float r = lo(b, W - 1), l = hi(a, 1);
            Paint beam = Paint::line(p.X(l), 0, p.X(r), 0); beam.stop(0, state == Ask ? c1 : c0).stop(0.4f, c1).stop(0.8f, c2).stop(1, c3);
            Outline o; o.box(lo(p.X(l), p.X(r)), floorf(p.Y(y)) - (thick * s - p.hair()) / 2, fabsf(p.X(r) - p.X(l)), thick * s);
            frame.glow(o, fade(c1, 0.8f), 7 * s); p.horizon(y, 1, W - 1); frame.fill(o, beam);
        } else p.horizon(y, 1, W - 1);
        if (lost && state == Work) {  // a light runs along
            float at = (float)fmod(clock * 0.62, 1.0) * 1.5f - 0.25f, half = 0.2f * W, c = at * W;
            float l = hi(1, c - half), r = lo(W - 1, c + half);
            if (r > l) {
                Paint run = Paint::line(p.X(c - half), 0, p.X(c + half), 0); run.stop(0, fade(theme.sig[1], 0)).stop(0.55f, theme.sig[1]).stop(0.8f, theme.sig[3]).stop(1, fade(theme.sig[3], 0));
                Outline o; o.box(lo(p.X(l), p.X(r)), floorf(p.Y(y)), fabsf(p.X(r) - p.X(l)), thick * s); frame.fill(o, run);
            }
        }

        // the maker, and his two places
        const float lh = 36, ly = 312; const wchar_t *site = L"logo.ua", *tg = L"t.me/Gamer_Centre";
        float ws = 14 + 16 + 8 + p.wide(site, 13.5f) + 14, wt = 14 + 16 + 8 + p.wide(tg, 13.5f) + 14, xs = END - ws, xt = xs - 9 - wt;
        p.link(kPlane, tg, xt, ly, lh, lit[Telegram], down == Telegram); hit(Telegram, xt, ly, wt, lh); ring(p, Telegram, xt, ly, wt, lh, 1);
        p.link(kGlobe, site, xs, ly, lh, lit[Site], down == Site); hit(Site, xs, ly, ws, lh); ring(p, Site, xs, ly, ws, lh, 1);

        caption(p, Minimize, W - 92); if (state != Work) caption(p, Close, W - 46);
    }
    float want_a = 0, want_b = 0;

    // -------------------------------------------------------- life

    /// Moves everything on by the time that has passed; says whether something still moves.
    bool live() {
        DWORD now = GetTickCount(); float dt = lo((now - last) / 1000.f, 0.1f); last = now; clock += dt;
        bool moves = false; bool still = calm();
        auto go = [&](float &v, float to, float speed) { if (still) { v = to; return; } if (fabsf(to - v) < 0.002f * hi(1, fabsf(to))) { v = to; return; } v += (to - v) * (1 - expf(-dt * speed)); moves = true; };
        go(strength, 1, 14);
        for (int i = 0; i < STATES; i++) go(seen[i], state == i ? 1.f : 0.f, 16);
        for (int i = 1; i < IDS; i++) go(lit[i], over == i && (down == None || down == i) ? 1.f : 0.f, 22);
        go(slide, on ? 1.f : 0.f, 20); go(part, target, 9); go(a, want_a, 11); go(b, want_b, state == Work ? 14.f : 11.f);
        if (lost && state == Work) moves = true;
        return moves || state == Work;
    }
    void paint() {
        draw();
        RECT r; GetWindowRect(window, &r);
        show(window, frame, r.left, r.top, strength);
    }
    void wake() { last = GetTickCount(); SetTimer(window, 1, 15, nullptr); paint(); }

    int at(LPARAM l) {
        float x = ((short)LOWORD(l) - floorf(MARGIN * s)) / s, y = ((short)HIWORD(l) - floorf(MARGIN * s)) / s;
        if (rtl()) x = W - x;
        for (int i = count - 1; i >= 0; i--) if (x >= hits[i].x && x < hits[i].x + hits[i].w && y >= hits[i].y && y < hits[i].y + hits[i].h) return hits[i].id;
        return None;
    }
    void give(int what) { if (!answered) return; answer = what; if (state == Ask && what == Main) { state = Work; status = remove ? W_removing : W_installing; } wake(); SetEvent(answered); }
    void press(int id) {
        if (id >= Tongue0 && id < Tongue0 + 5) { lang = id - Tongue0; type.clear(); wake(); }
        else if (id == Switch) { on = !on; wake(); }
        else if (id == Main || id == Second) give(id);
        else if (id == Close) { if (state != Work) give(Second); }
        else if (id == Minimize) ShowWindow(window, SW_MINIMIZE);
        else if (id == Telegram || id == Site)
            // through Explorer, so that a browser is not started with the rights of an administrator
            ShellExecuteW(nullptr, L"open", L"explorer.exe", id == Telegram ? L"\"https://t.me/Gamer_Centre\"" : L"\"https://logo.ua\"", nullptr, SW_SHOWNORMAL);
    }
    void step_focus(int by) {
        static const int order[] = {Main, Second, Switch, Tongue0, Tongue0 + 1, Tongue0 + 2, Tongue0 + 3, Tongue0 + 4, Telegram, Site};
        const int n = sizeof order / sizeof *order; int i = 0; for (int j = 0; j < n; j++) if (order[j] == focus) i = j;
        if (focus == None) i = by > 0 ? -1 : n;
        for (int j = 0; j < n; j++) { i = (i + by + n) % n; for (int h = 0; h < count; h++) if (hits[h].id == order[i]) { focus = order[i]; return; } }
    }

    LRESULT on_message(HWND h, UINT m, WPARAM wp, LPARAM lp) {
        switch (m) {
        case WM_TIMER: if (!live()) KillTimer(h, 1); paint(); return 0;
        case WM_MOUSEMOVE: {
            int id = at(lp); if (id != over) { over = id; wake(); }
            TRACKMOUSEEVENT t = {sizeof t, TME_LEAVE, h, 0}; TrackMouseEvent(&t); return 0;
        }
        case WM_MOUSELEAVE: if (over) { over = None; wake(); } return 0;
        case WM_LBUTTONDOWN: {
            keys = false; int id = at(lp);
            if (!id) { ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION, 0); return 0; }
            down = id; SetCapture(h); wake(); return 0;
        }
        case WM_LBUTTONUP: { int id = at(lp), was = down; down = None; ReleaseCapture(); if (id && id == was) press(id); wake(); return 0; }
        case WM_SETCURSOR: SetCursor(LoadCursorW(nullptr, (LPCWSTR)IDC_ARROW)); return TRUE;
        case WM_KEYDOWN:
            if (wp == VK_TAB) { keys = true; step_focus(GetKeyState(VK_SHIFT) < 0 ? -1 : 1); wake(); }
            else if (wp == VK_RETURN) press(focus && focus != Switch ? focus : Main);
            else if (wp == VK_SPACE) { if (focus) press(focus); }
            else if (wp == VK_ESCAPE && state != Work) give(Second);
            else if ((wp == VK_LEFT || wp == VK_RIGHT) && state == Ask && !remove) { int by = (wp == VK_RIGHT) == !rtl() ? 1 : 4; press(Tongue0 + (lang + by) % 5); if (focus >= Tongue0 && focus < Tongue0 + 5) focus = Tongue0 + lang; }
            return 0;
        case WM_CLOSE: if (state != Work) give(Second); return 0;
        case WM_ACTIVATE: if (LOWORD(wp)) paint(); break;
        case WM_APP: DestroyWindow(h); return 0;
        case WM_APP + 1: wake(); return 0;
        case WM_DESTROY: PostQuitMessage(0); return 0;
        }
        return DefWindowProcW(h, m, wp, lp);
    }
} *g = nullptr;

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) { return g ? g->on_message(h, m, w, l) : DefWindowProcW(h, m, w, l); }

static float scale() {
    typedef UINT(WINAPI * Ask)(); Ask ask = (Ask)(void *)GetProcAddress(GetModuleHandleW(L"user32.dll"), "GetDpiForSystem");
    if (ask) return ask() / 96.f;
    HDC dc = GetDC(nullptr); float v = GetDeviceCaps(dc, LOGPIXELSX) / 96.f; ReleaseDC(nullptr, dc); return v;
}
static void letters() {
    static bool here = false; if (here) return; here = true;
    auto take = [](int id, DWORD &size) { HRSRC r = FindResourceW(self, MAKEINTRESOURCEW(id), (LPCWSTR)RT_RCDATA); size = SizeofResource(self, r); return (void *)LockResource(LoadResource(self, r)); };
    DWORD a, b; void *text = take(1, a), *title = take(2, b); load_letters(text, a, title, b);
}

static DWORD WINAPI live(void *) {
    WNDCLASSEXW c = {}; c.cbSize = sizeof c; c.lpfnWndProc = proc; c.hInstance = self; c.lpszClassName = L"GamerCentreSetup"; c.hCursor = LoadCursorW(nullptr, (LPCWSTR)IDC_ARROW);
    wchar_t file[MAX_PATH]; GetModuleFileNameW(nullptr, file, MAX_PATH);
    ExtractIconExW(file, 0, &c.hIcon, &c.hIconSm, 1); RegisterClassExW(&c);
    g->s = scale(); int cw = (int)((W + 2 * MARGIN) * g->s), ch = (int)((H + 2 * MARGIN) * g->s);
    POINT p = {}; GetCursorPos(&p); MONITORINFO m = {}; m.cbSize = sizeof m; GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &m);
    wchar_t title[100]; wsprintfW(title, L"%s %s", kNames[g->app], g->version);
    g->window = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, c.lpszClassName, title, WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
                                (m.rcWork.left + m.rcWork.right - cw) / 2, (m.rcWork.top + m.rcWork.bottom - ch) / 2, cw, ch, nullptr, nullptr, self, nullptr);
    letters(); g->last = GetTickCount(); g->paint();
    ShowWindow(g->window, SW_SHOW); SetForegroundWindow(g->window); g->wake(); SetEvent(g->ready);
    MSG msg; while (GetMessageW(&msg, nullptr, 0, 0) > 0) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    return 0;
}
static int wait_for_answer() {
    ResetEvent(g->answered); g->answer = 0;
    PostMessageW(g->window, WM_APP + 1, 0, 0);
    WaitForSingleObject(g->answered, INFINITE); return g->answer;
}
static void put_away() {
    if (!g) return;
    if (g->window) PostMessageW(g->window, WM_APP, 0, 0);
    if (g->thread) { WaitForSingleObject(g->thread, 3000); CloseHandle(g->thread); }
    Setup *old = g; g = nullptr; CloseHandle(old->answered); CloseHandle(old->ready); delete old;
}

/// "app=torq|version=2.1.0|…"
static void read(const wchar_t *about) {
    wchar_t all[1024]; lstrcpynW(all, about, 1024); bool other = false; int first = -1;
    for (wchar_t *at = all; at && *at;) {
        wchar_t *next = wcschr(at, L'|'); if (next) *next++ = 0;
        wchar_t *v = wcschr(at, L'='); if (!v) { at = next; continue; } *v++ = 0;
        if (!lstrcmpW(at, L"app")) g->app = find(v, kApps, 6, 0);
        else if (!lstrcmpW(at, L"version")) lstrcpynW(g->version, v, 32);
        else if (!lstrcmpW(at, L"mode")) { g->remove = !lstrcmpW(v, L"remove"); g->update = !lstrcmpW(v, L"update"); }
        else if (!lstrcmpW(at, L"lang")) g->lang = find(v, kCodes, 5, 0);
        else if (!lstrcmpW(at, L"desktop") || !lstrcmpW(at, L"forget")) { g->choice = true; g->on = *v == L'1'; }
        at = next;
    }
    (void)other; (void)first; g->slide = g->on; g->theme = Theme(kThemes[g->app]);
}

#define NSIS(name) extern "C" __declspec(dllexport) void name(HWND, int size, wchar_t *, stack_t **stack, extra_parameters *extra)
static void take(int size, stack_t **stack, extra_parameters *extra) { g_size = size; g_stack = stack; if (extra) extra->RegisterPluginCallback(self, stays); }

NSIS(start) {
    take(size, stack, extra); wchar_t about[1024]; pop(about, 1024);
    put_away(); g = new Setup; read(about);
    g->answered = CreateEventW(nullptr, TRUE, FALSE, nullptr); g->ready = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g->thread = CreateThread(nullptr, 0, live, nullptr, 0, nullptr); WaitForSingleObject(g->ready, 10000);
    int what = wait_for_answer(); const wchar_t *code = kCodes[g->lang]; bool on = g->choice && g->on;
    if (what != Main) put_away();
    push(on ? L"1" : L"0"); push(code); push(what == Main ? L"go" : L"leave");
}
NSIS(step) {
    take(size, stack, extra); wchar_t n[16]; pop(n, 16); if (!g) return;
    g->target = _wtoi(n) / 100.f; g->lost = false; if (g->state != Work) g->state = Work; if (!g->remove) g->status = W_installing;
    PostMessageW(g->window, WM_APP + 1, 0, 0);
}
NSIS(busy) { take(size, stack, extra); if (!g) return; g->lost = true; g->status = W_webview; PostMessageW(g->window, WM_APP + 1, 0, 0); }
NSIS(done) {
    take(size, stack, extra); if (!g) { push(L"leave"); return; }
    g->target = 1; g->lost = false; PostMessageW(g->window, WM_APP + 1, 0, 0); Sleep(420);
    g->focus = None; g->state = Done; int what = wait_for_answer(); bool open = what == Main && !g->remove && g->app != 3 && g->app != 5;
    put_away(); push(open ? L"open" : L"leave");
}
NSIS(fail) {
    take(size, stack, extra); wchar_t why[32]; pop(why, 32); if (!g) { push(L"leave"); return; }
    g->problem = !lstrcmpW(why, L"webview") ? W_failed_webview : !lstrcmpW(why, L"need") ? W_need : !lstrcmpW(why, L"start") ? W_failed_start : W_failed_files;
    g->lost = false; g->focus = None; g->state = Failed; int what = wait_for_answer();
    if (what == Main && g->problem != W_need) { *g->why = 0; g->part = g->target = 0; g->state = Work; g->status = g->remove ? W_removing : W_installing; push(L"again"); }
    else { put_away(); push(L"leave"); }
}
NSIS(close) { take(size, stack, extra); put_away(); }
NSIS(word) {
    take(size, stack, extra); wchar_t key[40], code[8], app[12]; pop(key, 40); pop(code, 8); pop(app, 12);
    int l = find(code, kCodes, 5, 0), a = find(app, kApps, 6, 0), id = -1;
    static const struct { const wchar_t *key; int id; } all[] = {{L"torq_file_kind", W_torq_file_kind}, {L"torq_link_kind", W_torq_link_kind}, {L"staq_kind_archive", W_staq_kind_archive},
        {L"staq_verb_unpack", W_staq_verb_unpack}, {L"staq_verb_open", W_staq_verb_open}, {L"optron_about", W_optron_about}};
    if (!lstrcmpW(key, L"tagline")) id = W_name_torq + a;
    for (auto &e : all) if (!lstrcmpW(key, e.key)) id = e.id;
    if (id < 0) { push(L""); return; }
    wchar_t t[400]; fill_in(t, 400, kWords[id][l], L"{app}", kNames[a]); push(t);
}

// ---------------------------------------------------------------- a program that is running

static int running(const wchar_t *path, DWORD *ids, int most) {
    HANDLE all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0); if (all == INVALID_HANDLE_VALUE) return 0;
    PROCESSENTRY32W e = {}; e.dwSize = sizeof e; int n = 0; const wchar_t *name = wcsrchr(path, L'\\'); name = name ? name + 1 : path;
    for (BOOL more = Process32FirstW(all, &e); more; more = Process32NextW(all, &e)) {
        if (lstrcmpiW(e.szExeFile, name)) continue;
        HANDLE p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, e.th32ProcessID); if (!p) continue;
        wchar_t where[MAX_PATH * 2]; DWORD size = MAX_PATH * 2;
        if (QueryFullProcessImageNameW(p, 0, where, &size) && !lstrcmpiW(where, path) && n < most) ids[n++] = e.th32ProcessID;
        CloseHandle(p);
    }
    CloseHandle(all); return n;
}
static bool gone(const wchar_t *path, DWORD patience) {
    DWORD ids[16]; for (DWORD start = GetTickCount();;) { if (!running(path, ids, 16)) return true; if (GetTickCount() - start > patience) return false; Sleep(60); }
}
NSIS(stop) {
    take(size, stack, extra); wchar_t path[MAX_PATH * 2], polite[8]; pop(path, MAX_PATH * 2); pop(polite, 8);
    DWORD ids[16]; int n = running(path, ids, 16); bool out = !n;
    if (n && *polite == L'1') {
        wchar_t line[MAX_PATH * 2 + 20]; wsprintfW(line, L"\"%s\" --quit", path); STARTUPINFOW s = {}; s.cb = sizeof s; PROCESS_INFORMATION p = {};
        if (CreateProcessW(nullptr, line, nullptr, nullptr, FALSE, 0, nullptr, nullptr, &s, &p)) { CloseHandle(p.hProcess); CloseHandle(p.hThread); }
        out = gone(path, 9000);
    }
    if (!out) {
        n = running(path, ids, 16);
        for (int i = 0; i < n; i++) if (HANDLE p = OpenProcess(PROCESS_TERMINATE | SYNCHRONIZE, FALSE, ids[i])) { TerminateProcess(p, 0); WaitForSingleObject(p, 3000); CloseHandle(p); }
        out = gone(path, 3000);
    }
    // Windows lets go of the file a moment later
    for (int i = 0; out && i < 50; i++) {
        HANDLE f = CreateFileW(path, GENERIC_WRITE, 0, nullptr, OPEN_EXISTING, 0, nullptr);
        if (f != INVALID_HANDLE_VALUE) { CloseHandle(f); break; }
        if (GetLastError() != ERROR_SHARING_VIOLATION) break;
        Sleep(100);
    }
    push(out ? L"1" : L"0");
}

// ---------------------------------------------------------------- shortcuts and the start

static const PROPERTYKEY kId = {{0x9F4C2855, 0x9F79, 0x4B39, {0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3}}, 5};  // System.AppUserModel.ID
NSIS(link) {
    take(size, stack, extra); wchar_t file[MAX_PATH * 2], exe[MAX_PATH * 2], what[300], id[130];
    pop(file, MAX_PATH * 2); pop(exe, MAX_PATH * 2); pop(what, 300); pop(id, 130);
    HRESULT com = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED); IShellLinkW *l = nullptr; IPropertyStore *p = nullptr; IPersistFile *f = nullptr;
    if (SUCCEEDED(CoCreateInstance(CLSID_ShellLink, nullptr, CLSCTX_INPROC_SERVER, IID_IShellLinkW, (void **)&l))) {
        l->SetPath(exe); l->SetDescription(what);  // the icon is that of the program
        wchar_t folder[MAX_PATH * 2]; lstrcpynW(folder, exe, MAX_PATH * 2); if (wchar_t *end = wcsrchr(folder, L'\\')) *end = 0; l->SetWorkingDirectory(folder);
        if (*id && SUCCEEDED(l->QueryInterface(IID_IPropertyStore, (void **)&p))) {
            PROPVARIANT v = {}; v.vt = VT_LPWSTR; v.pwszVal = id; p->SetValue(kId, v); p->Commit(); p->Release();
        }
        if (SUCCEEDED(l->QueryInterface(IID_IPersistFile, (void **)&f))) { f->Save(file, TRUE); f->Release(); }
        l->Release();
    }
    if (SUCCEEDED(com)) CoUninitialize();
}

/// Somebody has let us in with more rights than the program should have.
static bool raised() {
    HANDLE t = nullptr; if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &t)) return false;
    TOKEN_ELEVATION_TYPE type = TokenElevationTypeDefault; DWORD n = 0; GetTokenInformation(t, TokenElevationType, &type, sizeof type, &n); CloseHandle(t); return type == TokenElevationTypeFull;
}
static const GUID kTopBrowser = {0x4C96BE40, 0x915C, 0x11CF, {0x99, 0xD3, 0x00, 0xAA, 0x00, 0x4A, 0xE8, 0x37}};  // SID_STopLevelBrowser
/// Asks the desktop to start it: then it has the rights of the user, and not ours.
static bool through_desktop(const wchar_t *exe, const wchar_t *more, const wchar_t *folder) {
    IShellWindows *all = nullptr; IDispatch *d = nullptr, *back = nullptr, *app = nullptr; IServiceProvider *s = nullptr; IShellBrowser *b = nullptr; IShellView *v = nullptr;
    IShellFolderViewDual *f = nullptr; IShellDispatch2 *shell = nullptr; bool on = false; long window = 0;
    HRESULT com = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    VARIANT where = {}, none = {}; where.vt = VT_I4; where.lVal = CSIDL_DESKTOP;
    if (SUCCEEDED(CoCreateInstance(CLSID_ShellWindows, nullptr, CLSCTX_LOCAL_SERVER, IID_IShellWindows, (void **)&all)) && all->FindWindowSW(&where, &none, SWC_DESKTOP, &window, SWFO_NEEDDISPATCH, &d) == S_OK
        && SUCCEEDED(d->QueryInterface(IID_IServiceProvider, (void **)&s)) && SUCCEEDED(s->QueryService(kTopBrowser, IID_IShellBrowser, (void **)&b)) && SUCCEEDED(b->QueryActiveShellView(&v))
        && SUCCEEDED(v->GetItemObject(SVGIO_BACKGROUND, IID_IDispatch, (void **)&back)) && SUCCEEDED(back->QueryInterface(IID_IShellFolderViewDual, (void **)&f)) && SUCCEEDED(f->get_Application(&app))
        && SUCCEEDED(app->QueryInterface(IID_IShellDispatch2, (void **)&shell))) {
        AllowSetForegroundWindow(ASFW_ANY);
        VARIANT a = {}, dir = {}, open = {}, show = {}; a.vt = dir.vt = VT_BSTR; BSTR file = SysAllocString(exe); a.bstrVal = SysAllocString(more); dir.bstrVal = SysAllocString(folder); show.vt = VT_I4; show.lVal = SW_SHOWNORMAL;
        on = SUCCEEDED(shell->ShellExecute(file, a, dir, open, show)); SysFreeString(file); SysFreeString(a.bstrVal); SysFreeString(dir.bstrVal);
    }
    IUnknown *used[] = {shell, app, f, back, v, b, s, d, all}; for (IUnknown *u : used) if (u) u->Release();
    if (SUCCEEDED(com)) CoUninitialize();
    return on;
}
/// What a program has written about its own trouble: UTF-8, a line or two.
static bool told(const wchar_t *file, wchar_t *why, int size) {
    if (!*file) return false;
    HANDLE f = CreateFileW(file, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr, OPEN_EXISTING, 0, nullptr); if (f == INVALID_HANDLE_VALUE) return false;
    char raw[1200]; DWORD n = 0; ReadFile(f, raw, sizeof raw - 1, &n, nullptr); CloseHandle(f);
    char *at = raw; raw[n] = 0; if (n >= 3 && !memcmp(raw, "\xEF\xBB\xBF", 3)) at += 3;
    wchar_t all[1200]; int got = MultiByteToWideChar(CP_UTF8, 0, at, -1, all, 1200); if (got < 3) return false;  // it is being written
    lstrcpynW(why, all, size); return true;
}
/// The words of Windows for a mistake.
static void words_of(DWORD code, const wchar_t *name, wchar_t *why, int size) {
    wchar_t half[400]; int n = (int)FormatMessageW(FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS, nullptr, code, 0, half, 380, nullptr);
    while (n && (half[n - 1] <= L' ' || half[n - 1] == L'.')) half[--n] = 0;
    wsprintfW(half + n, n ? L" (%u)" : L"%u", code);
    fill_in(why, size, half, L"%1", name);
}
NSIS(launch) {
    take(size, stack, extra); wchar_t exe[MAX_PATH * 2], more[200], bell[100], trouble[MAX_PATH * 2]; pop(exe, MAX_PATH * 2); pop(more, 200); pop(bell, 100); pop(trouble, MAX_PATH * 2);
    // whoever is started may ring it, whatever rights we have ourselves
    SECURITY_DESCRIPTOR d; InitializeSecurityDescriptor(&d, SECURITY_DESCRIPTOR_REVISION); SetSecurityDescriptorDacl(&d, TRUE, nullptr, FALSE); SECURITY_ATTRIBUTES a = {sizeof a, &d, FALSE};
    HANDLE rung = *bell ? CreateEventW(&a, TRUE, FALSE, bell) : nullptr; if (rung) ResetEvent(rung);
    if (*trouble) DeleteFileW(trouble);
    wchar_t line[MAX_PATH * 3], folder[MAX_PATH * 2], none[400], *why = g ? g->why : none; *why = 0; lstrcpynW(folder, exe, MAX_PATH * 2); if (wchar_t *end = wcsrchr(folder, L'\\')) *end = 0;
    bool high = raised(), asked = high && through_desktop(exe, more, folder), on = asked, through = asked;
    if (!on) {
        through = high && !*more;  // the second way to the desktop does not take anything but the name
        if (through) { wchar_t win[MAX_PATH]; GetWindowsDirectoryW(win, MAX_PATH); wsprintfW(line, L"\"%s\\explorer.exe\" \"%s\"", win, exe); } else wsprintfW(line, L"\"%s\"%s%s", exe, *more ? L" " : L"", more);
    }
    STARTUPINFOW s = {}; s.cb = sizeof s; PROCESS_INFORMATION p = {};
    if (!on) { on = CreateProcessW(nullptr, line, nullptr, nullptr, FALSE, 0, nullptr, folder, &s, &p); if (!on) words_of(GetLastError(), wcsrchr(exe, L'\\') ? wcsrchr(exe, L'\\') + 1 : exe, why, 400); }
    if (on && !asked) { AllowSetForegroundWindow(p.dwProcessId); CloseHandle(p.hThread); }
    const wchar_t *result = on ? L"1" : L"0";
    if (rung && on) {
        // As long as it is at work there is no hurry: a first start can take a while when an antivirus looks into everything.
        float from = g ? g->target : 0; if (g) g->status = W_starting;
        result = L"2";
        for (int i = 0; i < 300; i++) {  // a minute and a quarter
            if (WaitForSingleObject(rung, 250) == WAIT_OBJECT_0) { result = L"1"; break; }
            if (g) { g->target = from + (0.97f - from) * (1 - expf(-i / 24.f)); PostMessageW(g->window, WM_APP + 1, 0, 0); }
            if (told(trouble, why, 400)) { result = L"0"; break; }
            if (through) {  // the desktop has started it, so there is no process of ours to look at
                DWORD ids[4]; if (i < 40 || i % 8 || running(exe, ids, 4)) continue;
                told(trouble, why, 400); result = L"0"; break;
            }
            if (WaitForSingleObject(p.hProcess, 0) != WAIT_OBJECT_0) continue;
            result = L"0"; DWORD code = 0; GetExitCodeProcess(p.hProcess, &code); wchar_t n[16]; wsprintfW(n, code < 0x10000 ? L"%u" : L"0x%08X", code);
            if (!told(trouble, why, 400) && g) fill_in(why, 400, g->w(W_ended), L"{v}", n);
            break;
        }
        if (g) { g->status = W_installing; g->soon = *result == L'2'; }
    }
    if (rung) CloseHandle(rung);
    if (on && !asked) CloseHandle(p.hProcess);
    push(result);
}

extern "C" BOOL WINAPI DllMain(HINSTANCE h, DWORD why, void *) { if (why == DLL_PROCESS_ATTACH) { self = h; DisableThreadLibraryCalls(h); } return TRUE; }

#ifdef GC_VIEW
// gcview.exe "app=…" <state 0…3> <percent> <scale> <icon.ico> <out.bmp>
wchar_t g_icon[MAX_PATH];
int wmain(int n, wchar_t **a) {
    if (n < 7) return 1;
    self = GetModuleHandleW(nullptr); lstrcpynW(g_icon, a[5], MAX_PATH); letters();
    g = new Setup; read(a[1]); g->s = (float)_wtof(a[4]); g->state = (State)_wtoi(a[2]);
    for (int i = 0; i < STATES; i++) g->seen[i] = i == g->state;
    g->part = g->target = _wtoi(a[3]) / 100.f; g->lost = _wtoi(a[3]) < 0; g->clock = 0.7; if (g->lost) { g->part = 0; g->status = W_webview; } else if (g->remove) g->status = W_removing;
    if (n > 7) g->lit[_wtoi(a[7])] = 1;
    DWORD t = GetTickCount(); g->draw(); g->a = g->want_a; g->b = g->want_b; DWORD t1 = GetTickCount(); for (int i = 0; i < 10; i++) g->draw();
    fprintf(stderr, "first %u ms, then %u ms\n", (unsigned)(t1 - t), (unsigned)(GetTickCount() - t1) / 10);
    // on a dark ground, to see the shade
    Canvas &c = g->frame; Block<unsigned> px((size_t)c.w * c.h); Canvas out(c.w, c.h); static const float ground[3] = {24 / 255.f, 26 / 255.f, 34 / 255.f};
    for (size_t i = 0; i < (size_t)c.w * c.h; i++) { float u = 1 - c.p[i * 4 + 3]; for (int k = 0; k < 3; k++) out.p[i * 4 + k] = c.p[i * 4 + k] + ground[k] * u; out.p[i * 4 + 3] = 1; }
    out.bytes(px.p);
    BITMAPFILEHEADER f = {}; f.bfType = 0x4d42; f.bfOffBits = sizeof f + sizeof(BITMAPINFOHEADER); f.bfSize = f.bfOffBits + c.w * c.h * 4;
    BITMAPINFOHEADER b = {}; b.biSize = sizeof b; b.biWidth = c.w; b.biHeight = -c.h; b.biPlanes = 1; b.biBitCount = 32;
    FILE *o = _wfopen(a[6], L"wb"); fwrite(&f, sizeof f, 1, o); fwrite(&b, sizeof b, 1, o); fwrite(px.p, 4, (size_t)c.w * c.h, o); fclose(o); return 0;
}
#endif
