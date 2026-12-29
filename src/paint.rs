//! Draws the few things there are to see: five bars that lie still as dots, move
//! while connecting and stand as a wave of sound when connected; and the plate
//! they appear in. Plain arithmetic, so no graphics library has to be loaded.

use std::f32::consts::FRAC_1_SQRT_2;

/// Pixels as Windows wants them: blue, green, red, alpha, already multiplied.
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

#[derive(Clone, Copy)]
pub struct Colour(pub u8, pub u8, pub u8);

pub const WHITE: Colour = Colour(255, 255, 255);

// the colours of the family in violet light, see dash/themes.py
const INK: Colour = Colour(0xef, 0xf0, 0xfe);
const MUTE: Colour = Colour(0xb9, 0xb8, 0xe0);
const STILL: Colour = Colour(0x82, 0x7f, 0xa9);
const LINE: Colour = Colour(0x40, 0x3b, 0x63);
const TRACK: Colour = Colour(0x2b, 0x26, 0x44);
const HORIZON: Colour = Colour(0xc3, 0xa9, 0xf0);
const BRIGHT: Colour = Colour(0x3a, 0x2c, 0x6c);
const BODY: [Colour; 2] = [Colour(0x27, 0x17, 0x54), Colour(0x0d, 0x09, 0x1d)];
const LIGHT: [Colour; 4] = [Colour(0x7d, 0x45, 0xfa), Colour(0x96, 0x60, 0xfb), Colour(0xb5, 0x8c, 0xff), Colour(0xdf, 0xcb, 0xff)];
const RED: Colour = Colour(0xff, 0x6a, 0x5e);

pub const BARS: usize = 5;
pub type Heights = [f32; BARS];

/// Heights from 0, a dot, to 1.
pub const SILENCE: Heights = [0.0; BARS];
pub const SOUND: Heights = [0.3, 0.68, 1.0, 0.68, 0.3];

/// A wave running through the bars, `t` in seconds.
pub fn running(t: f32) -> Heights {
    std::array::from_fn(|i| {
        let swing = (t * 7.4 - i as f32 * 0.95).sin() * 0.5 + 0.5;
        0.06 + 0.72 * swing * swing
    })
}

pub fn blend(from: Heights, to: Heights, part: f32) -> Heights {
    let k = ease(part);
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k)
}

/// Quick at first, then settling.
pub fn ease(part: f32) -> f32 {
    1.0 - (1.0 - part.clamp(0.0, 1.0)).powi(3)
}

/// A plate with two corners cut: above on the left and below on the right.
#[derive(Clone, Copy)]
struct Plate {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    cut: f32,
}

impl Plate {
    /// How far a point is outside, negative inside.
    fn outside(&self, px: f32, py: f32) -> f32 {
        let (left, top) = (px - self.x, py - self.y);
        let (right, below) = (self.w - left, self.h - top);
        let (dx, dy) = ((-left).max(-right), (-top).max(-below));
        let square = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0);
        if self.cut <= 0.0 {
            return square;
        }
        square.max((self.cut - left - top) * FRAC_1_SQRT_2).max((self.cut - right - below) * FRAC_1_SQRT_2)
    }

    /// The same, smaller by `by` on every side.
    fn inner(&self, by: f32) -> Self {
        Self { x: self.x + by, y: self.y + by, w: self.w - 2.0 * by, h: self.h - 2.0 * by, cut: self.cut - by * 0.586 }
    }
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, pixels: vec![0; width * height] }
    }

    /// Lays a colour over what is there, `cover` from 0 to 1.
    fn put(&mut self, x: usize, y: usize, c: Colour, cover: f32) {
        if cover <= 0.0 || x >= self.width || y >= self.height {
            return;
        }
        let a = (cover.min(1.0) * 255.0 + 0.5) as u32;
        let under = &mut self.pixels[y * self.width + x];
        let mix = |shift: u32, value: u32| {
            let below = *under >> shift & 255;
            (value * a + below * (255 - a) + 127) / 255
        };
        *under = mix(24, 255) << 24 | mix(16, c.0 as u32) << 16 | mix(8, c.1 as u32) << 8 | mix(0, c.2 as u32);
    }

    /// Fills a plate; `paint` gives the colour and its strength for a place in it,
    /// both ways from 0 to 1.
    fn fill(&mut self, p: Plate, paint: impl Fn(f32, f32) -> (Colour, f32)) {
        for py in p.y.floor().max(0.0) as usize..((p.y + p.h).ceil().max(0.0) as usize).min(self.height) {
            for px in p.x.floor().max(0.0) as usize..((p.x + p.w).ceil().max(0.0) as usize).min(self.width) {
                let (cx, cy) = (px as f32 + 0.5, py as f32 + 0.5);
                let cover = (0.5 - p.outside(cx, cy)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let (c, strength) = paint(((cx - p.x) / p.w).clamp(0.0, 1.0), ((cy - p.y) / p.h).clamp(0.0, 1.0));
                    self.put(px, py, c, cover * strength);
                }
            }
        }
    }

    /// The five bars inside a box; `width` and `gap` are those of a single bar.
    pub fn bars(&mut self, x: f32, y: f32, height: f32, width: f32, gap: f32, heights: Heights, paint: impl Fn(f32) -> Colour) {
        for (i, part) in heights.into_iter().enumerate() {
            let h = width + (height - width) * part;
            let top = y + (height - h) / 2.0;
            // where the pixels are too few for a cut corner it stays square
            let cut = if width < 3.0 { 0.0 } else { width * 0.5 };
            // colours run along the whole box, not along each bar
            self.fill(Plate { x: x + i as f32 * (width + gap), y: top, w: width, h, cut }, |_, k| (paint((top - y + k * h) / height), 1.0));
        }
    }

    /// As in a mirror.
    fn turn(&mut self) {
        self.pixels.chunks_exact_mut(self.width).for_each(<[u32]>::reverse);
    }

    /// Text as a map of how much of each pixel it covers.
    pub fn text(&mut self, x: usize, y: usize, text: &Mask, c: Colour) {
        for ty in 0..text.height {
            for tx in 0..text.width {
                self.put(x + tx, y + ty, c, text.cover[ty * text.width + tx] as f32 / 255.0);
            }
        }
    }
}

fn between(a: Colour, b: Colour, k: f32) -> Colour {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k.clamp(0.0, 1.0)) as u8;
    Colour(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// The light of the family from its dark end to its bright one.
fn light(k: f32) -> Colour {
    let s = k.clamp(0.0, 1.0) * 3.0;
    let i = (s as usize).min(2);
    between(LIGHT[i], LIGHT[i + 1], s - i as f32)
}

pub struct Mask {
    pub width: usize,
    pub height: usize,
    pub cover: Vec<u8>,
}

impl Mask {
    fn turned(mut self) -> Self {
        self.cover.chunks_exact_mut(self.width.max(1)).for_each(<[u8]>::reverse);
        self
    }
}

// -------------------------------------------------------------------- the notice

/// Room for the shadow around the plate.
pub const MARGIN: f32 = 24.0;
const HEIGHT: f32 = 58.0;
const CUT: f32 = 15.0;
/// Where the words begin.
const WORDS: f32 = 68.0;

/// The line along the lower edge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Beam {
    Dark,
    /// A light runs along; the time in seconds.
    Runs(f32),
    /// Lit so far from the left, from 0 to 1.
    Lit(f32),
    Red,
}

/// The plate with its words; bars and light go on top for every frame.
pub struct Notice {
    base: Canvas,
    scale: f32,
    /// In Hebrew it is read from the right. Everything is drawn the usual way and
    /// turned around at the end; the words were turned before, so they come out right.
    turned: bool,
}

impl Notice {
    pub fn new(title: Mask, line: Mask, scale: f32, turned: bool) -> Self {
        let (title, line) = if turned { (title.turned(), line.turned()) } else { (title, line) };
        let s = |v: f32| (v * scale).round();
        let text_width = title.width.max(line.width) as f32;
        let width = (s(WORDS) + text_width + s(30.0)).max(s(208.0));
        let (margin, height) = (s(MARGIN), s(HEIGHT));
        let mut base = Canvas::new((width + 2.0 * margin) as usize, (height + 2.0 * margin) as usize);

        let plate = Plate { x: margin, y: margin, w: width, h: height, cut: s(CUT) };
        for py in 0..base.height {
            for px in 0..base.width {
                // a soft shadow that falls a little downwards and begins under the edge
                let d = plate.outside(px as f32 + 0.5, py as f32 + 0.5 - s(4.0));
                let far = ((d + s(9.0)) / s(MARGIN - 4.0 + 9.0)).clamp(0.0, 1.0);
                base.put(px, py, Colour(0, 0, 0), 0.5 * (1.0 - far).powi(3));
            }
        }
        // the thin edge is brightest where the light comes from
        let hair = s(1.0).max(1.0);
        base.fill(plate, |x, y| (between(LIGHT[1], LINE, (x * 1.5 + y * 0.5).min(1.0)), 1.0));
        let body = plate.inner(hair);
        base.fill(body, |x, y| {
            // one facet stands behind the bars
            let facet = x * body.w + y * body.h * 0.34 < s(WORDS + 4.0);
            let ground = between(BODY[0], BODY[1], x * 1.15 + y * 0.12);
            (if facet { between(ground, BRIGHT, 0.55 - 0.4 * y) } else { ground }, 1.0)
        });
        // light on the upper edge
        base.fill(Plate { h: hair, cut: 0.0, x: margin + plate.cut, w: width - plate.cut, ..plate }, |x, _| {
            (HORIZON, 1.0 - (x * 2.0 - 0.9).abs().min(1.0))
        });

        let gap = s(1.0);
        let block = title.height as f32 + gap + line.height as f32;
        let (x, y) = (margin + s(WORDS), margin + ((height - block) / 2.0).round());
        base.text(x as usize, y as usize, &title, INK);
        base.text(x as usize, (y + title.height as f32 + gap) as usize, &line, MUTE);
        Self { base, scale, turned }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.base.width, self.base.height)
    }

    /// `alive` from 0, grey, to 1, lit.
    pub fn frame(&self, heights: Heights, alive: f32, beam: Beam) -> Canvas {
        let s = |v: f32| v * self.scale;
        let mut c = Canvas { width: self.base.width, height: self.base.height, pixels: self.base.pixels.clone() };
        c.bars(s(MARGIN + 21.0).round(), s(MARGIN + 16.0).round(), s(26.0), s(3.8), s(2.6), heights, |k| {
            // from white above to the full colour below
            let lit = if k < 0.3 { between(WHITE, LIGHT[3], k / 0.3) } else { between(LIGHT[3], LIGHT[1], (k - 0.3) / 0.7) };
            between(STILL, lit, alive)
        });

        let (left, right) = (s(MARGIN).round(), c.width as f32 - s(MARGIN).round() - s(CUT).round());
        let thick = s(2.0).round().max(2.0);
        let line = Plate { x: left, y: c.height as f32 - s(MARGIN).round() - thick, w: right - left, h: thick, cut: 0.0 };
        match beam {
            Beam::Dark => {}
            Beam::Runs(t) => c.fill(line, |x, _| {
                let at = (t * 0.62).fract() * 1.5 - 0.25;
                let near = (1.0 - (x - at).abs() / 0.22).max(0.0);
                (between(TRACK, light(near), near), 1.0)
            }),
            Beam::Lit(part) => c.fill(line, |x, _| if x <= part { (light(x / part.max(0.01)), 1.0) } else { (TRACK, 1.0) }),
            Beam::Red => c.fill(line, |x, _| (RED, 0.9 - 0.75 * x)),
        }
        if self.turned {
            c.turn();
        }
        c
    }
}

// -------------------------------------------------------------------- next to the clock

/// The icon in one colour, like the ones Windows draws itself. Whole pixels, so
/// it stays sharp at 16.
pub fn icon(size: usize, colour: Colour, heights: Heights, strength: f32) -> Canvas {
    let mut c = Canvas::new(size, size);
    let bar = (size as f32 / 8.0).round().max(2.0);
    let gap = ((size as f32 - bar * 5.0) / 5.0).floor().max(1.0);
    let used = bar * 5.0 + gap * 4.0;
    let left = ((size as f32 - used) / 2.0).floor();
    let height = (size as f32 * 0.86 / 2.0).round() * 2.0;
    let snapped = heights.map(|h| {
        let pixels = bar + (height - bar) * h;
        ((pixels / 2.0).round() * 2.0 - bar) / (height - bar)
    });
    c.bars(left, (size as f32 - height) / 2.0, height, bar, gap, snapped, |_| colour);
    if strength < 1.0 {
        for p in &mut c.pixels {
            *p = (0..4).fold(0, |all, i| all | (((*p >> (i * 8) & 255) as f32 * strength) as u32) << (i * 8));
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_cut() {
        let p = Plate { x: 0.0, y: 0.0, w: 100.0, h: 60.0, cut: 20.0 };
        assert!(p.outside(50.0, 30.0) == -30.0); // the middle
        assert!(p.outside(100.0, 30.0).abs() < 1e-3);
        assert!(p.outside(3.0, 3.0) > 9.0 && p.outside(97.0, 57.0) > 9.0); // these two are gone
        assert!(p.outside(97.0, 3.0) < 0.0 && p.outside(3.0, 57.0) < 0.0); // and these are not
        let q = p.inner(2.0);
        assert!((q.outside(12.0, 8.0) - p.outside(12.0, 8.0) - 2.0).abs() < 0.01); // the cut moves as far as the sides
    }

    #[test]
    fn nothing_is_brighter_than_its_alpha() {
        let mask = || Mask { width: 90, height: 18, cover: (0..90 * 18).map(|i| (i % 256) as u8).collect() };
        let notice = Notice::new(mask(), mask(), 1.5, false);
        for beam in [Beam::Dark, Beam::Runs(0.7), Beam::Lit(0.6), Beam::Red] {
            for p in notice.frame(SOUND, 1.0, beam).pixels {
                let a = p >> 24;
                assert!((p >> 16 & 255) <= a && (p >> 8 & 255) <= a && (p & 255) <= a);
            }
        }
    }

    #[test]
    fn a_turned_plate_is_the_mirror_of_the_other() {
        let mask = || Mask { width: 90, height: 18, cover: (0..90 * 18).map(|i| (i % 256) as u8).collect() };
        let frame = |turned: bool, mask: Mask, line: Mask| Notice::new(mask, line, 1.0, turned).frame(SOUND, 1.0, Beam::Lit(0.4));
        let (plain, mut turned) = (frame(false, mask(), mask()), frame(true, mask().turned(), mask().turned()));
        turned.turn();
        assert!(plain.pixels == turned.pixels);
    }

    #[test]
    fn the_light_goes_all_the_way() {
        let mask = || Mask { width: 90, height: 18, cover: vec![0; 90 * 18] };
        let notice = Notice::new(mask(), mask(), 1.0, false);
        let row = notice.size().1 - MARGIN as usize - 1;
        let lit = |beam: Beam| {
            let c = notice.frame(SILENCE, 0.0, beam);
            (0..c.width).filter(|x| c.pixels[row * c.width + x] >> 8 & 255 > 0x44).count()
        };
        assert!(lit(Beam::Lit(0.0)) < 4);
        assert!(lit(Beam::Lit(1.0)) > lit(Beam::Lit(0.5)) + 60);
        for t in 0..60 {
            assert!(lit(Beam::Runs(t as f32 / 20.0)) < 120);
        }
    }

    #[test]
    fn the_icon_is_even_and_sharp() {
        for size in [16, 20, 24, 32] {
            let c = icon(size, WHITE, SOUND, 1.0);
            let column = |x: usize| (0..size).map(|y| c.pixels[y * size + x] >> 24).sum::<u32>();
            let sums: Vec<u32> = (0..size).map(column).collect();
            assert!(sums.iter().filter(|s| **s > 0).count() >= size * 10 / 16, "{size}: {sums:?}");
            assert!(c.pixels.iter().any(|p| *p == u32::MAX), "{size}");
        }
    }

    #[test]
    fn waves_stay_in_the_box() {
        for i in 0..500 {
            assert!(running(i as f32 * 0.013).iter().all(|h| (0.0..=1.0).contains(h)));
        }
        assert_eq!(blend(SILENCE, SOUND, 1.0), SOUND);
        assert_eq!(blend(SILENCE, SOUND, 0.0), SILENCE);
    }
}
