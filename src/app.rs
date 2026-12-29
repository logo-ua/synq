//! Holds the parts together: turns messages from Windows into events, and orders
//! into deeds.

use crate::audio::{self, Audio, Found, Wish};
use crate::brain::{Brain, Device, Event, Mood, Notice, Order, State};
use crate::devices::Endpoint;
use crate::radio::Radio;
use crate::signal::Signal;
use crate::stage::Stage;
use crate::tray::{Choice, Menu, Tray, NAME};
use crate::{about, log, note, registry, screen, speech, tray};
use std::cell::RefCell;
use windows::core::{w, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING};
use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_NOREPEAT, MOD_WIN};
use windows::Win32::UI::Shell::{ShellExecuteW, NINF_KEY, NIN_SELECT};
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("SYNQ");

/// Messages of our own.
const TRAY: u32 = WM_APP + 1;
const FOUND: u32 = WM_APP + 2;
const HEARD: u32 = WM_APP + 3;
const SILENT: u32 = WM_APP + 4;
/// From a second copy of the program; the installer sends WM_CLOSE instead.
const SUMMON: u32 = WM_APP + 5;
/// The screen went dark or lit up.
const SCREEN: u32 = WM_APP + 6;
const SETTINGS: u32 = WM_APP + 7;
/// Heard through the sieve of Windows for the first time.
const SIEVED: u32 = WM_APP + 8;
/// How Windows calls the news about it.
const DISPLAY_STATE: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);

/// Timers.
const WAKE: usize = 1;
const FRAME: usize = 2;
const RADIO: usize = 3;
const POLL: usize = 4;
const WAVE: usize = 5;
const TASKBAR: usize = 6;
const LOOKS: usize = 7;

struct App {
    window: HWND,
    brain: Brain,
    endpoints: Vec<Endpoint>,
    audio: Audio,
    radio: Radio,
    tray: Tray,
    stage: Stage,
    hotkey: bool,
    /// The event at hand came from the user, not from the case.
    asked: bool,
    /// Nobody is at the computer when it is locked or its screen is dark.
    locked: bool,
    dark: bool,
    /// What to do as soon as it is known which headphones there are.
    first: Option<Event>,
    /// The last thing heard, to write down only what is new.
    heard: Option<Signal>,
    heard_count: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static TASKBAR_CREATED: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
}

fn now() -> u64 {
    unsafe { GetTickCount64() }
}

pub fn run() {
    let how = std::env::args().nth(1).unwrap_or_default();
    if how == "--quit" {
        return ask_to_leave();
    }
    let first = match how.as_str() {
        "--tray" => None,
        "--hello" => Some(Event::Hello),
        _ => Some(Event::Summon),
    };
    let _single = unsafe { CreateMutexW(None, false, w!("Local\\SYNQ")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return call_the_other(first);
    }

    // the shell wants it for opening the settings
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    log::open();
    note!("---- {} {}, Windows {}, {how}", NAME, env!("CARGO_PKG_VERSION"), registry::windows_build());
    tray::follow_dark_theme();
    screen::load_letters();
    speech::speak(registry::language());
    if let Err(e) = start(first) {
        return note!("not started: {e}");
    }
    let mut message = MSG::default();
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
    APP.with(|app| app.take());
    note!("quit");
}

/// Before the installer changes the files, or takes them away.
fn ask_to_leave() {
    if let Ok(window) = unsafe { FindWindowW(CLASS, None) } {
        post(window, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// The program is already running, so let that copy do what this one was started for.
fn call_the_other(first: Option<Event>) {
    let hello = matches!(first, Some(Event::Hello)) as usize;
    if first.is_none() {
        return;
    }
    for _ in 0..20 {
        if let Ok(window) = unsafe { FindWindowW(CLASS, None) } {
            let _ = unsafe { PostMessageW(Some(window), SUMMON, WPARAM(hello), LPARAM(0)) };
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn start(first: Option<Event>) -> windows::core::Result<()> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(on_message),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_HAND)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&class);
        // one window for everything: hidden it receives messages, visible it is the plate
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let window =
            CreateWindowExW(style, CLASS, &HSTRING::from(NAME), WS_POPUP, 0, 0, 0, 0, None, None, Some(module.into()), None)?;

        let hotkey = RegisterHotKey(Some(window), 1, MOD_WIN | MOD_ALT | MOD_NOREPEAT, b'A' as u32).is_ok();
        let _ = WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION);
        let _ = RegisterPowerSettingNotification(HANDLE(window.0), &DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        let app = App {
            window,
            brain: Brain::new(registry::auto(), registry::last()),
            endpoints: Vec::new(),
            audio: Audio::watch(window, FOUND),
            radio: Radio::new(window, HEARD, SIEVED, SILENT, registry::sieve()),
            tray: Tray::new(window, TRAY),
            stage: Stage::new(window),
            hotkey,
            asked: false,
            locked: false,
            dark: false,
            first,
            heard: None,
            heard_count: 0,
        };
        // at sign-in this program may be faster than the taskbar
        if !app.tray.is_shown() {
            SetTimer(Some(window), TASKBAR, 1_500, None);
        }
        APP.with(|cell| cell.replace(Some(app)));
        Ok(())
    }
}

/// Reaches the program from a message.
fn with<T>(work: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(work))
}

fn is_busy() -> bool {
    APP.with(|cell| cell.try_borrow_mut().is_err())
}

fn post(window: HWND, message: u32, w: WPARAM, l: LPARAM) {
    let _ = unsafe { PostMessageW(Some(window), message, w, l) };
}

extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Windows sometimes sends one message in the middle of another: that one waits
    let can_wait = (WM_APP..WM_APP + 100).contains(&message) || message == WM_WTSSESSION_CHANGE;
    if can_wait && is_busy() {
        post(window, message, w, l);
        return LRESULT(0);
    }
    let handled = match message {
        FOUND => {
            let found = unsafe { Box::from_raw(l.0 as *mut Found) };
            with(|app| app.found(*found))
        }
        HEARD => with(|app| app.heard(Signal::unpack(w.0), l.0)),
        SIEVED => with(|app| {
            if app.radio.trust() {
                registry::set_sieve(true);
                note!("radio: Windows picks them out itself");
            }
            app.heard(Signal::unpack(w.0), l.0);
        }),
        SILENT => with(|app| {
            if app.radio.lost(w.0) {
                app.timer(RADIO, Some(10_000));
            }
        }),
        SUMMON => with(|app| app.tell(if w.0 == 1 { Event::Hello } else { Event::Summon })),
        WM_HOTKEY => with(|app| app.tell(Event::Toggle(None))),
        TRAY => match l.0 as u32 & 0xffff {
            NIN_SELECT | NIN_KEYSELECT => with(|app| app.tell(Event::Toggle(None))),
            WM_CONTEXTMENU => {
                let at = POINT { x: w.0 as u16 as i16 as i32, y: (w.0 >> 16) as u16 as i16 as i32 };
                Some(menu(window, at))
            }
            _ => None,
        },
        WM_LBUTTONUP => with(|app| app.plate_clicked()),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => with(|app| app.tick(w.0)),
        WM_WTSSESSION_CHANGE => with(|app| {
            match w.0 as u32 {
                WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT => app.locked = true,
                WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT => app.locked = false,
                _ => return,
            }
            app.tell(Event::Locked(app.locked || app.dark));
        }),
        SCREEN => with(|app| {
            app.dark = w.0 == 0;
            app.tell(Event::Locked(app.locked || app.dark));
        }),
        WM_POWERBROADCAST => {
            match w.0 as u32 {
                PBT_POWERSETTINGCHANGE if l.0 != 0 => {
                    let news = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) };
                    if news.PowerSetting == DISPLAY_STATE {
                        post(window, SCREEN, WPARAM(news.Data[0] as usize), LPARAM(0));
                    }
                }
                // the radio needs a moment after sleep
                PBT_APMRESUMEAUTOMATIC => unsafe {
                    note!("awake again");
                    SetTimer(Some(window), RADIO, 2_000, None);
                },
                _ => {}
            }
            None
        }
        // many of these come at once
        WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_DPICHANGED => {
            unsafe { SetTimer(Some(window), LOOKS, 400, None) };
            None
        }
        // takes its time and lets other messages in, so nothing is held here
        SETTINGS => {
            unsafe { ShellExecuteW(None, w!("open"), w!("ms-settings:bluetooth"), None, None, SW_SHOWNORMAL) };
            Some(())
        }
        WM_CLOSE => {
            let _ = unsafe { DestroyWindow(window) };
            Some(())
        }
        WM_DESTROY => {
            // the icon goes while its window is still there
            drop(APP.with(|cell| cell.try_borrow_mut().ok().and_then(|mut app| app.take())));
            unsafe { PostQuitMessage(0) };
            Some(())
        }
        _ if message == TASKBAR_CREATED.with(|m| *m) => with(|app| app.tray.forgotten()),
        _ => None,
    };
    match handled {
        Some(()) => LRESULT(0),
        None => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

/// `NIN_SELECT` by keyboard; the bindings do not have it.
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

/// Everything goes on while the menu is open, so nothing may be held meanwhile.
fn menu(window: HWND, at: POINT) {
    let menu = with(|app| {
        let brain = &app.brain;
        Menu::new(brain.devices(), brain.target(), brain.is_auto(), registry::autostart(), app.hotkey)
    });
    let Some(menu) = menu else { return };
    let Some(choice) = menu.ask(window, at) else { return };
    // its window talks to Windows, so nothing may be held meanwhile
    if choice == Choice::About {
        return about::open();
    }
    with(|app| match choice {
        Choice::Device(id) => app.tell(Event::Toggle(Some(id))),
        Choice::Settings => post(window, SETTINGS, WPARAM(0), LPARAM(0)),
        Choice::Auto => {
            let on = !app.brain.is_auto();
            registry::set_auto(on);
            app.tell(Event::Auto(on));
        }
        Choice::Autostart => registry::set_autostart(!registry::autostart()),
        Choice::Language(language) => {
            registry::set_language(language);
            speech::speak(language);
            app.tray.set(app.brain.mood(), app.brain.target());
        }
        Choice::About => {}
        Choice::Quit => post(window, WM_CLOSE, WPARAM(0), LPARAM(0)),
    });
}

impl App {
    fn found(&mut self, found: Found) {
        let was = |id: &str| self.brain.devices().iter().any(|d| d.id == id && d.state == State::Connected);
        if found.devices.iter().any(|d| d.state == State::Connected && !was(&d.id)) && self.radio.doubt() {
            registry::set_sieve(false);
            note!("radio: nothing was heard of them");
        }
        if found.devices != self.brain.devices() {
            for Device { name, model, state, .. } in &found.devices {
                note!("{name} ({:04x}): {state:?}", model.unwrap_or(0));
            }
            if found.devices.is_empty() {
                note!("no headphones");
            }
        }
        self.endpoints = found.endpoints;
        self.tell(Event::Devices(found.devices));
        if let Some(first) = self.first.take() {
            self.tell(first);
        }
    }

    fn heard(&mut self, signal: Signal, strength: isize) {
        self.radio.heard();
        if self.heard != Some(signal) && self.heard_count < 400 {
            self.heard = Some(signal);
            self.heard_count += 1;
            note!("heard {:04x}: {:?}, {strength} dBm", signal.model, signal.place);
        }
        self.tell(Event::Signal(signal));
    }

    fn plate_clicked(&mut self) {
        match self.stage.clicked() {
            Some(Notice::Failed(id)) => self.tell(Event::Toggle(Some(id))),
            Some(_) => post(self.window, SETTINGS, WPARAM(0), LPARAM(0)),
            None => {}
        }
    }

    fn tick(&mut self, timer: usize) {
        self.timer(timer, None);
        match timer {
            WAKE => self.tell(Event::Wake),
            FRAME => {
                let next = self.stage.frame(now());
                self.timer(FRAME, next);
            }
            RADIO => {
                self.audio.look();
                if !self.radio.again() {
                    self.timer(RADIO, Some(10_000));
                }
            }
            POLL if self.brain.mood() == Mood::Connecting => {
                self.audio.look();
                self.timer(POLL, Some(1_000));
            }
            WAVE if self.brain.mood() == Mood::Connecting => {
                self.tray.draw(now() as f32 / 1000.0 % 1000.0);
                self.timer(WAVE, Some(90));
            }
            TASKBAR => {
                self.tray.forgotten();
                if !self.tray.is_shown() {
                    self.timer(TASKBAR, Some(1_500));
                }
            }
            LOOKS => self.tray.refresh(),
            _ => {}
        }
    }

    fn tell(&mut self, event: Event) {
        self.asked = matches!(event, Event::Toggle(_) | Event::Summon | Event::Hello);
        if self.asked {
            self.audio.look(); // in case something went unnoticed
        }
        let before = self.brain.mood();
        let last = self.brain.last.clone();
        for order in self.brain.handle(now(), event) {
            self.obey(order);
        }
        if self.brain.last != last {
            registry::set_last(self.brain.last.as_deref().unwrap_or_default());
        }
        let mood = self.brain.mood();
        self.tray.set(mood, self.brain.target());
        if mood == Mood::Connecting && before != mood {
            self.timer(POLL, Some(1_000));
            self.timer(WAVE, Some(90));
        }
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Connect(id) => audio::ask(&self.endpoints, &id, Wish::Connect),
            Order::Disconnect(id) => audio::ask(&self.endpoints, &id, Wish::Disconnect),
            Order::MakeDefault(id) => audio::make_default(&self.endpoints, &id),
            Order::Listen(on) => {
                note!("radio: {}", if on { "listening" } else { "off" });
                let again = if self.radio.listen(on) { None } else { Some(10_000) };
                self.timer(RADIO, again);
            }
            Order::Show(notice) => {
                if !matches!(notice, Notice::Connecting(_) | Notice::Hello { .. }) {
                    note!("{notice:?}");
                }
                let next = self.stage.show(now(), notice, self.asked);
                self.timer(FRAME, next);
            }
            Order::Hide => {
                let next = self.stage.hide(now());
                self.timer(FRAME, next);
            }
            Order::Wake(ms) => self.timer(WAKE, Some(ms as u32)),
        }
    }

    /// Sets a timer that rings once, or stops it.
    fn timer(&self, which: usize, after: Option<u32>) {
        unsafe {
            match after {
                Some(ms) => {
                    SetTimer(Some(self.window), which, ms, None);
                }
                None => {
                    let _ = KillTimer(Some(self.window), which);
                }
            }
        }
    }
}
