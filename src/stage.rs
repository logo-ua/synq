//! The plate that comes down from the top of the screen, says one thing and
//! leaves. Never takes the keyboard and is not there for the mouse, unless a
//! click on it would help.

use crate::brain::{Notice, Time};
use crate::paint::{self, Beam, Heights, MARGIN, SILENCE, SOUND};
use crate::screen::{self, Face};
use crate::speech::{language, say};
use crate::words;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const COME: f32 = 320.0;
const LEAVE: f32 = 220.0;
const CHANGE: f32 = 380.0;
/// How far it travels while appearing.
const WAY: f32 = 16.0;
const FROM_TOP: f32 = 14.0;
const FRAME: u32 = 15;

struct Scene {
    notice: Notice,
    plate: paint::Notice,
    scale: f32,
    x: i32,
    y: i32,
    came: Time,
    /// When the bars began to change their shape, and from what.
    changed: Time,
    from: (Heights, f32),
    leaves: Option<Time>,
}

pub struct Stage {
    window: HWND,
    scene: Option<Scene>,
    still: bool,
}

/// What to say and for how long, in milliseconds. `None` stays until replaced.
fn what(notice: &Notice) -> (&str, &'static str, Option<Time>) {
    match notice {
        Notice::Connecting(name) => (name, say(words::CONNECTING), None),
        Notice::Connected(name) => (name, say(words::CONNECTED), Some(1_900)),
        Notice::Disconnected(name) => (name, say(words::DISCONNECTED), Some(1_600)),
        Notice::Failed(_) => (say(words::FAILED), say(words::FAILED_DO), Some(8_000)),
        Notice::Unpaired => (say(words::UNPAIRED), say(words::UNPAIRED_DO), Some(10_000)),
        Notice::Away => (say(words::AWAY), say(words::AWAY_DO), Some(8_000)),
        Notice::Hello { case: true } => (say(words::HELLO), say(words::HELLO_CASE), Some(7_000)),
        Notice::Hello { .. } => (say(words::HELLO), say(words::HELLO_ICON), Some(7_000)),
    }
}

fn clickable(notice: &Notice) -> bool {
    matches!(notice, Notice::Failed(_) | Notice::Unpaired | Notice::Away)
}

/// The shape of the bars and how bright they are.
fn shape(notice: &Notice, now: Time) -> (Heights, f32) {
    match notice {
        Notice::Connecting(_) => (paint::running(now as f32 / 1000.0), 1.0),
        Notice::Connected(_) | Notice::Hello { .. } => (SOUND, 1.0),
        _ => (SILENCE, 0.0),
    }
}

impl Stage {
    pub fn new(window: HWND) -> Self {
        // the same switch that turns off the animations of windows
        let mut moving = windows::core::BOOL(1);
        let _ = unsafe {
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut moving).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
        };
        Self { window, scene: None, still: !moving.as_bool() }
    }

    /// Returns when to call `frame`. `asked`: somebody has just clicked for it.
    pub fn show(&mut self, now: Time, notice: Notice, asked: bool) -> Option<u32> {
        // a film, a game or a presentation is more important
        let state = unsafe { SHQueryUserNotificationState() }.unwrap_or_default();
        let never = [QUNS_NOT_PRESENT, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&state);
        if never || state == QUNS_BUSY && !asked && self.scene.is_none() {
            self.close();
            return None;
        }

        let (title, line, stays) = what(&notice);
        let (screen, scale) = here();
        let px = |v: f32| (v * scale).round() as i32;
        let limit = px(340.0);
        let title = screen::text(title, px(15.0), Face::Title, limit);
        let line = screen::text(line, px(13.0), Face::Text, limit);
        let plate = paint::Notice::new(title, line, scale, language().is_rtl());
        let x = (screen.left + screen.right - plate.size().0 as i32) / 2;
        let y = screen.top + px(FROM_TOP - MARGIN);

        // one that is already there only changes its words
        let old = self.scene.take().filter(|s| s.leaves.is_none_or(|at| now < at));
        let (came, from) = match &old {
            Some(s) => (s.came, s.shape(now)),
            None => (now, shape(&notice, now)),
        };
        let scene = Scene { plate, scale, x, y, came, changed: now, from, leaves: stays.map(|ms| now + ms), notice };
        self.reach(clickable(&scene.notice));
        self.scene = Some(scene);
        let next = self.frame(now);
        unsafe {
            let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let _ = SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, how);
        }
        next
    }

    pub fn hide(&mut self, now: Time) -> Option<u32> {
        let scene = self.scene.as_mut()?;
        scene.leaves = Some(scene.leaves.map_or(now, |at| at.min(now)));
        self.frame(now)
    }

    /// A click on it: what it was about.
    pub fn clicked(&mut self) -> Option<Notice> {
        let notice = self.scene.as_ref().map(|s| s.notice.clone()).filter(clickable);
        if notice.is_some() {
            self.close();
        }
        notice
    }

    /// Draws one moment and returns when the next one is due.
    pub fn frame(&mut self, now: Time) -> Option<u32> {
        let still = self.still;
        let scene = self.scene.as_ref()?;
        let part = |since: Time, length: f32| if still { 1.0 } else { (now.saturating_sub(since) as f32 / length).min(1.0) };
        let come = part(scene.came, COME);
        let leave = match scene.leaves {
            Some(at) if now >= at => part(at, LEAVE),
            _ => 0.0,
        };
        if leave >= 1.0 {
            self.close();
            return None;
        }
        let (heights, alive) = scene.shape(now);
        let up = (1.0 - paint::ease(come)) + leave * leave;
        let y = scene.y - (up * WAY * scene.scale).round() as i32;
        let strength = paint::ease(come) * (1.0 - leave);
        screen::lay(self.window, &scene.plate.frame(heights, alive, scene.beam(now)), scene.x, y, strength);

        let moving = come < 1.0 || leave > 0.0 || part(scene.changed, CHANGE) < 1.0 || matches!(scene.notice, Notice::Connecting(_));
        Some(match scene.leaves {
            _ if moving => FRAME,
            Some(at) => (at.saturating_sub(now) as u32).max(1),
            None => FRAME,
        })
    }

    fn close(&mut self) {
        self.scene = None;
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
    }

    /// Lets the mouse touch it or go through.
    fn reach(&self, on: bool) {
        unsafe {
            let now = GetWindowLongPtrW(self.window, GWL_EXSTYLE);
            let through = WS_EX_TRANSPARENT.0 as isize;
            let wanted = if on { now & !through } else { now | through };
            if wanted != now {
                SetWindowLongPtrW(self.window, GWL_EXSTYLE, wanted);
            }
        }
    }
}

impl Scene {
    /// The light on the lower edge.
    fn beam(&self, now: Time) -> Beam {
        let part = (now.saturating_sub(self.changed) as f32 / CHANGE).min(1.0);
        match self.notice {
            Notice::Connecting(_) => Beam::Runs(now.saturating_sub(self.changed) as f32 / 1000.0),
            Notice::Connected(_) | Notice::Hello { .. } => Beam::Lit(paint::ease(part)),
            Notice::Disconnected(_) => Beam::Dark,
            Notice::Failed(_) | Notice::Unpaired | Notice::Away => Beam::Red,
        }
    }

    fn shape(&self, now: Time) -> (Heights, f32) {
        let part = (now.saturating_sub(self.changed) as f32 / CHANGE).min(1.0);
        let (heights, alive) = shape(&self.notice, now);
        let k = paint::ease(part);
        (paint::blend(self.from.0, heights, part), self.from.1 + (alive - self.from.1) * k)
    }
}

/// The screen with the mouse on it, without the taskbar, and its scale.
pub fn here() -> (windows::Win32::Foundation::RECT, f32) {
    unsafe {
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY);
        let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut about);
        let (mut dpi, mut same) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        (about.rcWork, dpi as f32 / 96.0)
    }
}
