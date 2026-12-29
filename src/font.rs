//! DejaVu Sans 13 px bitmaps, embedded as in Ruztpi Solitaire: no font file or font engine at run time.

use crate::art::Sprite;

static UI: &[u8] = include_bytes!("font/ui.bin");

struct Glyph {
    w: i32,
    h: i32,
    x: i32,
    y: i32,
    adv: i32,
    bits: &'static [u8],
}

pub struct Font {
    glyphs: Vec<Glyph>, // 95 regular, then 95 bold
}

impl Font {
    pub fn new() -> Font {
        let mut glyphs = Vec::with_capacity(190);
        let mut d = UI;
        while let [w, h, x, y, adv, rest @ ..] = d {
            let (bits, next) = rest.split_at(*w as usize * *h as usize);
            glyphs.push(Glyph {
                w: *w as i32,
                h: *h as i32,
                x: *x as i8 as i32,
                y: *y as i8 as i32,
                adv: *adv as i32,
                bits,
            });
            d = next;
        }
        Font { glyphs }
    }

    fn get(&self, ch: u8, bold: bool) -> &Glyph {
        let ch = if (32..=126).contains(&ch) { ch } else { b'?' };
        &self.glyphs[(ch - 32) as usize + if bold { 95 } else { 0 }]
    }

    pub fn width(&self, s: &str, bold: bool) -> i32 {
        s.bytes().map(|c| self.get(c, bold).adv).sum()
    }

    /// Draw ASCII text from `x` on the baseline `base`.
    pub fn text(&self, to: &mut Sprite, x: i32, base: i32, s: &str, bold: bool, color: u32) {
        let mut pen = x;
        for c in s.bytes() {
            let g = self.get(c, bold);
            let top = base - g.y - g.h;
            for (i, &a) in g.bits.iter().enumerate() {
                let (x, y) = (pen + g.x + i as i32 % g.w, top + i as i32 / g.w);
                to.blend(x, y, color, u32::from(a));
            }
            pen += g.adv;
        }
    }
}
