//! X11 front end. Event driven: the CPU sleeps while nothing happens.

mod art;
mod font;
mod game;

use art::{Painter, Sprite};
use font::Font;
use game::{is_hard, Game, Save};
use std::{
    collections::HashMap,
    ffi::CString,
    path::PathBuf,
    ptr,
    time::{Duration, Instant},
};
use x11::xlib::*;

/// Space above the reserves.
const TOP: i32 = 12;
/// Height of the status bar at the bottom, and of everything below the board.
const BAR: i32 = 28;
const FOOTER: i32 = BAR + 10;
/// Width of the HELP button's touch area at the left of the bar.
const HELP_W: i32 = 92;
const MARGIN: i32 = 10;
const MIN_WIDTH: i32 = 520;
/// Largest card: the pictures are 144 wide for two cards, so this is already a 2x enlargement.
const MAX_CARD: i32 = 144;
/// A drag is redrawn at most this often. A pen tablet reports far more often than a mouse, and
/// drawing every sample keeps the X server too busy to move the pointer smoothly on a Pi 1.
const DRAG_FRAME: Duration = Duration::from_millis(33);

struct Drag {
    cell: usize,
    start: (i32, i32),
    now: (i32, i32),
}

struct View {
    p: Painter,
    font: Font,
    win: Window,
    back: Pixmap,
    /// The scene without the cards being dragged, kept for the length of a drag.
    still: Pixmap,
    /// Where the dragged cards were last drawn: x, y, width, height.
    shown: Option<(i32, i32, i32, i32)>,
    card_back: Pixmap,
    pictures: HashMap<u8, Pixmap>,
    round: u32,
    /// Size of one card (a quarter of a picture), portrait 5:7.
    tw: i32,
    th: i32,
    /// Window size.
    width: i32,
    height: i32,
    left: i32,
    /// Top of the board; the reserves sit above it.
    top: i32,
    /// The size this program last asked for, to tell whether the user has resized the window.
    asked: (i32, i32),
}

impl View {
    /// Largest card that fits `w` x `h`, with one extra row of height for the reserves.
    fn fit(g: &Game, w: i32, h: i32, max: i32) -> (i32, i32) {
        let fit_w = (w - 2 * MARGIN) / g.cols as i32;
        let fit_h = (h - TOP - FOOTER) / (g.rows as i32 + 1);
        let tw = fit_w.min(fit_h * 5 / 7).min(max).max(32) & !1;
        (tw, (tw * 7 / 5) & !1)
    }

    /// The window size this round would like on this screen.
    unsafe fn natural(&self, g: &Game) -> (i32, i32) {
        let d = self.p.d;
        let screen = XDefaultScreen(d);
        let (tw, th) = Self::fit(
            g,
            XDisplayWidth(d, screen),
            XDisplayHeight(d, screen) - 60,
            72,
        );
        (
            (g.cols as i32 * tw + 2 * MARGIN).max(MIN_WIDTH),
            (g.rows as i32 + 1) * th + TOP + FOOTER,
        )
    }

    /// On a new round, size the window for it unless the user has chosen a size.
    unsafe fn prepare(&mut self, g: &Game) {
        if self.round == g.round {
            return;
        }
        self.round = g.round;
        if (self.width, self.height) == self.asked {
            let (w, h) = self.natural(g);
            self.asked = (w, h);
            (self.width, self.height) = (w, h);
            XResizeWindow(self.p.d, self.win, w as u32, h as u32);
        }
        self.rebuild(g);
    }

    /// Fit the cards to the window and rebuild the cached pictures and buffers.
    unsafe fn rebuild(&mut self, g: &Game) {
        let d = self.p.d;
        let depth = XDefaultDepth(d, XDefaultScreen(d)) as u32;
        (self.tw, self.th) = Self::fit(g, self.width, self.height, MAX_CARD);
        self.left = (self.width - g.cols as i32 * self.tw) / 2;
        self.top = TOP + self.th;

        self.free();
        let (w, h) = (self.width as u32, self.height as u32);
        self.back = XCreatePixmap(d, self.win, w, h, depth);
        self.still = XCreatePixmap(d, self.win, w, h, depth);
        self.card_back = XCreatePixmap(d, self.win, self.tw as u32, self.th as u32, depth);
        art::draw_back(&mut self.p, self.card_back, self.tw, self.th);
        let (pw, ph) = (self.tw * 2, self.th * 2);
        for &set in &g.sets {
            let pm = XCreatePixmap(d, self.win, pw as u32, ph as u32, depth);
            art::draw(&mut self.p, pm, pw, ph, set);
            self.pictures.insert(set, pm);
        }
    }

    unsafe fn free(&mut self) {
        let d = self.p.d;
        for (_, pm) in self.pictures.drain() {
            XFreePixmap(d, pm);
        }
        for pm in [self.back, self.still, self.card_back] {
            if pm != 0 {
                XFreePixmap(d, pm);
            }
        }
    }

    fn cell_at(&self, g: &Game, x: i32, y: i32) -> Option<usize> {
        if x < self.left || y < self.top {
            return None;
        }
        let col = ((x - self.left) / self.tw) as usize;
        let row = ((y - self.top) / self.th) as usize;
        (col < g.cols && row < g.rows).then(|| row * g.cols + col)
    }

    /// The status bar, in the style of Ruztpi Solitaire.
    fn status_bar(&mut self, g: &Game) {
        let mut bar = Sprite::new(self.width, BAR, 0x0D3C8C);
        bar.fill(4, 3, HELP_W - 8, BAR - 6, 0x2A66C8);
        let base = BAR / 2 + 5;
        let help = format!("HELP ({})", g.help_left);
        let x = (HELP_W - self.font.width(&help, true)) / 2;
        self.font.text(&mut bar, x, base, &help, true, 0xFFFFFF);

        let mode = if is_hard(g.round) { "Hard" } else { "Normal" };
        let info = format!(
            "Round {} {}   Score {}   Stock {}   {}",
            g.round,
            mode,
            g.score,
            g.stock_len(),
            g.message
        );
        self.font
            .text(&mut bar, HELP_W + 6, base, &info, false, 0xF4F4E6);
        let hint = "Q: quit";
        let hx = self.width - 8 - self.font.width(hint, false);
        if hx > HELP_W + 6 + self.font.width(info.trim_end(), false) + 12 {
            self.font.text(&mut bar, hx, base, hint, false, 0xC0D4F4);
        }
        unsafe {
            art::upload(&self.p, self.back, &bar, 0, self.height - BAR);
        }
    }

    fn tile_at(&mut self, g: &Game, i: usize, dx: i32, dy: i32) {
        let Some(card) = g.board[i] else { return };
        let Some(&pm) = self.pictures.get(&((card / 4) as u8)) else {
            return;
        };
        let (tw, th) = (self.tw, self.th);
        let (r, c) = ((i / g.cols) as i32, (i % g.cols) as i32);
        let x = self.left + c * tw + dx;
        let y = self.top + r * th + dy;
        let q = (card % 4) as i32;
        unsafe {
            XCopyArea(
                self.p.d,
                pm,
                self.back,
                self.p.gc,
                (q % 2) * tw,
                (q / 2) * th,
                tw as u32,
                th as u32,
                x,
                y,
            );
        }
        // Borders only on edges that are not joined, so correct pieces merge.
        let w = g.cols;
        let joined = [
            i >= w && g.linked(i - w, i),
            i + w < g.board.len() && g.linked(i, i + w),
            i % w > 0 && g.linked(i - 1, i),
            i % w + 1 < w && g.linked(i, i + 1),
        ];
        let edges = [
            (x, y, tw, 2),
            (x, y + th - 2, tw, 2),
            (x, y, 2, th),
            (x + tw - 2, y, 2, th),
        ];
        for (k, &(ex, ey, ew, eh)) in edges.iter().enumerate() {
            if !joined[k] {
                self.p.fill(self.back, ex, ey, ew, eh, 0xFFFFFF);
            }
        }
    }

    /// Reserves as a cascade of card backs above each column, the next card to fall in front.
    fn reserves(&mut self, g: &Game) {
        let (tw, th) = (self.tw, self.th);
        let deepest = g.stocks.iter().map(Vec::len).max().unwrap_or(0).max(2) as i32;
        let step = ((th / 2 - 6) / (deepest - 1)).clamp(2, (th / 10).max(4));
        for (c, stock) in g.stocks.iter().enumerate() {
            let n = stock.len() as i32;
            for k in 0..n {
                // Covered cards show one strip; the front card shows half of itself.
                let h = if k + 1 == n { th / 2 } else { step };
                let x = self.left + c as i32 * tw + 2;
                let y = self.top - 4 - th / 2 - (n - 1 - k) * step;
                unsafe {
                    XCopyArea(
                        self.p.d,
                        self.card_back,
                        self.back,
                        self.p.gc,
                        2,
                        0,
                        (tw - 4) as u32,
                        h as u32,
                        x,
                        y,
                    );
                }
                self.p.fill(self.back, x, y, tw - 4, 1, 0xFFFFFF);
            }
        }
    }

    /// Draw everything except the `moving` cards into the back buffer.
    fn scene(&mut self, g: &Game, moving: &[usize], selected: Option<usize>) {
        let back = self.back;
        let (tw, th) = (self.tw, self.th);
        let (w, h, left, top) = (self.width, self.height, self.left, self.top);
        self.p.fill(back, 0, 0, w, h, 0x1769E0);
        self.reserves(g);

        let cols = g.cols;
        for i in 0..g.board.len() {
            let (x, y) = (left + (i % cols) as i32 * tw, top + (i / cols) as i32 * th);
            self.p.fill(back, x + 1, y + 1, tw - 2, th - 2, 0x1258C4);
            if !moving.contains(&i) {
                self.tile_at(g, i, 0, 0);
            }
        }
        if let Some(s) = selected {
            let (x, y) = (left + (s % cols) as i32 * tw, top + (s / cols) as i32 * th);
            for &(ex, ey, ew, eh) in &[
                (x, y, tw, 4),
                (x, y + th - 4, tw, 4),
                (x, y, 4, th),
                (x + tw - 4, y, 4, th),
            ] {
                self.p.fill(back, ex, ey, ew, eh, 0xFFE600);
            }
        }

        self.status_bar(g);
    }

    /// Show replaced cards arriving face down and then turning over, one step after another.
    fn animate(&mut self, g: &mut Game) {
        let steps = std::mem::take(&mut g.steps);
        if steps.is_empty() {
            return;
        }
        self.shown = None;
        let board = g.board.clone();
        let all = (0, 0, self.width, self.height);
        let (tw, th) = (self.tw, self.th);
        for step in steps {
            g.board = step.board;
            // `still` keeps the faces while the cards are turned in `back`.
            self.scene(g, &[], None);
            self.copy(self.back, self.still, all);
            let cells: Vec<(i32, i32)> = step
                .fresh
                .iter()
                .map(|&i| {
                    (
                        self.left + (i % g.cols) as i32 * tw,
                        self.top + (i / g.cols) as i32 * th,
                    )
                })
                .collect();
            // Frame 0 is closed; 1-2 narrow the back, 3-5 widen the face.
            for frame in 0..6 {
                let (face, width) = if frame < 3 {
                    (false, tw * (3 - frame) / 3)
                } else {
                    (true, tw * (frame - 2) / 3)
                };
                let inset = (tw - width) / 2;
                for &(x, y) in &cells {
                    self.p.fill(self.back, x, y, tw, th, 0x1258C4);
                    let (from, sx, sy) = if face {
                        (self.still, x + inset, y)
                    } else {
                        (self.card_back, inset, 0)
                    };
                    unsafe {
                        XCopyArea(
                            self.p.d,
                            from,
                            self.back,
                            self.p.gc,
                            sx,
                            sy,
                            width as u32,
                            th as u32,
                            x + inset,
                            y,
                        );
                    }
                }
                self.copy(self.back, self.win, all);
                unsafe {
                    XSync(self.p.d, 0);
                }
                std::thread::sleep(Duration::from_millis(if frame == 0 { 350 } else { 45 }));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        g.board = board;
    }

    fn draw(&mut self, g: &Game, selected: Option<usize>) {
        self.shown = None;
        self.scene(g, &[], selected);
        self.copy(self.back, self.win, (0, 0, self.width, self.height));
        unsafe {
            XFlush(self.p.d);
        }
    }

    /// Redraw only what a drag changes: where the cards were and where they are now.
    fn draw_drag(&mut self, g: &Game, drag: &Drag, selected: Option<usize>) {
        let moving = g.group(drag.cell);
        let (dx, dy) = (drag.now.0 - drag.start.0, drag.now.1 - drag.start.1);
        let (cols, tw, th) = (g.cols, self.tw, self.th);
        let c0 = moving.iter().map(|i| i % cols).min().unwrap_or(0) as i32;
        let c1 = moving.iter().map(|i| i % cols).max().unwrap_or(0) as i32;
        let r0 = moving.iter().map(|i| i / cols).min().unwrap_or(0) as i32;
        let r1 = moving.iter().map(|i| i / cols).max().unwrap_or(0) as i32;
        let now = (
            self.left + c0 * tw + dx,
            self.top + r0 * th + dy,
            (c1 - c0 + 1) * tw,
            (r1 - r0 + 1) * th,
        );
        if self.shown == Some(now) {
            return;
        }
        let dirty = match self.shown {
            // First frame of this drag: keep the scene without the moving cards.
            None => {
                self.scene(g, &moving, selected);
                self.copy(self.back, self.still, (0, 0, self.width, self.height));
                (0, 0, self.width, self.height)
            }
            Some(old) => {
                self.copy(self.still, self.back, old);
                let (x, y) = (old.0.min(now.0), old.1.min(now.1));
                let right = (old.0 + old.2).max(now.0 + now.2);
                let bottom = (old.1 + old.3).max(now.1 + now.3);
                (x, y, right - x, bottom - y)
            }
        };
        for &i in &moving {
            self.tile_at(g, i, dx, dy);
        }
        self.shown = Some(now);
        self.copy(self.back, self.win, dirty);
        unsafe {
            XFlush(self.p.d);
        }
    }

    /// Copy one rectangle between drawables, at the same place in both.
    fn copy(&self, from: Drawable, to: Drawable, (x, y, w, h): (i32, i32, i32, i32)) {
        unsafe {
            XCopyArea(
                self.p.d, from, to, self.p.gc, x, y, w as u32, h as u32, x, y,
            );
        }
    }
}

fn save_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".rjigcard"))
}

/// Predefined atom of `WM_CLASS` (Xatom.h).
const XA_WM_CLASS: Atom = 67;

/// The window class and the 16x16 and 32x32 icons for `_NET_WM_ICON`.
unsafe fn set_identity(d: *mut Display, win: Window) {
    let class = b"rjigcard\0Rjigcard\0";
    XChangeProperty(
        d,
        win,
        XA_WM_CLASS,
        XA_STRING,
        8,
        PropModeReplace,
        class.as_ptr(),
        class.len() as i32,
    );
    let images: [(u64, &[u8]); 2] = [
        (16, include_bytes!("../assets/icon-16.argb")),
        (32, include_bytes!("../assets/icon-32.argb")),
    ];
    // Xlib takes 32-bit properties as an array of C longs.
    let mut data: Vec<std::os::raw::c_ulong> = Vec::new();
    for (size, bytes) in images {
        data.extend([size as std::os::raw::c_ulong; 2]);
        data.extend(
            bytes
                .chunks_exact(4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as std::os::raw::c_ulong),
        );
    }
    let name = CString::new("_NET_WM_ICON").unwrap();
    XChangeProperty(
        d,
        win,
        XInternAtom(d, name.as_ptr(), 0),
        XA_CARDINAL,
        32,
        PropModeReplace,
        data.as_ptr().cast(),
        data.len() as i32,
    );
}

// Xlib event constants are CamelCase and are matched as patterns below.
#[allow(non_upper_case_globals)]
fn main() {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|t| t.as_nanos() as u64)
        .unwrap_or(1);
    let path = save_path();
    let save = path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| Save::parse(&s));
    let mut game = Game::new(seed, save);
    let store = |g: &Game| {
        if let Some(p) = &path {
            if let Err(e) = std::fs::write(p, g.serialize()) {
                eprintln!("rjigcard: cannot save progress: {e}");
            }
        }
    };
    store(&game);

    unsafe {
        let d = XOpenDisplay(ptr::null());
        if d.is_null() {
            eprintln!("rjigcard: cannot open X11 display");
            std::process::exit(1);
        }
        let screen = XDefaultScreen(d);
        let win = XCreateSimpleWindow(d, XRootWindow(d, screen), 0, 0, 420, 440, 0, 0, 0);
        let title = CString::new("Ruztpi JigCard").unwrap();
        XStoreName(d, win, title.as_ptr());
        set_identity(d, win);
        XSelectInput(
            d,
            win,
            ExposureMask
                | ButtonPressMask
                | ButtonReleaseMask
                | Button1MotionMask
                | KeyPressMask
                | StructureNotifyMask,
        );
        let delete_name = CString::new("WM_DELETE_WINDOW").unwrap();
        let mut delete = XInternAtom(d, delete_name.as_ptr(), 0);
        XSetWMProtocols(d, win, &mut delete, 1);
        let gc = XCreateGC(d, win, 0, ptr::null_mut());
        XSetGraphicsExposures(d, gc, 0);

        let mut view = View {
            p: Painter::new(d, gc),
            font: Font::new(),
            win,
            back: 0,
            still: 0,
            shown: None,
            card_back: 0,
            pictures: HashMap::new(),
            round: 0,
            tw: 50,
            th: 70,
            width: 420,
            height: 440,
            left: MARGIN,
            top: TOP + 70,
            asked: (420, 440),
        };
        view.prepare(&game);
        XMapWindow(d, win);

        let mut drag: Option<Drag> = None;
        let mut selected: Option<usize> = None;
        let mut running = true;
        let mut dirty = true;
        // Only the dragged cards moved.
        let mut moved = false;
        let mut frame = Instant::now();
        // A new window size not yet applied.
        let mut resized: Option<(i32, i32)> = None;
        let mut ev: XEvent = std::mem::zeroed();

        while running {
            // Blocks here when idle. Queued motion events share one redraw.
            XNextEvent(d, &mut ev);
            let round = game.round;
            match ev.get_type() {
                Expose => dirty = true,
                ButtonPress if ev.button.button == 1 => {
                    let (x, y) = (ev.button.x, ev.button.y);
                    if y >= view.height - BAR && x < HELP_W {
                        selected = None;
                        game.help();
                        dirty = true;
                    } else if let Some(cell) = view.cell_at(&game, x, y) {
                        if game.board[cell].is_some() || selected.is_some() {
                            drag = game.board[cell].map(|_| Drag {
                                cell,
                                start: (x, y),
                                now: (x, y),
                            });
                            if drag.is_none() {
                                // Tap on an empty cell moves the selection there.
                                if let Some(from) = selected.take() {
                                    game.move_group(from, cell);
                                }
                            }
                            dirty = true;
                        }
                    }
                }
                MotionNotify => {
                    if let Some(dr) = drag.as_mut() {
                        dr.now = (ev.motion.x, ev.motion.y);
                        moved = true;
                    }
                }
                ConfigureNotify => {
                    resized = Some((ev.configure.width, ev.configure.height));
                }
                ButtonRelease if ev.button.button == 1 => {
                    if let Some(dr) = drag.take() {
                        let (dx, dy) = (ev.button.x - dr.start.0, ev.button.y - dr.start.1);
                        if dx.abs() < view.tw / 3 && dy.abs() < view.th / 3 {
                            // Tap-tap: select, then choose a destination.
                            match selected.take() {
                                Some(from) if from != dr.cell => {
                                    game.move_group(from, dr.cell);
                                }
                                Some(_) => {}
                                None => selected = Some(dr.cell),
                            }
                        } else {
                            selected = None;
                            let (tw, th) = (view.tw, view.th);
                            let col = (dr.cell % game.cols) as i32 + (dx + tw / 2).div_euclid(tw);
                            let row = (dr.cell / game.cols) as i32 + (dy + th / 2).div_euclid(th);
                            if col >= 0
                                && col < game.cols as i32
                                && row >= 0
                                && row < game.rows as i32
                            {
                                game.move_group(dr.cell, row as usize * game.cols + col as usize);
                            }
                        }
                        dirty = true;
                    }
                }
                KeyPress => {
                    let key = XLookupKeysym(&mut ev.key, 0);
                    if key == 'q' as KeySym {
                        running = false;
                    }
                }
                ClientMessage => {
                    if ev.client_message.data.get_long(0) as Atom == delete {
                        running = false;
                    }
                }
                _ => {}
            }
            if game.round != round {
                drag = None;
                selected = None;
                store(&game);
                view.prepare(&game);
                dirty = true;
            }
            if running && !game.steps.is_empty() {
                view.animate(&mut game);
                // Presses made while the cards were turning were aimed at a moving board.
                while XCheckMaskEvent(
                    d,
                    ButtonPressMask | ButtonReleaseMask | Button1MotionMask,
                    &mut ev,
                ) != 0
                {}
                drag = None;
                dirty = true;
            }
            if !running || XPending(d) != 0 {
                continue;
            }
            if let Some(size) = resized.take() {
                if size != (view.width, view.height) {
                    (view.width, view.height) = size;
                    view.rebuild(&game);
                    drag = None;
                    dirty = true;
                }
            }
            if dirty {
                view.draw(&game, selected);
                dirty = false;
                // The full redraw took the dragged cards off the window.
                moved = drag.is_some();
            }
            if moved {
                if let Some(dr) = drag.as_ref() {
                    // Let further samples pile up, then draw only the newest position.
                    let wait = DRAG_FRAME.saturating_sub(frame.elapsed());
                    if !wait.is_zero() {
                        std::thread::sleep(wait);
                        if XPending(d) != 0 {
                            continue;
                        }
                    }
                    view.draw_drag(&game, dr, selected);
                    frame = Instant::now();
                }
                moved = false;
            }
        }

        view.free();
        XFreeGC(d, gc);
        XDestroyWindow(d, win);
        XCloseDisplay(d);
    }
}
