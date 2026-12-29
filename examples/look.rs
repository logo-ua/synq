//! Writes pictures of everything the program draws, to look at it on any system:
//!     cargo run --example look -- <folder>

#[path = "../src/paint.rs"]
#[allow(dead_code)]
mod paint;
use paint::*;
use std::io::Write;

/// Windows draws the text, and here is no Windows: a bar stands for it. A real one can be put into the
/// folder as a grey picture, <name>_title.pgm or <name>_line.pgm.
fn mask(file: &str, width: usize, height: usize) -> Mask {
    let Ok(raw) = std::fs::read(file) else { return Mask { width, height, cover: vec![70; width * height] } };
    let mut parts = raw.splitn(4, |b| *b == b'\n');
    parts.next();
    let size: Vec<usize> = std::str::from_utf8(parts.next().unwrap()).unwrap().split(' ').map(|n| n.parse().unwrap()).collect();
    parts.next();
    Mask { width: size[0], height: size[1], cover: parts.next().unwrap().to_vec() }
}

fn save(c: &Canvas, to: String, ground: [u8; 3]) {
    let mut f = std::fs::File::create(to).unwrap();
    writeln!(f, "P6\n{} {}\n255", c.width, c.height).unwrap();
    let mut out = Vec::new();
    for p in &c.pixels {
        let a = p >> 24;
        for (i, g) in ground.iter().enumerate() {
            out.push(((p >> (16 - 8 * i) & 255) + *g as u32 * (255 - a) / 255).min(255) as u8);
        }
    }
    f.write_all(&out).unwrap();
}

fn main() {
    let dir = std::env::args().nth(1).expect("a folder for the pictures");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, heights, alive, beam) in [
        ("connecting", running(0.35), 1.0, Beam::Runs(0.7)),
        ("connected", SOUND, 1.0, Beam::Lit(1.0)),
        ("disconnected", SILENCE, 0.0, Beam::Dark),
        ("failed", SILENCE, 0.0, Beam::Red),
    ] {
        let read = |part: &str, width, height| mask(&format!("{dir}/{name}_{part}.pgm"), width, height);
        let notice = Notice::new(read("title", 210, 24), read("line", 150, 18), 2.0, false);
        save(&notice.frame(heights, alive, beam), format!("{dir}/{name}.ppm"), [226, 234, 245]);
        save(&notice.frame(heights, alive, beam), format!("{dir}/{name}_night.ppm"), [24, 26, 34]);
    }
    for size in [16, 20, 24, 32, 48] {
        for (name, heights, strength) in [("on", SOUND, 1.0), ("off", SILENCE, 0.8), ("low", [0.12, 0.3, 0.45, 0.3, 0.12], 0.62), ("run", running(0.3), 1.0)] {
            save(&icon(size, WHITE, heights, strength), format!("{dir}/icon_{name}_{size}.ppm"), [32, 32, 36]);
            save(&icon(size, Colour(0, 0, 0), heights, strength), format!("{dir}/icond_{name}_{size}.ppm"), [238, 241, 246]);
        }
    }
}
