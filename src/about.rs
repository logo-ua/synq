//! The window that tells about the program. It is drawn by the code the installers
//! are drawn by, see src/dash, and is there only while it is open.

use crate::speech::{language, say};
use crate::tray::NAME;
use crate::{stage, words};
use windows::core::{BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;

#[repr(C)]
struct About {
    which: i32,
    rtl: BOOL,
    title: PCWSTR,
    tagline: PCWSTR,
    version: PCWSTR,
    licenses: PCWSTR,
    licenses_file: PCWSTR,
    /// The window it belongs to; we have none.
    owner: HWND,
}

extern "C" {
    /// Takes everything it needs with it before it returns.
    fn plate_about(about: *const About, scale: f32);
}

/// Our place among the programs of the family, as in src/dash/themes.h.
const SYNQ: i32 = 3;

pub fn open() {
    let version = words::VERSION.with(language(), &[("v", env!("CARGO_PKG_VERSION"))]);
    let file = std::env::current_exe().map(|exe| exe.with_file_name("licenses.txt")).unwrap_or_default();
    let texts = [say(words::ABOUT).to_owned(), say(words::TAGLINE).into(), version, say(words::LICENSES).into(), file.display().to_string()];
    let [title, tagline, version, licenses, file] = texts.map(HSTRING::from);
    debug_assert!(title.to_string_lossy().contains(NAME) || language() as usize != 0);
    let about = About {
        which: SYNQ,
        rtl: language().is_rtl().into(),
        title: PCWSTR(title.as_ptr()),
        tagline: PCWSTR(tagline.as_ptr()),
        version: PCWSTR(version.as_ptr()),
        licenses: PCWSTR(licenses.as_ptr()),
        licenses_file: PCWSTR(file.as_ptr()),
        owner: HWND::default(),
    };
    unsafe { plate_about(&about, stage::here().1) };
}
