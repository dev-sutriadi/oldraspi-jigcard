//! 60 card pictures (12 scenes x 5 palettes), drawn with X11 primitives.
//! No image files and no decoder; each picture is rendered once per round.

use std::collections::HashMap;
use std::os::raw::{c_int, c_uint};
use x11::xlib::*;

/// Cached colour allocation; works on 16-bit and 24-bit displays.
pub struct Painter {
    pub d: *mut Display,
    pub gc: GC,
    colors: HashMap<u32, u64>,
}

impl Painter {
    pub fn new(d: *mut Display, gc: GC) -> Self {
        Painter { d, gc, colors: HashMap::new() }
    }

    pub fn color(&mut self, rgb: u32) {
        let d = self.d;
        let pixel = *self.colors.entry(rgb).or_insert_with(|| unsafe {
            let mut c: XColor = std::mem::zeroed();
            c.red = (((rgb >> 16) & 255) * 257) as u16;
            c.green = (((rgb >> 8) & 255) * 257) as u16;
            c.blue = ((rgb & 255) * 257) as u16;
            XAllocColor(d, XDefaultColormap(d, XDefaultScreen(d)), &mut c);
            c.pixel as u64
        });
        unsafe {
            XSetForeground(self.d, self.gc, pixel as _);
        }
    }

    pub fn fill(&mut self, t: Drawable, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        self.color(rgb);
        unsafe {
            XFillRectangle(self.d, t, self.gc, x, y, w.max(0) as c_uint, h.max(0) as c_uint);
        }
    }
}

/// Drawing surface using a 0..100 coordinate system.
struct Pen<'a> {
    p: &'a mut Painter,
    t: Drawable,
    size: i32,
}

impl Pen<'_> {
    fn at(&self, v: i32) -> i32 {
        v * self.size / 100
    }
    fn r(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (a, b) = (self.at(x), self.at(y));
        let (w, h) = (self.at(x + w) - a, self.at(y + h) - b);
        self.p.fill(self.t, a, b, w, h, c);
    }
    fn e(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: u32) {
        self.p.color(c);
        unsafe {
            XFillArc(
                self.p.d, self.t, self.p.gc,
                self.at(cx - rx), self.at(cy - ry),
                self.at(2 * rx) as c_uint, self.at(2 * ry) as c_uint,
                0, 360 * 64,
            );
        }
    }
    fn poly(&mut self, pts: &[(i32, i32)], c: u32) {
        let mut v: Vec<XPoint> = pts
            .iter()
            .map(|&(x, y)| XPoint { x: self.at(x) as i16, y: self.at(y) as i16 })
            .collect();
        self.p.color(c);
        unsafe {
            XFillPolygon(self.p.d, self.t, self.p.gc, v.as_mut_ptr(), v.len() as c_int, Complex, CoordModeOrigin);
        }
    }
}

/// sky top, sky bottom, ground, main, accent, light
const PALETTES: [[u32; 6]; 5] = [
    [0x2E9BE6, 0x9ADBF5, 0x4CAF50, 0xE53935, 0xFFD23F, 0xFFFFFF], // day
    [0x6A2C70, 0xF08A5D, 0x8D4A2F, 0x2B2D5C, 0xFFE066, 0xFFE8D6], // dusk
    [0x0B1030, 0x27357A, 0x1F4D45, 0x8E5BD9, 0x49E0D0, 0xE8ECFF], // night
    [0xF7A8C4, 0xFFE3EC, 0x8BC34A, 0x1E88A8, 0xFF7043, 0xFFFDF5], // spring
    [0xF2B134, 0xFCE5A8, 0xC9783B, 0x00796B, 0xB03A2E, 0xFFF6E0], // desert
];

/// One frame colour per scene. Sky colours tell the palettes apart and the
/// frame tells the scenes apart, so no two sets share an identical corner tile.
const MATS: [u32; 12] = [
    0xFF1744, 0xFF9100, 0xFFEA00, 0x76FF03, 0x00C853, 0x00E5FF,
    0x2979FF, 0x651FFF, 0xF500AB, 0x8D5524, 0x101010, 0xBDBDBD,
];

/// Render picture `set` (0..60) into the `size` x `size` drawable `t`.
pub fn draw(p: &mut Painter, t: Drawable, size: i32, set: u8) {
    let scene = set % 12;
    let [sky, haze, ground, main, accent, light] = PALETTES[(set / 12) as usize % 5];
    let dark = 0x33261F;
    let mut g = Pen { p, t, size };

    g.r(0, 0, 100, 40, sky);
    g.r(0, 40, 100, 30, haze);
    g.r(0, 70, 100, 30, ground);
    g.e(80, 18, 9, 9, accent);
    g.e(20, 18, 11, 6, light);
    g.e(29, 21, 10, 5, light);

    match scene {
        0 => {
            // mountains
            g.poly(&[(0, 70), (34, 24), (68, 70)], main);
            g.poly(&[(34, 70), (70, 36), (100, 70)], dark);
            g.poly(&[(26, 35), (34, 24), (42, 35), (34, 39)], light);
            g.e(52, 85, 28, 7, haze);
        }
        1 => {
            // house
            g.r(24, 46, 52, 38, light);
            g.poly(&[(18, 48), (50, 20), (82, 48)], main);
            g.r(42, 62, 15, 22, dark);
            g.r(29, 54, 11, 11, sky);
            g.r(61, 54, 11, 11, sky);
            g.r(66, 25, 7, 14, dark);
        }
        2 => {
            // tree
            g.r(44, 50, 12, 36, dark);
            g.e(50, 36, 24, 20, main);
            g.e(34, 48, 16, 14, main);
            g.e(67, 47, 17, 14, main);
            for &(x, y) in &[(40, 32), (62, 40), (32, 50), (52, 48), (70, 52)] {
                g.e(x, y, 4, 4, accent);
            }
        }
        3 => {
            // sailboat
            g.r(0, 66, 100, 34, main);
            g.r(48, 18, 3, 54, dark);
            g.poly(&[(52, 20), (52, 64), (84, 64)], light);
            g.poly(&[(46, 28), (46, 64), (20, 64)], accent);
            g.poly(&[(18, 70), (84, 70), (70, 84), (32, 84)], dark);
            g.r(8, 90, 26, 3, light);
            g.r(62, 92, 30, 3, light);
        }
        4 => {
            // flower in a pot
            g.r(48, 40, 5, 34, 0x2E7D32);
            g.e(38, 62, 11, 5, 0x2E7D32);
            g.e(63, 56, 11, 5, 0x2E7D32);
            for &(x, y) in &[(50, 22), (65, 33), (60, 50), (40, 50), (35, 33)] {
                g.e(x, y, 11, 11, main);
            }
            g.e(50, 37, 10, 10, accent);
            g.poly(&[(32, 72), (68, 72), (62, 94), (38, 94)], dark);
        }
        5 => {
            // hot-air balloon
            g.e(50, 36, 27, 28, main);
            g.e(50, 36, 14, 28, accent);
            g.e(50, 36, 4, 28, light);
            g.poly(&[(30, 54), (70, 54), (57, 72), (43, 72)], main);
            g.r(45, 72, 2, 10, dark);
            g.r(54, 72, 2, 10, dark);
            g.r(42, 80, 17, 12, dark);
        }
        6 => {
            // domed palace
            g.r(16, 50, 68, 36, accent);
            g.e(50, 46, 19, 20, main);
            g.r(48, 16, 4, 12, dark);
            g.r(10, 34, 11, 52, light);
            g.r(79, 34, 11, 52, light);
            g.e(15, 34, 7, 9, main);
            g.e(84, 34, 7, 9, main);
            for x in [26, 45, 64] {
                g.e(x + 5, 66, 5, 6, dark);
                g.r(x, 66, 10, 20, dark);
            }
        }
        7 => {
            // fish under water
            g.r(0, 30, 100, 70, main);
            g.e(46, 56, 26, 17, accent);
            g.poly(&[(68, 56), (90, 38), (90, 74)], accent);
            g.r(44, 40, 6, 32, light);
            g.e(30, 50, 5, 5, light);
            g.e(29, 50, 2, 2, dark);
            g.e(14, 38, 4, 4, light);
            g.e(22, 28, 3, 3, light);
            g.poly(&[(8, 100), (15, 70), (22, 100)], ground);
            g.poly(&[(74, 100), (84, 78), (92, 100)], ground);
        }
        8 => {
            // bottles on a shelf
            g.r(6, 82, 88, 7, dark);
            g.r(16, 50, 18, 32, main);
            g.r(21, 30, 8, 22, main);
            g.e(50, 66, 15, 16, accent);
            g.r(46, 36, 8, 18, accent);
            g.r(68, 44, 17, 38, light);
            g.r(72, 24, 9, 22, light);
            g.r(68, 58, 17, 8, main);
        }
        9 => {
            // cactus
            g.r(42, 28, 16, 62, 0x2E7D32);
            g.e(50, 29, 8, 9, 0x2E7D32);
            g.r(20, 50, 24, 9, 0x2E7D32);
            g.r(20, 34, 10, 20, 0x2E7D32);
            g.r(56, 62, 24, 9, 0x2E7D32);
            g.r(70, 46, 10, 22, 0x2E7D32);
            g.e(50, 20, 6, 5, main);
            g.e(25, 33, 5, 4, main);
            g.r(32, 88, 36, 6, dark);
        }
        10 => {
            // lighthouse
            g.r(0, 74, 100, 26, dark);
            g.poly(&[(38, 82), (43, 30), (59, 30), (64, 82)], light);
            g.poly(&[(41, 54), (42, 43), (60, 43), (61, 54)], main);
            g.poly(&[(39, 74), (40, 64), (62, 64), (63, 74)], main);
            g.r(43, 20, 16, 11, accent);
            g.poly(&[(40, 21), (51, 9), (62, 21)], main);
            g.poly(&[(43, 23), (0, 10), (0, 40)], accent);
        }
        _ => {
            // car
            g.r(0, 76, 100, 14, dark);
            for x in [8, 38, 68] {
                g.r(x, 82, 18, 3, light);
            }
            g.poly(&[(28, 54), (38, 36), (66, 36), (78, 54)], main);
            g.r(12, 52, 76, 22, main);
            g.poly(&[(36, 52), (42, 41), (50, 41), (50, 52)], sky);
            g.poly(&[(55, 52), (55, 41), (63, 41), (70, 52)], sky);
            g.e(29, 75, 10, 10, 0x111111);
            g.e(71, 75, 10, 10, 0x111111);
            g.e(29, 75, 4, 4, light);
            g.e(71, 75, 4, 4, light);
            g.r(82, 56, 6, 6, accent);
        }
    }

    // Scene-coloured mat on the outer edge: also shows which corner a tile is.
    let mat = MATS[(scene % 12) as usize];
    g.r(0, 0, 100, 5, mat);
    g.r(0, 95, 100, 5, mat);
    g.r(0, 0, 5, 100, mat);
    g.r(95, 0, 5, 100, mat);
}
