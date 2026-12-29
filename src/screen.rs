//! Carries what `paint` has drawn over to Windows: pictures, icons and text.

use crate::paint::{Canvas, Colour, Mask};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// A picture in memory that Windows can draw into and from.
struct Picture {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut u32,
    width: usize,
    height: usize,
}

impl Picture {
    fn new(width: usize, height: usize) -> Option<Self> {
        let about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // from the top down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut pixels = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(dc), &about, DIB_RGB_COLORS, &mut pixels, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            Some(Self { dc, bitmap, before: SelectObject(dc, bitmap.into()), pixels: pixels.cast(), width, height })
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.pixels, self.width * self.height)
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Our letters come with the program and are there only for it.
static OURS: [&[u8]; 2] = [include_bytes!("../res/text.ttf"), include_bytes!("../res/title.ttf")];

#[derive(Clone, Copy)]
pub enum Face {
    Text,
    Title,
}

/// Lets Windows know the letters; without them its own ones take their place.
pub fn load_letters() {
    for font in OURS {
        let mut count = 0;
        unsafe { AddFontMemResourceEx(font.as_ptr().cast(), font.len() as u32, None, &mut count) };
    }
}

/// Drawn so much larger and then made smaller, letters have smooth edges both ways.
const FINER: i32 = 4;

/// Draws a line of text, never wider than `limit`.
pub fn text(text: &str, size: i32, face: Face, limit: i32) -> Mask {
    let way = if crate::speech::language().is_rtl() { DT_RTLREADING | DT_RIGHT } else { DT_LEFT };
    let mut letters: Vec<u16> = text.encode_utf16().collect();
    let font = |name: PCWSTR, weight: i32| unsafe {
        CreateFontW(
            -size * FINER, 0, 0, 0, weight, 0, 0, 0,
            DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, FONT_QUALITY(ANTIALIASED_QUALITY.0), 0, name,
        )
    };
    let mut ours = match face {
        Face::Text => font(w!("Plate Text"), 400),
        Face::Title => font(w!("Plate Title"), 400),
    };
    unsafe {
        let mask = (|| {
            let measure = Picture::new(1, 1)?;
            let mut before = SelectObject(measure.dc, ours.into());
            // a name can have any letters at all
            let mut found = vec![0u16; letters.len()];
            let known = GetGlyphIndicesW(measure.dc, PCWSTR(letters.as_ptr()), letters.len() as i32, found.as_mut_ptr(), GGI_MARK_NONEXISTING_GLYPHS);
            if known == GDI_ERROR as u32 || found.contains(&0xffff) {
                SelectObject(measure.dc, before);
                let _ = DeleteObject(ours.into());
                ours = font(w!("Segoe UI"), if matches!(face, Face::Title) { 600 } else { 400 });
                before = SelectObject(measure.dc, ours.into());
            }
            let mut place = RECT::default();
            DrawTextW(measure.dc, &mut letters, &mut place, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX | way);
            SelectObject(measure.dc, before);
            let whole = |v: i32| (v + FINER - 1) / FINER;
            let (width, height) = (whole(place.right).clamp(1, limit), whole(place.bottom).max(1));

            let mut picture = Picture::new((width * FINER) as usize, (height * FINER) as usize)?;
            let before = SelectObject(picture.dc, ours.into());
            SetBkMode(picture.dc, TRANSPARENT);
            SetTextColor(picture.dc, COLORREF(0xffffff));
            place = RECT { left: 0, top: 0, right: width * FINER, bottom: height * FINER };
            DrawTextW(picture.dc, &mut letters, &mut place, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | way);
            SelectObject(picture.dc, before);
            let (width, height, finer) = (width as usize, height as usize, FINER as usize);
            let pixels = picture.pixels();
            let cover = (0..width * height)
                .map(|i| {
                    let (x, y) = (i % width * finer, i / width * finer);
                    let sum: u32 = (0..finer * finer).map(|n| pixels[(y + n / finer) * width * finer + x + n % finer] >> 8 & 255).sum();
                    (sum / (finer * finer) as u32) as u8
                })
                .collect();
            Some(Mask { width, height, cover })
        })();
        let _ = DeleteObject(ours.into());
        mask.unwrap_or(Mask { width: 1, height: 1, cover: vec![0] })
    }
}

/// Puts a picture with soft edges on the screen, `strength` from 0 to 1.
pub fn lay(window: HWND, canvas: &Canvas, x: i32, y: i32, strength: f32) {
    let Some(mut picture) = Picture::new(canvas.width, canvas.height) else { return };
    picture.pixels().copy_from_slice(&canvas.pixels);
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: (strength.clamp(0.0, 1.0) * 255.0) as u8,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let size = SIZE { cx: canvas.width as i32, cy: canvas.height as i32 };
    unsafe {
        let _ = UpdateLayeredWindow(
            window, None, Some(&POINT { x, y }), Some(&size), Some(picture.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA,
        );
    }
}

/// Icons keep colour and transparency apart, and there is only one colour here.
pub fn icon(canvas: &Canvas, colour: Colour) -> Option<HICON> {
    let mut picture = Picture::new(canvas.width, canvas.height)?;
    let solid = (colour.0 as u32) << 16 | (colour.1 as u32) << 8 | colour.2 as u32;
    for (to, from) in picture.pixels().iter_mut().zip(&canvas.pixels) {
        *to = from & 0xff00_0000 | if from >> 24 == 0 { 0 } else { solid };
    }
    unsafe {
        let mask = CreateBitmap(canvas.width as i32, canvas.height as i32, 1, 1, None);
        // the picture must not be in use while Windows copies it
        SelectObject(picture.dc, picture.before);
        let about = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: picture.bitmap };
        let icon = CreateIconIndirect(&about).ok();
        let _ = DeleteObject(mask.into());
        icon
    }
}
