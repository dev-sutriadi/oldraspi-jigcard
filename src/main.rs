use std::{ffi::CString, ptr, time::{Duration, Instant}};
use x11::xlib::*;

const BG: c_ulong = 0xC0C0C0;
const WHITE: c_ulong = 0xFFFFFF;
const BLACK: c_ulong = 0x000000;
const NAVY: c_ulong = 0x800000;
const BLUE: c_ulong = 0x000080;
const CARD_W: i32 = 66;
const CARD_H: i32 = 76;
const GAP: i32 = 7;

#[derive(Clone, Copy, PartialEq)]
enum Mode { Normal, Hard }

struct Game {
    round: u32, mode: Mode, rows: usize, cols: usize,
    board: Vec<Option<u8>>, stock: Vec<u8>, selected: Option<usize>,
    help_left: u8, message: String, score: u32,
}
impl Game {
    fn new() -> Self { let mut g=Self { round:1, mode:Mode::Normal, rows:4, cols:4, board:vec![], stock:vec![], selected:None, help_left:3, message:"Select four matching cards.".into(), score:0 }; g.start_round(); g }
    fn start_round(&mut self) {
        self.mode=if self.round%5==0 {Mode::Hard} else {Mode::Normal};
        (self.rows,self.cols)=if self.round>100 {if self.mode==Mode::Hard {(6,7)} else {(4,6)}} else if self.round>50 {if self.mode==Mode::Hard {(6,6)} else {(4,5)}} else if self.mode==Mode::Hard {(6,5)} else {(4,4)};
        self.help_left=if self.mode==Mode::Hard {1} else {3}; self.selected=None;
        let count=self.rows*self.cols; let sets=(count+3)/4;
        self.board.clear(); self.stock.clear();
        for s in 0..sets { for _ in 0..4 { self.stock.push((s%12) as u8); } }
        // Deterministic Fisher-Yates; no external RNG dependency.
        let mut seed=(self.round as u64).wrapping_mul(0x9E3779B97F4A7C15);
        for i in (1..self.stock.len()).rev() { seed^=seed<<7; seed^=seed>>9; seed^=seed<<8; let j=(seed as usize)%(i+1); self.stock.swap(i,j); }
        self.board=self.stock.drain(0..count.min(self.stock.len())).map(Some).collect();
        self.message=format!("Round {} — {}",self.round,if self.mode==Mode::Hard {"HARD"} else {"NORMAL"});
    }
    fn help(&mut self) {
        if self.help_left == 0 {
            self.message = "No help remaining this round.".into();
            return;
        }

        let mut groups = std::collections::BTreeMap::<u8, Vec<usize>>::new();
        for (index, card) in self.board.iter().enumerate() {
            if let Some(value) = card {
                groups.entry(*value).or_default().push(index);
            }
        }

        // Try the requested priority in order. Stock cards must match the
        // visible group; unrelated stock cards can never complete a set.
        let mut selected: Option<(u8, Vec<usize>, usize)> = None;
        for visible_needed in (2..=4).rev() {
            let mut candidates: Vec<(u8, Vec<usize>, usize)> = groups
                .iter()
                .filter_map(|(value, indices)| {
                    if indices.len() < visible_needed {
                        return None;
                    }
                    let stock_needed = 4 - visible_needed;
                    let stock_available = self.stock.iter().filter(|card| **card == *value).count();
                    if stock_available < stock_needed {
                        return None;
                    }
                    Some((*value, indices.iter().take(visible_needed).copied().collect(), stock_needed))
                })
                .collect();

            // Prefer the set with the most visible cards; ties are stable.
            candidates.sort_by_key(|(value, indices, _)| (std::cmp::Reverse(indices.len()), indices[0], *value));
            if let Some(candidate) = candidates.into_iter().next() {
                selected = Some(candidate);
                break;
            }
        }

        if let Some((value, visible_indices, stock_needed)) = selected {
            for _ in 0..stock_needed {
                if let Some(position) = self.stock.iter().position(|card| *card == value) {
                    self.stock.remove(position);
                }
            }
            for index in visible_indices {
                self.board[index] = None;
            }
            self.help_left -= 1;
            self.score += 40;
            self.message = "Help: one complete four-card set removed.".into();
            self.refill();
            if self.board.iter().all(Option::is_none) {
                self.round += 1;
                self.start_round();
            }
        } else {
            self.message = "No complete four-card set is available.".into();
        }
    }
    fn refill(&mut self) { for c in self.board.iter_mut(){ if c.is_none() { if let Some(v)=self.stock.pop(){*c=Some(v);} } } }
    fn click(&mut self, idx:usize) {
        if idx>=self.board.len() || self.board[idx].is_none(){return}
        if let Some(first)=self.selected {
            if first==idx {self.selected=None;return}
            if self.board[first]==self.board[idx] {
                let v=self.board[first].unwrap();
                let mut same:Vec<usize>=self.board.iter().enumerate().filter_map(|(i,c)|if *c==Some(v){Some(i)}else{None}).collect();
                if same.len()>=4 { for i in same.drain(..4){self.board[i]=None;} self.score+=100; self.selected=None; self.refill(); self.message="Set cleared!".into(); }
                else {self.selected=Some(idx); self.message="Need four cards of the same type.".into();}
            } else { self.selected=Some(idx); }
        } else {self.selected=Some(idx);}
        if self.board.iter().all(Option::is_none) { self.round+=1; self.start_round(); }
    }
}

fn text(d:*mut Display,w:Window,g:GC,x:i32,y:i32,s:&str) { if let Ok(c)=CString::new(s){ unsafe{XDrawString(d,w,g,x,y,c.as_ptr(),s.len() as i32);} } }
fn rect(d:*mut Display,w:Window,g:GC,x:i32,y:i32,ww:u32,hh:u32,fill:bool){unsafe{if fill{XFillRectangle(d,w,g,x,y,ww,hh);}else{XDrawRectangle(d,w,g,x,y,ww,hh);}}}
fn main(){
 unsafe {
 let d=XOpenDisplay(ptr::null()); if d.is_null(){eprintln!("rjigcard: cannot open X11 display");std::process::exit(1);}
 let screen=XDefaultScreen(d); let root=XRootWindow(d,screen);
 let win=XCreateSimpleWindow(d,root,40,40,900,650,1,BLACK,BG);
 let title=CString::new("JigCard - Classic").unwrap(); XStoreName(d,win,title.as_ptr());
 XSelectInput(d,win,ExposureMask|ButtonPressMask|KeyPressMask|StructureNotifyMask);
 XMapWindow(d,win);
 let gc=XCreateGC(d,win,0,ptr::null_mut()); let mut game=Game::new(); let mut running=true;
 while running {
  while XPending(d)>0 { let mut ev: XEvent=std::mem::zeroed(); XNextEvent(d,&mut ev);
   match ev.get_type(){
    Expose=>{},
    ButtonPress=>{let e=ev.button; if e.y>570 && e.x<160 {game.help();} else if e.y>120 {let col=((e.x-25)/(CARD_W+GAP)).max(0) as usize;let row=((e.y-145)/(CARD_H+GAP)).max(0) as usize;game.click(row*game.cols+col);}},
    KeyPress=>{let mut e=ev.key; let mut b=[0i8;8]; let n=XLookupString(&mut e,b.as_mut_ptr(),8,ptr::null_mut(),ptr::null_mut()); if n>0 && b[0] as u8==b'q'{running=false;}},
    _=>{}
   }
  }
  XSetForeground(d,gc,BG); rect(d,win,gc,0,0,900,650,true);
  XSetForeground(d,gc,BLUE); rect(d,win,gc,0,0,900,28,true); XSetForeground(d,gc,WHITE); text(d,win,gc,12,19,"JigCard");
  XSetForeground(d,gc,BLACK); text(d,win,gc,24,58,&format!("ROUND: {}   MODE: {}   SCORE: {}",game.round,if game.mode==Mode::Hard{"HARD"}else{"NORMAL"},game.score));
  text(d,win,gc,24,88,&format!("HELP: {}    STOCK: {}",game.help_left,game.stock.len()));
  for (i,c) in game.board.iter().enumerate(){let x=25+(i%game.cols) as i32*(CARD_W+GAP);let y=120+(i/game.cols) as i32*(CARD_H+GAP);
   XSetForeground(d,gc,if game.selected==Some(i){0xA0D0FF}else{WHITE});rect(d,win,gc,x,y,CARD_W as u32,CARD_H as u32,true);
   XSetForeground(d,gc,BLACK);rect(d,win,gc,x,y,CARD_W as u32,CARD_H as u32,false);
   if let Some(v)=c {text(d,win,gc,x+27,y+43,&format!("{}",(b'A'+*v) as char));}
  }
  XSetForeground(d,gc,BLACK);text(d,win,gc,25,570,&game.message);
  XSetForeground(d,gc,0x808080);rect(d,win,gc,25,590,120,34,true);XSetForeground(d,gc,WHITE);text(d,win,gc,55,612,"HELP");
  XFlush(d); std::thread::sleep(Duration::from_millis(33));
 }
 XFreeGC(d,gc); XDestroyWindow(d,win); XCloseDisplay(d);
 }
}
