//! 206 card pictures (cut from sheets by `tools/photos.py`), scaled into
//! an off-screen sprite and uploaded once per round.

use std::collections::HashMap;
use std::os::raw::c_uint;
use x11::xlib::*;

/// RGB pixel buffer a picture is rasterised into.
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Sprite {
    pub fn new(w: i32, h: i32, rgb: u32) -> Sprite {
        Sprite {
            w,
            h,
            px: vec![rgb; (w * h) as usize],
        }
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                self.px[(yy * self.w + xx) as usize] = rgb;
            }
        }
    }

    /// Mix `rgb` over one pixel with coverage `a` (0..=255).
    pub fn blend(&mut self, x: i32, y: i32, rgb: u32, a: u32) {
        if a == 0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let p = &mut self.px[(y * self.w + x) as usize];
        let old = *p;
        let mix = |sh: u32| (((rgb >> sh & 255) * a + (old >> sh & 255) * (255 - a)) / 255) << sh;
        *p = mix(16) | mix(8) | mix(0);
    }
}

/// Scale an 8-bit channel into the bits selected by a visual's mask.
fn channel(v: u32, mask: u64) -> u64 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let max = mask >> shift;
    (v as u64 * max / 255) << shift
}

/// Copy a sprite into a drawable, matching the display's pixel format.
pub unsafe fn upload(p: &Painter, t: Drawable, s: &Sprite, x: i32, y: i32) {
    let d = p.d;
    let screen = XDefaultScreen(d);
    let visual = XDefaultVisual(d, screen);
    let depth = XDefaultDepth(d, screen) as c_uint;
    let (w, h) = (s.w as c_uint, s.h as c_uint);
    let img = XCreateImage(
        d,
        visual,
        depth,
        ZPixmap,
        0,
        std::ptr::null_mut(),
        w,
        h,
        32,
        0,
    );
    if img.is_null() {
        return;
    }
    let mut data = vec![0u8; (*img).bytes_per_line as usize * h as usize];
    (*img).data = data.as_mut_ptr().cast();
    let (r, g, b) = (
        (*visual).red_mask as u64,
        (*visual).green_mask as u64,
        (*visual).blue_mask as u64,
    );
    for y in 0..s.h {
        for x in 0..s.w {
            let c = s.px[(y * s.w + x) as usize];
            let pixel = channel(c >> 16 & 255, r) | channel(c >> 8 & 255, g) | channel(c & 255, b);
            XPutPixel(img, x, y, pixel as _);
        }
    }
    XPutImage(d, t, p.gc, img, 0, 0, x, y, w, h);
    // `data` is owned by Rust, so detach it before Xlib frees the image.
    (*img).data = std::ptr::null_mut();
    XDestroyImage(img);
}

/// Cached colour allocation; works on 16-bit and 24-bit displays.
pub struct Painter {
    pub d: *mut Display,
    pub gc: GC,
    colors: HashMap<u32, u64>,
}

impl Painter {
    pub fn new(d: *mut Display, gc: GC) -> Self {
        Painter {
            d,
            gc,
            colors: HashMap::new(),
        }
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
            XFillRectangle(
                self.d,
                t,
                self.gc,
                x,
                y,
                w.max(0) as c_uint,
                h.max(0) as c_uint,
            );
        }
    }
}

/// Each picture is a 256-colour palette followed by one index per pixel.
const PHOTO_W: usize = 144;
const PHOTO_H: usize = 200;
macro_rules! photos {
    ($($n:literal),*) => {
        [$(include_bytes!(concat!("../assets/photos/", $n, ".bin")) as &[u8]),*]
    };
}
const PHOTOS: [&[u8]; 206] = photos![
    "00", "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12", "13", "14", "15",
    "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
    "32", "33", "34", "35", "36", "37", "38", "39", "40", "41", "42", "43", "44", "45", "46", "47",
    "48", "49", "50", "51", "52", "53", "54", "55", "56", "57", "58", "59", "60", "61", "62", "63",
    "64", "65", "66", "67", "68", "69", "70", "71", "72", "73", "74", "75", "76", "77", "78", "79",
    "80", "81", "82", "83", "84", "85", "86", "87", "88", "89", "90", "91", "92", "93", "94", "95",
    "96", "97", "98", "99", "100", "101", "102", "103", "104", "105", "106", "107", "108", "109",
    "110", "111", "112", "113", "114", "115", "116", "117", "118", "119", "120", "121", "122",
    "123", "124", "125", "126", "127", "128", "129", "130", "131", "132", "133", "134", "135",
    "136", "137", "138", "139", "140", "141", "142", "143", "144", "145", "146", "147", "148",
    "149", "150", "151", "152", "153", "154", "155", "156", "157", "158", "159", "160", "161",
    "162", "163", "164", "165", "166", "167", "168", "169", "170", "171", "172", "173", "174",
    "175", "176", "177", "178", "179", "180", "181", "182", "183", "184", "185", "186", "187",
    "188", "189", "190", "191", "192", "193", "194", "195", "196", "197", "198", "199", "200",
    "201", "202", "203", "204", "205"
];

/// Scale a photo into the sprite, averaging the source pixels under each target pixel.
fn photo(data: &[u8], s: &mut Sprite) {
    let (pal, px) = data.split_at(768);
    let (w, h) = (s.w as usize, s.h as usize);
    for y in 0..h {
        let (y0, y1) = (
            y * PHOTO_H / h,
            ((y + 1) * PHOTO_H / h).max(y * PHOTO_H / h + 1),
        );
        for x in 0..w {
            let (x0, x1) = (
                x * PHOTO_W / w,
                ((x + 1) * PHOTO_W / w).max(x * PHOTO_W / w + 1),
            );
            let mut sum = [0u32; 3];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let c = px[sy * PHOTO_W + sx] as usize * 3;
                    for k in 0..3 {
                        sum[k] += pal[c + k] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            s.px[y * w + x] = (sum[0] / n) << 16 | (sum[1] / n) << 8 | (sum[2] / n);
        }
    }
}

/// The Ruztpi Solitaire card back, same 144x200 format as the pictures.
const BACK: &[u8] = include_bytes!("../assets/back.bin");

/// Render the back of a card into the `w` x `h` drawable `t`.
pub fn draw_back(p: &mut Painter, t: Drawable, w: i32, h: i32) {
    let mut s = Sprite {
        w,
        h,
        px: vec![0; (w * h) as usize],
    };
    photo(BACK, &mut s);
    unsafe { upload(p, t, &s, 0, 0) }
}

/// Render picture `set` (0..206) into the `w` x `h` drawable `t` (5:7).
pub fn draw(p: &mut Painter, t: Drawable, w: i32, h: i32, set: u8) {
    let mut s = Sprite {
        w,
        h,
        px: vec![0; (w * h) as usize],
    };
    photo(PHOTOS[set as usize % PHOTOS.len()], &mut s);
    unsafe { upload(p, t, &s, 0, 0) };
}
