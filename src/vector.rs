//! Small anti-aliased polygon filler, ported from oldraspi-solitaire (`rsol`).
use crate::art::Sprite;

const SUB: i32 = 4;

#[derive(Clone, Default)]
pub struct Path(Vec<Vec<(f32, f32)>>);

impl Path {
    pub fn poly(p: &[(f32, f32)]) -> Path {
        Path(vec![p.to_vec()])
    }
    pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Path {
        let c = (0..24)
            .map(|i| {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 24.0).sin_cos();
                (cx + rx * c, cy + ry * s)
            })
            .collect();
        Path(vec![c])
    }
    pub fn map(&self, f: impl Fn(f32, f32) -> (f32, f32)) -> Path {
        Path(
            self.0
                .iter()
                .map(|c| c.iter().map(|&(x, y)| f(x, y)).collect())
                .collect(),
        )
    }
    /// Outline of width `w`; `closed` joins the last point to the first.
    pub fn stroke(&self, w: f32, closed: bool) -> Path {
        let mut out = Path::default();
        for c in &self.0 {
            let n = if closed { c.len() } else { c.len() - 1 };
            for i in 0..n {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let l = (dx * dx + dy * dy).sqrt();
                if l < 1e-3 {
                    continue;
                }
                let (ux, uy) = (dx / l * w / 2.0, dy / l * w / 2.0);
                // extend the ends slightly so the joints stay tight
                let (a, b) = (
                    (a.0 - ux * 0.6, a.1 - uy * 0.6),
                    (b.0 + ux * 0.6, b.1 + uy * 0.6),
                );
                out.0.push(vec![
                    (a.0 + uy, a.1 - ux),
                    (b.0 + uy, b.1 - ux),
                    (b.0 - uy, b.1 + ux),
                    (a.0 - uy, a.1 + ux),
                ]);
            }
        }
        out
    }
}

/// Fill `p` (nonzero rule) with `color`.
pub fn fill(sp: &mut Sprite, p: &Path, color: u32) {
    let pts = || p.0.iter().flatten();
    let lo = pts().fold(f32::MAX, |m, q| m.min(q.1)).floor().max(0.0) as i32;
    let hi = (pts().fold(f32::MIN, |m, q| m.max(q.1)).ceil() as i32).min(sp.h);
    let mut row = vec![0f32; sp.w as usize];
    let mut hits: Vec<(f32, i32)> = vec![];
    for y in lo..hi {
        row.fill(0.0);
        for s in 0..SUB {
            let sy = y as f32 + (s as f32 + 0.5) / SUB as f32;
            hits.clear();
            for c in &p.0 {
                let mut a = c[c.len() - 1];
                for &b in c {
                    if (a.1 <= sy) != (b.1 <= sy) {
                        hits.push((
                            a.0 + (sy - a.1) * (b.0 - a.0) / (b.1 - a.1),
                            if b.1 > a.1 { 1 } else { -1 },
                        ));
                    }
                    a = b;
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut wind = 0;
            for i in 0..hits.len() {
                if wind != 0 {
                    span(&mut row, hits[i - 1].0, hits[i].0);
                }
                wind += hits[i].1;
            }
        }
        for (x, &c) in row.iter().enumerate() {
            sp.put(x as i32, y, color, c);
        }
    }
}

/// Add the coverage of the horizontal span [a, b) to the row.
fn span(row: &mut [f32], a: f32, b: f32) {
    let (a, b) = (a.max(0.0), b.min(row.len() as f32));
    if b <= a {
        return;
    }
    let k = 1.0 / SUB as f32;
    for x in a as usize..(b.ceil() as usize).min(row.len()) {
        row[x] += k * (b.min(x as f32 + 1.0) - a.max(x as f32));
    }
}
