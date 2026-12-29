//! A short diary in %LOCALAPPDATA%\SYNQ\log.txt: enough to find out later why
//! something did not connect. It never grows over a limit and holds no addresses.

use std::{fmt, fs, io::Write, path::PathBuf, sync::Mutex};
use windows::Win32::System::SystemInformation::GetLocalTime;

const LIMIT: u64 = 128 * 1024;

struct Diary {
    path: PathBuf,
    file: fs::File,
    size: u64,
}

static DIARY: Mutex<Option<Diary>> = Mutex::new(None);

pub fn open() {
    let Some(folder) = std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("SYNQ")) else { return };
    let _ = fs::create_dir_all(&folder);
    *DIARY.lock().unwrap() = Diary::at(folder.join("log.txt"));
    std::panic::set_hook(Box::new(|why| write(format_args!("!! {why}"))));
}

impl Diary {
    fn at(path: PathBuf) -> Option<Self> {
        let file = fs::OpenOptions::new().create(true).append(true).open(&path).ok()?;
        let size = file.metadata().map_or(0, |m| m.len());
        Some(Self { path, file, size })
    }

    /// The older half makes room.
    fn shorten(&mut self) -> Option<()> {
        let all = fs::read(&self.path).ok()?;
        let half = all.len() / 2;
        let start = half + all[half..].iter().position(|b| *b == b'\n')? + 1;
        fs::write(&self.path, &all[start..]).ok()?;
        *self = Self::at(self.path.clone())?;
        Some(())
    }
}

pub fn write(what: fmt::Arguments) {
    let t = unsafe { GetLocalTime() };
    let line = format!(
        "{:02}.{:02} {:02}:{:02}:{:02}.{:03}  {what}\r\n",
        t.wDay, t.wMonth, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    );
    // try_lock: a panic inside must not wait for itself
    let Ok(mut diary) = DIARY.try_lock().or_else(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        DIARY.try_lock()
    }) else {
        return;
    };
    if let Some(diary) = diary.as_mut() {
        let _ = diary.file.write_all(line.as_bytes());
        diary.size += line.len() as u64;
        if diary.size > LIMIT {
            diary.shorten();
        }
    }
}

#[macro_export]
macro_rules! note {
    ($($what:tt)*) => { $crate::log::write(format_args!($($what)*)) };
}
