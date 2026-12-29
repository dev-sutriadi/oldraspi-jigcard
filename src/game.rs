//! Pure game rules (no X11). A card is `set * 4 + quadrant`
//! (quadrant: 0 top-left, 1 top-right, 2 bottom-left, 3 bottom-right).

use std::collections::VecDeque;

pub const TOTAL_SETS: usize = 60;
/// Number of source photos; see `tools/photos.py`.
pub const PHOTOS: usize = 14;
/// A set used in one round is excluded from the next `COOLDOWN` rounds.
pub const COOLDOWN: usize = 3;
/// 4 rounds x 15 sets = 60, so the cooldown can always be honoured.
pub const MAX_PER_ROUND: usize = TOTAL_SETS / (COOLDOWN + 1);

pub struct Game {
    pub round: u32,
    pub score: u32,
    pub rows: usize,
    pub cols: usize,
    pub board: Vec<Option<u8>>,
    pub pool: Vec<u8>,
    pub sets: Vec<u8>,
    pub history: VecDeque<Vec<u8>>,
    pub help_left: u8,
    pub message: String,
    seed: u64,
}

pub fn is_hard(round: u32) -> bool {
    round % 5 == 0
}

fn layout(round: u32) -> (usize, usize) {
    let hard = is_hard(round);
    if round > 100 {
        if hard {
            (6, 7)
        } else {
            (4, 6)
        }
    } else if round > 50 {
        if hard {
            (6, 6)
        } else {
            (4, 5)
        }
    } else if hard {
        (6, 5)
    } else {
        (4, 4)
    }
}

/// Parsed save file: round, score, previous rounds' sets, current round's sets.
pub struct Save {
    pub round: u32,
    pub score: u32,
    pub history: Vec<Vec<u8>>,
    pub sets: Vec<u8>,
}

impl Save {
    /// Format: round, score, current sets, then one line per earlier round.
    pub fn parse(text: &str) -> Option<Save> {
        let mut lines = text.lines();
        let round = lines.next()?.trim().parse::<u32>().ok()?.max(1);
        let score = lines.next()?.trim().parse().ok()?;
        let list = |l: &str| -> Vec<u8> {
            l.split(',')
                .filter_map(|v| v.trim().parse::<u8>().ok())
                .filter(|v| (*v as usize) < TOTAL_SETS)
                .take(MAX_PER_ROUND)
                .collect()
        };
        let sets = list(lines.next()?);
        let history = lines.take(COOLDOWN).map(list).collect();
        Some(Save {
            round,
            score,
            history,
            sets,
        })
    }
}

impl Game {
    pub fn new(seed: u64, save: Option<Save>) -> Self {
        let mut g = Game {
            round: 1,
            score: 0,
            rows: 4,
            cols: 4,
            board: Vec::new(),
            pool: Vec::new(),
            sets: Vec::new(),
            history: VecDeque::new(),
            help_left: 3,
            message: String::new(),
            seed: seed | 1,
        };
        let mut resume = None;
        if let Some(s) = save {
            g.round = s.round;
            g.score = s.score;
            g.history = s.history.into_iter().collect();
            if !s.sets.is_empty() {
                resume = Some(s.sets);
            }
        }
        g.start_round(resume);
        g
    }

    pub fn serialize(&self) -> String {
        let join = |v: &[u8]| {
            v.iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        let mut out = format!("{}\n{}\n{}\n", self.round, self.score, join(&self.sets));
        for h in &self.history {
            out.push_str(&join(h));
            out.push('\n');
        }
        out
    }

    fn random(&mut self, n: usize) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % n as u64) as usize
    }

    fn shuffle(&mut self, v: &mut [u8]) {
        for i in (1..v.len()).rev() {
            let j = self.random(i + 1);
            v.swap(i, j);
        }
    }

    fn pick_sets(&mut self, count: usize) -> Vec<u8> {
        let mut free: Vec<u8> = (0..TOTAL_SETS as u8)
            .filter(|s| !self.history.iter().any(|h| h.contains(s)))
            .collect();
        self.shuffle(&mut free);
        // Sets PHOTOS apart share a photo, so take each photo once before repeating one.
        let mut seen = [false; PHOTOS];
        free.sort_by_cached_key(|&s| std::mem::replace(&mut seen[s as usize % PHOTOS], true));
        free.truncate(count);
        free
    }

    fn start_round(&mut self, resume: Option<Vec<u8>>) {
        let (rows, cols) = layout(self.round);
        self.rows = rows;
        self.cols = cols;
        self.help_left = if is_hard(self.round) { 1 } else { 3 };
        let cells = rows * cols;
        let count = ((cells + 3) / 4 + 4).min(MAX_PER_ROUND);
        self.sets = match resume {
            Some(s) => s,
            None => self.pick_sets(count),
        };
        let mut pool: Vec<u8> = self
            .sets
            .iter()
            .flat_map(|s| (0..4).map(move |q| s * 4 + q))
            .collect();
        self.shuffle(&mut pool);
        self.pool = pool;
        self.board = vec![None; cells];
        self.message = format!(
            "Round {} - {}",
            self.round,
            if is_hard(self.round) {
                "HARD"
            } else {
                "NORMAL"
            }
        );
        self.settle();
    }

    fn gravity(&mut self) {
        for c in 0..self.cols {
            let mut to = self.rows;
            for r in (0..self.rows).rev() {
                if let Some(card) = self.board[r * self.cols + c].take() {
                    to -= 1;
                    self.board[to * self.cols + c] = Some(card);
                }
            }
        }
    }

    fn refill(&mut self) {
        for i in (0..self.board.len()).rev() {
            if self.board[i].is_none() {
                self.board[i] = self.pool.pop();
            }
        }
    }

    /// Returns the top-left cell of a finished 2x2 picture.
    fn find_complete(&self) -> Option<usize> {
        let w = self.cols;
        for r in 0..self.rows - 1 {
            for c in 0..w - 1 {
                let i = r * w + c;
                if let Some(a) = self.board[i] {
                    if a % 4 == 0
                        && self.board[i + 1] == Some(a + 1)
                        && self.board[i + w] == Some(a + 2)
                        && self.board[i + w + 1] == Some(a + 3)
                    {
                        return Some(i);
                    }
                }
            }
        }
        None
    }

    fn board_counts(&self) -> [u8; TOTAL_SETS] {
        let mut n = [0u8; TOTAL_SETS];
        for card in self.board.iter().flatten() {
            n[(*card / 4) as usize] += 1;
        }
        n
    }

    /// Anti-deadlock: at least one set must be entirely on the board.
    fn ensure_playable(&mut self) {
        let n = self.board_counts();
        if n.iter().any(|&v| v == 4) {
            return;
        }
        let best = (0..TOTAL_SETS).max_by_key(|&s| n[s]).unwrap_or(0);
        if n[best] == 0 {
            return;
        }
        let best = best as u8;
        for p in 0..self.pool.len() {
            if self.pool[p] / 4 != best {
                continue;
            }
            let others: Vec<usize> = (0..self.board.len())
                .filter(|&i| self.board[i].map_or(false, |c| c / 4 != best))
                .collect();
            if others.is_empty() {
                break;
            }
            let i = others[self.random(others.len())];
            if let Some(old) = self.board[i] {
                self.board[i] = Some(self.pool[p]);
                self.pool[p] = old;
            }
        }
    }

    /// Gravity, refill and cascading clears.
    fn settle(&mut self) {
        loop {
            self.gravity();
            self.refill();
            if self.find_complete().is_none() {
                self.ensure_playable();
            }
            match self.find_complete() {
                Some(i) => {
                    let w = self.cols;
                    for k in [i, i + 1, i + w, i + w + 1] {
                        self.board[k] = None;
                    }
                    self.score += 100;
                    self.message = "Good!".into();
                }
                None => break,
            }
        }
    }

    fn advance_if_done(&mut self) {
        if self.pool.is_empty() && self.board.iter().all(Option::is_none) {
            self.history.push_back(std::mem::take(&mut self.sets));
            while self.history.len() > COOLDOWN {
                self.history.pop_front();
            }
            self.round += 1;
            self.start_round(None);
        }
    }

    /// True when the two orthogonal neighbours belong together (`a` before `b`).
    pub fn linked(&self, a: usize, b: usize) -> bool {
        match (self.board[a], self.board[b]) {
            (Some(x), Some(y)) => {
                if b == a + 1 && b % self.cols != 0 {
                    x % 2 == 0 && y == x + 1
                } else if b == a + self.cols {
                    x % 4 < 2 && y == x + 2
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// All cells connected to `start` by correct joins.
    pub fn group(&self, start: usize) -> Vec<usize> {
        let w = self.cols;
        let mut out = vec![start];
        let mut k = 0;
        while k < out.len() {
            let i = out[k];
            k += 1;
            let mut next = Vec::with_capacity(4);
            if i % w > 0 && self.linked(i - 1, i) {
                next.push(i - 1);
            }
            if i % w + 1 < w && self.linked(i, i + 1) {
                next.push(i + 1);
            }
            if i >= w && self.linked(i - w, i) {
                next.push(i - w);
            }
            if i + w < self.board.len() && self.linked(i, i + w) {
                next.push(i + w);
            }
            for n in next {
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// Drag the group under `from` so that the grabbed tile lands on `to`.
    pub fn move_group(&mut self, from: usize, to: usize) -> bool {
        let len = self.board.len();
        if from == to || from >= len || to >= len || self.board[from].is_none() {
            return false;
        }
        let w = self.cols as isize;
        let dr = to as isize / w - from as isize / w;
        let dc = to as isize % w - from as isize % w;
        let group = self.group(from);
        let mut target = Vec::with_capacity(group.len());
        for &i in &group {
            let r = i as isize / w + dr;
            let c = i as isize % w + dc;
            if r < 0 || c < 0 || r >= self.rows as isize || c >= w {
                return false;
            }
            target.push((r * w + c) as usize);
        }
        let old = self.board.clone();
        for (k, &i) in group.iter().enumerate() {
            self.board[target[k]] = old[i];
        }
        let vacated = group.iter().filter(|i| !target.contains(i));
        let displaced = target.iter().filter(|i| !group.contains(i));
        for (&v, &d) in vacated.zip(displaced) {
            self.board[v] = old[d];
        }
        self.message.clear();
        self.settle();
        self.advance_if_done();
        true
    }

    /// Four-card help: 4 on board, then 3 + 1 stock, then 2 + 2 stock.
    pub fn help(&mut self) {
        if self.help_left == 0 {
            self.message = "No help left this round.".into();
            return;
        }
        let n = self.board_counts();
        let found = [4u8, 3, 2].iter().find_map(|&visible| {
            (0..TOTAL_SETS as u8).find(|&s| {
                n[s as usize] == visible
                    && self.pool.iter().filter(|&&c| c / 4 == s).count() >= (4 - visible) as usize
            })
        });
        let Some(set) = found else {
            self.message = "No complete set available.".into();
            return;
        };
        for card in self.board.iter_mut() {
            if card.map_or(false, |c| c / 4 == set) {
                *card = None;
            }
        }
        self.pool.retain(|&c| c / 4 != set);
        self.help_left -= 1;
        self.score += 40;
        self.message = "Help: one set removed.".into();
        self.settle();
        self.advance_if_done();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_rest_for_three_rounds() {
        let mut g = Game::new(7, None);
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for _ in 0..160 {
            assert!(g.sets.len() <= MAX_PER_ROUND);
            for prev in seen.iter().rev().take(COOLDOWN) {
                assert!(g.sets.iter().all(|s| !prev.contains(s)));
            }
            seen.push(g.sets.clone());
            g.history.push_back(std::mem::take(&mut g.sets));
            while g.history.len() > COOLDOWN {
                g.history.pop_front();
            }
            g.round += 1;
            g.start_round(None);
        }
    }

    #[test]
    fn random_moves_keep_every_card_and_stay_playable() {
        let mut g = Game::new(99, None);
        for _ in 0..5000 {
            let len = g.board.len();
            let (a, b) = (g.random(len), g.random(len));
            g.move_group(a, b);
            let cards = g.pool.len() + g.board.iter().flatten().count();
            assert_eq!(cards % 4, 0);
            assert!(g.board_counts().iter().any(|&v| v == 4));
        }
    }

    #[test]
    fn a_small_round_never_repeats_a_photo() {
        for seed in 1..200 {
            let g = Game::new(seed, None);
            let mut photos: Vec<usize> = g.sets.iter().map(|&s| s as usize % PHOTOS).collect();
            photos.sort_unstable();
            photos.dedup();
            assert_eq!(photos.len(), g.sets.len());
        }
    }

    #[test]
    fn help_can_finish_a_round() {
        let mut g = Game::new(3, None);
        for _ in 0..100 {
            g.help_left = 1;
            g.help();
            if g.round > 1 {
                break;
            }
        }
        assert!(g.round > 1);
    }
}
