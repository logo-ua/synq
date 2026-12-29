//! The icon next to the clock and its menu.

use crate::brain::{Device, Mood, State};
use crate::paint::{self, Colour, Heights, WHITE};
use crate::speech::{self, language, say};
use crate::words::{self, Language, LANGUAGES};
use crate::{registry, screen};
use windows::core::{s, w, HSTRING, PCSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const NAME: &str = "SYNQ";
const ID: u32 = 1;
/// How the wave lies while nothing is connected.
const REST: Heights = [0.12, 0.3, 0.45, 0.3, 0.12];

pub struct Tray {
    window: HWND,
    message: u32,
    shown: bool,
    icon: Option<HICON>,
    mood: Mood,
    tip: String,
    look: (i32, bool),
}

impl Tray {
    pub fn new(window: HWND, message: u32) -> Self {
        let mut tray =
            Self { window, message, shown: false, icon: None, mood: Mood::Empty, tip: NAME.into(), look: Self::look() };
        tray.draw(0.0);
        tray
    }

    /// The size and the background the taskbar has right now.
    fn look() -> (i32, bool) {
        let dpi = unsafe {
            FindWindowW(w!("Shell_TrayWnd"), None).map_or(0, |bar| GetDpiForWindow(bar))
        };
        let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, if dpi == 0 { 96 } else { dpi }) };
        (size.clamp(16, 64), registry::light_taskbar())
    }

    pub fn set(&mut self, mood: Mood, device: Option<&Device>) {
        let tip = match (mood, device) {
            (Mood::Connected, Some(d)) => speech::about(words::TIP_CONNECTED, &d.name),
            (Mood::Connecting, Some(d)) => speech::about(words::TIP_CONNECTING, &d.name),
            (Mood::Idle, Some(d)) => speech::about(words::CONNECT, &d.name),
            _ => say(words::AWAY).into(),
        };
        if (mood, &tip) != (self.mood, &self.tip) {
            (self.mood, self.tip) = (mood, tip);
            self.draw(0.0);
        }
    }

    /// The taskbar may have changed its colour or size.
    pub fn refresh(&mut self) {
        let look = Self::look();
        if look != self.look {
            self.look = look;
            self.draw(0.0);
        }
    }

    /// `t` moves the wave while connecting, in seconds.
    pub fn draw(&mut self, t: f32) {
        let (size, light) = self.look;
        let colour = if light { Colour(0, 0, 0) } else { WHITE };
        let (heights, strength) = match self.mood {
            Mood::Connected => (paint::SOUND, 1.0),
            Mood::Connecting => (paint::running(t), 1.0),
            Mood::Idle => (REST, 0.62),
            Mood::Empty => (REST, 0.35),
        };
        let icon = screen::icon(&paint::icon(size as usize, colour, heights, strength), colour);
        let before = std::mem::replace(&mut self.icon, icon);
        self.send();
        if let Some(icon) = before {
            let _ = unsafe { DestroyIcon(icon) };
        }
    }

    /// The taskbar has been started anew and knows nothing of us.
    pub fn forgotten(&mut self) {
        self.shown = false;
        self.look = Self::look();
        self.draw(0.0);
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    fn send(&mut self) {
        let mut data = self.data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = self.message;
        data.hIcon = self.icon.unwrap_or_default();
        for (to, from) in data.szTip[..127].iter_mut().zip(self.tip.encode_utf16()) {
            *to = from;
        }
        unsafe {
            if self.shown && Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
                return;
            }
            self.shown = Shell_NotifyIconW(NIM_ADD, &data).as_bool();
            if self.shown {
                data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            }
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.window, uID: ID, ..Default::default() }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data()) };
    }
}

// -------------------------------------------------------------------- the menu

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Device(String),
    Settings,
    Auto,
    Autostart,
    Language(Language),
    About,
    Quit,
}

/// The numbers of the languages in the menu begin here.
const TONGUES: usize = 200;

/// What stands in the menu, so it can be shown without holding on to anything.
pub struct Menu {
    lines: Vec<(String, bool, Option<Choice>)>,
    /// The line that does the same as a click on the icon.
    main: usize,
}

impl Menu {
    /// `target` is what a click on the icon is about.
    pub fn new(devices: &[Device], target: Option<&Device>, auto: bool, autostart: bool, hotkey: bool) -> Self {
        let mut lines = Vec::new();
        let mut main = 0;
        for d in devices.iter().filter(|d| d.state != State::Absent) {
            let verb = if d.state == State::Connected { words::DISCONNECT } else { words::CONNECT };
            let mut key = "";
            if target.is_some_and(|t| t.id == d.id) {
                main = lines.len();
                key = if hotkey { "\tWin+Alt+A" } else { "" };
            }
            lines.push((speech::about(verb, &d.name.replace('&', "&&")) + key, false, Some(Choice::Device(d.id.clone()))));
        }
        if lines.is_empty() {
            lines.push((say(words::ADD).into(), false, Some(Choice::Settings)));
        }
        lines.push((String::new(), false, None));
        lines.push((say(words::AUTO).into(), auto, Some(Choice::Auto)));
        lines.push((say(words::AUTOSTART).into(), autostart, Some(Choice::Autostart)));
        lines.push((String::new(), false, None));
        lines.push((say(words::LANGUAGE).into(), false, Some(Choice::Language(language()))));
        lines.push((say(words::ABOUT).into(), false, Some(Choice::About)));
        lines.push((String::new(), false, None));
        lines.push((say(words::QUIT).into(), false, Some(Choice::Quit)));
        Self { lines, main }
    }

    /// Waits until something is chosen. Messages keep coming in the meantime.
    pub fn ask(mut self, window: HWND, at: POINT) -> Option<Choice> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            for (i, (text, on, choice)) in self.lines.iter().enumerate() {
                let kind = match choice {
                    None => MF_SEPARATOR,
                    Some(Choice::Language(now)) => {
                        // each language is called by its own name
                        let more = CreatePopupMenu().ok()?;
                        for (n, (_, _, own)) in LANGUAGES.iter().enumerate() {
                            let _ = AppendMenuW(more, MF_STRING, TONGUES + n, &HSTRING::from(*own));
                        }
                        let all = TONGUES as u32;
                        let _ = CheckMenuRadioItem(more, all, all + LANGUAGES.len() as u32 - 1, all + *now as u32, MF_BYCOMMAND.0);
                        let _ = AppendMenuW(menu, MF_STRING | MF_POPUP, more.0 as usize, &HSTRING::from(text.as_str()));
                        continue;
                    }
                    _ if *on => MF_STRING | MF_CHECKED,
                    _ => MF_STRING,
                };
                let _ = AppendMenuW(menu, kind, i + 1, &HSTRING::from(text.as_str()));
            }
            let _ = SetMenuDefaultItem(menu, self.main as u32, 1); // in bold
            // without this the menu would not close on a click elsewhere
            let _ = SetForegroundWindow(window);
            let side = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
            let turned = if language().is_rtl() { TPM_LAYOUTRTL } else { TRACK_POPUP_MENU_FLAGS(0) };
            let how = TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY | side | turned;
            let picked = TrackPopupMenuEx(menu, how.0, at.x, at.y, window, None).0 as usize;
            let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            if picked >= TONGUES {
                return LANGUAGES.get(picked - TONGUES).map(|l| Choice::Language(l.0));
            }
            (picked > 0).then(|| self.lines.swap_remove(picked - 1).2).flatten()
        }
    }
}

/// Lets the menu be dark when the rest of Windows is. There is no documented way,
/// so everything goes by number and is skipped when it is not there.
pub fn follow_dark_theme() {
    unsafe {
        let Ok(theme) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        // since Windows 10 1809; the check keeps the numbers from meaning something else
        if GetProcAddress(theme, s!("SetWindowTheme")).is_none() || registry::windows_build().parse().unwrap_or(0) < 17763 {
            return;
        }
        let number = |n: usize| PCSTR(n as *const u8);
        if let Some(allow) = GetProcAddress(theme, number(135)) {
            let allow: extern "system" fn(i32) -> i32 = std::mem::transmute(allow);
            allow(1);
        }
        if let Some(flush) = GetProcAddress(theme, number(136)) {
            let flush: extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
    }
}
