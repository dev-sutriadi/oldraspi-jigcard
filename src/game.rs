//! Pure game rules (no X11). A card is `set * 4 + quadrant`
//! (quadrant: 0 top-left, 1 top-right, 2 bottom-left, 3 bottom-right).

use std::collections::VecDeque;

pub const TOTAL_SETS: usize = 166;
/// A set used in one round is excluded from the next `COOLDOWN` rounds.
pub const COOLDOWN: usize = 3;
/// The biggest deal (hard, 6 columns x 7 rows). The cooldown can always be honoured.
pub const MAX_PER_ROUND: usize = 20;

/// Cards that have just replaced others: the board right after they arrived, and where they are.
pub struct Step {
    pub board: Vec<Option<u16>>,
    pub fresh: Vec<usize>,
}

pub struct Game {
    pub round: u32,
    pub score: u32,
    pub rows: usize,
    pub cols: usize,
    pub board: Vec<Option<u16>>,
    /// Reserve cards waiting above each column; the last one falls first.
    pub stocks: Vec<Vec<u16>>,
    pub sets: Vec<u8>,
    pub history: VecDeque<Vec<u8>>,
    pub help_left: u8,
    pub message: String,
    /// Replacements not yet shown, oldest first. The front end takes and animates them.
    pub steps: Vec<Step>,
    seed: u64,
}

pub fn is_hard(round: u32) -> bool {
    round % 5 == 0
}

/// Reserve cards per column.
pub fn reserve(round: u32) -> usize {
    if is_hard(round) {
        6
    } else {
        4
    }
}

/// Board size as (columns, rows).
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

/// Reserve cards of each column. A picture has four cards, so where the board and the reserves
/// do not add up to a multiple of four, the two outer columns take one card more.
fn reserves(round: u32) -> Vec<usize> {
    let (cols, rows) = layout(round);
    let mut out = vec![reserve(round); cols];
    let extra = (4 - (cols * (rows + reserve(round))) % 4) % 4;
    for c in [0, cols - 1].into_iter().take(extra) {
        out[c] += 1;
    }
    out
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
            stocks: Vec::new(),
            sets: Vec::new(),
            history: VecDeque::new(),
            help_left: 3,
            message: String::new(),
            steps: Vec::new(),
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

    fn shuffle<T>(&mut self, v: &mut [T]) {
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
        free.truncate(count);
        free
    }

    fn start_round(&mut self, resume: Option<Vec<u8>>) {
        let (cols, rows) = layout(self.round);
        self.rows = rows;
        self.cols = cols;
        self.help_left = if is_hard(self.round) { 1 } else { 3 };
        let cells = rows * cols;
        let sizes = reserves(self.round);
        let count = (cells + sizes.iter().sum::<usize>()) / 4;
        // A save from an older version may hold a different number of sets.
        self.sets = match resume {
            Some(s) if s.len() == count => s,
            _ => self.pick_sets(count),
        };
        let mut pool: Vec<u16> = self
            .sets
            .iter()
            .flat_map(|s| (0..4).map(move |q| u16::from(*s) * 4 + q))
            .collect();
        self.shuffle(&mut pool);
        // The board takes its cards first; the rest are the reserves.
        self.board = pool.drain(..cells).map(Some).collect();
        self.stocks = sizes.iter().map(|&n| pool.drain(..n).collect()).collect();
        self.message = String::new();
        self.settle();
        // A new deal is shown as it is.
        self.steps.clear();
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

    /// Fill empty cells from the reserves and return the cells filled.
    fn refill(&mut self) -> Vec<usize> {
        let mut filled = Vec::new();
        for i in (0..self.board.len()).rev() {
            if self.board[i].is_none() {
                self.board[i] = self.stocks[i % self.cols].pop();
                if self.board[i].is_some() {
                    filled.push(i);
                }
            }
        }
        filled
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
            n[usize::from(*card / 4)] += 1;
        }
        n
    }

    /// Anti-deadlock: at least one set must be entirely on the board.
    fn ensure_playable(&mut self) -> Vec<usize> {
        let mut swapped = Vec::new();
        let n = self.board_counts();
        if n.iter().any(|&v| v == 4) {
            return swapped;
        }
        let best = (0..TOTAL_SETS).max_by_key(|&s| n[s]).unwrap_or(0);
        if n[best] == 0 {
            return swapped;
        }
        let best = best as u16;
        for c in 0..self.stocks.len() {
            for p in 0..self.stocks[c].len() {
                if self.stocks[c][p] / 4 != best {
                    continue;
                }
                let others: Vec<usize> = (0..self.board.len())
                    .filter(|&i| self.board[i].map_or(false, |card| card / 4 != best))
                    .collect();
                if others.is_empty() {
                    return swapped;
                }
                let i = others[self.random(others.len())];
                if let Some(old) = self.board[i] {
                    self.board[i] = Some(self.stocks[c][p]);
                    self.stocks[c][p] = old;
                    swapped.push(i);
                }
            }
        }
        swapped
    }

    /// Gravity, refill and cascading clears.
    fn settle(&mut self) {
        loop {
            self.gravity();
            let mut fresh = self.refill();
            if self.find_complete().is_none() {
                fresh.extend(self.ensure_playable());
                // A cell may be both refilled and swapped.
                fresh.sort_unstable();
                fresh.dedup();
            }
            if !fresh.is_empty() {
                self.steps.push(Step {
                    board: self.board.clone(),
                    fresh,
                });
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
        if self.stock_len() == 0 && self.board.iter().all(Option::is_none) {
            self.history.push_back(std::mem::take(&mut self.sets));
            while self.history.len() > COOLDOWN {
                self.history.pop_front();
            }
            self.round += 1;
            self.start_round(None);
        }
    }

    pub fn stock_len(&self) -> usize {
        self.stocks.iter().map(Vec::len).sum()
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
                    && self
                        .stocks
                        .iter()
                        .flatten()
                        .filter(|&&c| c / 4 == u16::from(s))
                        .count()
                        >= (4 - visible) as usize
            })
        });
        let Some(set) = found else {
            self.message = "No complete set available.".into();
            return;
        };
        for card in self.board.iter_mut() {
            if card.map_or(false, |c| c / 4 == u16::from(set)) {
                *card = None;
            }
        }
        for stock in &mut self.stocks {
            stock.retain(|&c| c / 4 != u16::from(set));
        }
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
            let cards = g.stock_len() + g.board.iter().flatten().count();
            assert_eq!(cards % 4, 0);
            assert!(g.board_counts().iter().any(|&v| v == 4));
        }
    }

    #[test]
    fn every_picture_has_four_distinct_cards() {
        let g = Game::new(5, None);
        let mut cards: Vec<u16> = g.stocks.concat();
        cards.extend(g.board.iter().flatten());
        cards.sort_unstable();
        cards.dedup();
        assert_eq!(cards.len(), g.sets.len() * 4);
        assert_eq!((TOTAL_SETS as u16 - 1) * 4 + 3, 663);
    }

    #[test]
    fn reserves_are_four_per_column_and_six_when_hard() {
        assert_eq!(layout(51), (4, 5)); // 4 columns, 5 rows
        for round in [1, 5, 51, 55, 101, 105] {
            let mut g = Game::new(11, None);
            g.round = round;
            g.score = 0;
            g.start_round(None);
            // A picture finished by the deal itself drops reserves at once.
            if g.score == 0 {
                assert_eq!(g.stocks.len(), g.cols);
                let sizes: Vec<usize> = g.stocks.iter().map(Vec::len).collect();
                assert_eq!(sizes, reserves(round));
            }
            let held: usize = reserves(round).iter().sum();
            assert_eq!(g.sets.len() * 4, g.rows * g.cols + held);
            assert!(reserves(round).iter().all(|&n| n >= reserve(round)));
        }
    }

    #[test]
    fn only_the_cleared_columns_take_from_their_reserve() {
        let mut g = Game::new(1, None);
        // Columns 0 and 1 hold a picture that is one swap from finished.
        g.board = (0..16).map(|i| Some(100 + 4 * i as u16 + 1)).collect();
        g.board[8] = Some(0);
        g.board[9] = Some(1);
        g.board[12] = Some(3);
        g.board[13] = Some(2);
        g.stocks = vec![vec![200, 205, 210, 215]; 4];
        assert!(g.move_group(12, 13));
        let left: Vec<usize> = g.stocks.iter().map(Vec::len).collect();
        assert_eq!(left, [2, 2, 4, 4]);
        // The emptied cells get reserve cards, which are shown face down first. (A cell swapped
        // to keep the board playable is shown that way too.)
        assert!([0, 1, 4, 5].iter().all(|i| g.steps[0].fresh.contains(i)));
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
