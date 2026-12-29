//! X11 front end. Event driven: the CPU sleeps while nothing happens.

mod art;
mod game;
mod vector;

use art::Painter;
use game::{is_hard, Game, Save};
use std::{collections::HashMap, ffi::CString, path::PathBuf, ptr};
use x11::xlib::*;

const HEADER: i32 = 72;
const FOOTER: i32 = 44;
const MARGIN: i32 = 10;

struct Drag {
    cell: usize,
    start: (i32, i32),
    now: (i32, i32),
}

struct View {
    p: Painter,
    win: Window,
    back: Pixmap,
    pictures: HashMap<u8, Pixmap>,
    round: u32,
    /// Size of one card (a quarter of a picture), portrait 5:7.
    tw: i32,
    th: i32,
    width: i32,
    height: i32,
    left: i32,
}

impl View {
    /// Rebuild the cached pictures and back buffer once per round.
    unsafe fn prepare(&mut self, g: &Game) {
        if self.round == g.round {
            return;
        }
        let d = self.p.d;
        let screen = XDefaultScreen(d);
        let depth = XDefaultDepth(d, screen) as u32;
        let (cols, rows) = (g.cols as i32, g.rows as i32);
        let fit_w = (XDisplayWidth(d, screen) - 2 * MARGIN) / cols;
        let fit_h = (XDisplayHeight(d, screen) - HEADER - FOOTER - 60) / rows;
        self.tw = fit_w.min(fit_h * 5 / 7).min(72).max(32) & !1;
        self.th = (self.tw * 7 / 5) & !1;
        self.width = (cols * self.tw + 2 * MARGIN).max(420);
        self.height = rows * self.th + HEADER + FOOTER;
        self.left = (self.width - cols * self.tw) / 2;

        for (_, pm) in self.pictures.drain() {
            XFreePixmap(d, pm);
        }
        if self.back != 0 {
            XFreePixmap(d, self.back);
        }
        self.back = XCreatePixmap(d, self.win, self.width as u32, self.height as u32, depth);
        let (pw, ph) = (self.tw * 2, self.th * 2);
        for &set in &g.sets {
            let pm = XCreatePixmap(d, self.win, pw as u32, ph as u32, depth);
            art::draw(&mut self.p, pm, pw, ph, set);
            self.pictures.insert(set, pm);
        }
        XResizeWindow(d, self.win, self.width as u32, self.height as u32);
        self.round = g.round;
    }

    fn cell_at(&self, g: &Game, x: i32, y: i32) -> Option<usize> {
        if x < self.left || y < HEADER {
            return None;
        }
        let col = ((x - self.left) / self.tw) as usize;
        let row = ((y - HEADER) / self.th) as usize;
        (col < g.cols && row < g.rows).then(|| row * g.cols + col)
    }

    fn text(&mut self, x: i32, y: i32, rgb: u32, s: &str) {
        self.p.color(rgb);
        if let Ok(c) = CString::new(s) {
            unsafe {
                XDrawString(
                    self.p.d,
                    self.back,
                    self.p.gc,
                    x,
                    y,
                    c.as_ptr(),
                    s.len() as i32,
                );
            }
        }
    }

    fn tile_at(&mut self, g: &Game, i: usize, dx: i32, dy: i32) {
        let Some(card) = g.board[i] else { return };
        let Some(&pm) = self.pictures.get(&(card / 4)) else {
            return;
        };
        let (tw, th) = (self.tw, self.th);
        let (r, c) = ((i / g.cols) as i32, (i % g.cols) as i32);
        let x = self.left + c * tw + dx;
        let y = HEADER + r * th + dy;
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

    fn draw(&mut self, g: &Game, drag: Option<&Drag>, selected: Option<usize>) {
        let back = self.back;
        let (tw, th) = (self.tw, self.th);
        let (w, h, left) = (self.width, self.height, self.left);
        self.p.fill(back, 0, 0, w, h, 0x1769E0);
        self.p.fill(back, 0, 0, w, HEADER - 6, 0x6FE6FA);
        let mode = if is_hard(g.round) { "HARD" } else { "NORMAL" };
        self.text(
            MARGIN,
            16,
            0x10204A,
            &format!("ROUND {}  {}   SCORE {}", g.round, mode, g.score),
        );
        self.text(MARGIN, 32, 0x10204A, &format!("STOCK {}", g.pool.len()));

        // Stock stacks above each column (one bar = up to 2 cards).
        let cols = g.cols;
        for c in 0..cols {
            let n = (g.pool.len() + cols - 1 - c) / cols;
            for k in 0..((n + 1) / 2).min(7) {
                let y = HEADER - 11 - k as i32 * 4;
                self.p
                    .fill(back, left + c as i32 * tw + 4, y, tw - 8, 3, 0xE23B4E);
            }
        }

        let moving = drag.map(|d| g.group(d.cell)).unwrap_or_default();
        for i in 0..g.board.len() {
            let (x, y) = (
                left + (i % cols) as i32 * tw,
                HEADER + (i / cols) as i32 * th,
            );
            self.p.fill(back, x + 1, y + 1, tw - 2, th - 2, 0x1258C4);
            if !moving.contains(&i) {
                self.tile_at(g, i, 0, 0);
            }
        }
        if let Some(s) = selected {
            let (x, y) = (
                left + (s % cols) as i32 * tw,
                HEADER + (s / cols) as i32 * th,
            );
            for &(ex, ey, ew, eh) in &[
                (x, y, tw, 4),
                (x, y + th - 4, tw, 4),
                (x, y, 4, th),
                (x + tw - 4, y, 4, th),
            ] {
                self.p.fill(back, ex, ey, ew, eh, 0xFFE600);
            }
        }
        if let Some(d) = drag {
            for &i in &moving {
                self.tile_at(g, i, d.now.0 - d.start.0, d.now.1 - d.start.1);
            }
        }

        let fy = h - FOOTER + 8;
        self.p.fill(back, MARGIN, fy, 100, 28, 0x0D3C8C);
        self.text(
            MARGIN + 18,
            fy + 19,
            0xFFFFFF,
            &format!("HELP ({})", g.help_left),
        );
        let message = g.message.clone();
        self.text(MARGIN + 112, fy + 19, 0xFFFFFF, &message);
        self.text(w - 56, fy + 19, 0xFFFFFF, "Q=quit");
        self.present();
    }

    fn present(&self) {
        unsafe {
            XCopyArea(
                self.p.d,
                self.back,
                self.win,
                self.p.gc,
                0,
                0,
                self.width as u32,
                self.height as u32,
                0,
                0,
            );
            XFlush(self.p.d);
        }
    }
}

fn save_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".rjigcard"))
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
        let title = CString::new("JigCard").unwrap();
        XStoreName(d, win, title.as_ptr());
        XSelectInput(
            d,
            win,
            ExposureMask | ButtonPressMask | ButtonReleaseMask | Button1MotionMask | KeyPressMask,
        );
        let delete_name = CString::new("WM_DELETE_WINDOW").unwrap();
        let mut delete = XInternAtom(d, delete_name.as_ptr(), 0);
        XSetWMProtocols(d, win, &mut delete, 1);
        let gc = XCreateGC(d, win, 0, ptr::null_mut());
        XSetGraphicsExposures(d, gc, 0);

        let mut view = View {
            p: Painter::new(d, gc),
            win,
            back: 0,
            pictures: HashMap::new(),
            round: 0,
            tw: 50,
            th: 70,
            width: 420,
            height: 440,
            left: MARGIN,
        };
        view.prepare(&game);
        XMapWindow(d, win);

        let mut drag: Option<Drag> = None;
        let mut selected: Option<usize> = None;
        let mut running = true;
        let mut dirty = true;
        let mut ev: XEvent = std::mem::zeroed();

        while running {
            // Blocks here when idle. Queued motion events share one redraw.
            XNextEvent(d, &mut ev);
            let round = game.round;
            match ev.get_type() {
                Expose => dirty = true,
                ButtonPress if ev.button.button == 1 => {
                    let (x, y) = (ev.button.x, ev.button.y);
                    if y >= view.height - FOOTER && x < MARGIN + 100 {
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
                        dirty = true;
                    }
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
            if dirty && running && XPending(d) == 0 {
                view.draw(&game, drag.as_ref(), selected);
                dirty = false;
            }
        }

        for (_, pm) in view.pictures.drain() {
            XFreePixmap(d, pm);
        }
        XFreePixmap(d, view.back);
        XFreeGC(d, gc);
        XDestroyWindow(d, win);
        XCloseDisplay(d);
    }
}
