//! Where each TV goes, for each way of seeing them: plain sums of the display's size, the number of TVs and which has the focus,
//! with nothing of the compositor's in them, so that a test can look at them.
//!
//! Every TV is laid out at one size, `Place::size`, the focused one's, and made smaller by `scale`: the compositor turns and shrinks
//! it about its middle, and its picture is never drawn again for a size.

/// A rectangle of the screen, in pixels: its corner and its size.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn middle(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// Where a TV is in a view: its middle (z out of the screen, towards whoever's watching), how much of the focused one's size it
/// is, how far it's turned about its upright (degrees, to the left), how much it's darkened, and how much of it shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub scale: f32,
    pub turn: f32,
    pub dim: f32,
    pub shown: f32,
}

/// The ways of seeing them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// The focused TV big in the middle, the rest in a row either side going back into the dark, turned towards it.
    Row,
    /// Every TV the same size, side by side and row under row, all of them facing out; the focused one lifted a little.
    Grid,
    /// The TVs covering as much of the display as they can, edge to edge (`tiling`): as many as fit a grid of equal ones, and
    /// otherwise some bigger than the rest, the focused one in the biggest place.
    Mosaic,
    /// The TVs hanging at different depths in the void, each in a place of its own, drifting; the focused one comes forward.
    Float,
    /// The focused TV filling the display, the rest gone.
    Full,
}

impl View {
    /// The views Tab goes through, in turn.
    pub const SWITCHED: [View; 4] = [View::Row, View::Grid, View::Mosaic, View::Float];

    /// Its name, as the settings and the daemon have it.
    pub fn key(self) -> &'static str {
        match self {
            View::Row => "row",
            View::Grid => "grid",
            View::Mosaic => "mosaic",
            View::Float => "float",
            View::Full => "full",
        }
    }

    pub fn of_key(key: &str) -> Option<View> {
        View::SWITCHED.into_iter().find(|v| v.key() == key)
    }

    /// The view `by` along from this one, of those Tab goes through.
    pub fn next(self, by: i32) -> View {
        let at = View::SWITCHED.iter().position(|v| *v == self).unwrap_or(0) as i32;
        View::SWITCHED[(at + by).rem_euclid(View::SWITCHED.len() as i32) as usize]
    }

    /// Whether the TVs stand on a floor in it, their reflections under them.
    pub fn floor(self) -> bool {
        self == View::Row
    }
}

/// The size every TV's laid out at on `display`, the focused one's: 16:9, a little under half the display's width, and never
/// taller than half its height.
pub fn size(display: Rect) -> (f32, f32) {
    let w = (display.w * 0.44).min(display.h * 0.5 * 16.0 / 9.0);
    (w, w * 9.0 / 16.0)
}

/// Where the focused TV's middle is on `display`: a little above its middle, leaving room under it for its reflection and its name.
pub fn focus_middle(display: Rect) -> (f32, f32) {
    (display.x + display.w / 2.0, display.y + display.h * 0.42)
}

/// How much of the focused one's size the rest in the row are.
const SIDE: f32 = 0.62;

/// How far a TV is from the one with the focus, after which it's out of sight.
const SEEN: f32 = 7.0;

/// The gap between the grid's TVs, as much of one's width.
const GAP: f32 = 0.07;

/// How much bigger the focused TV is in the grid than the rest: lifted towards whoever's watching.
const LIFTED: f32 = 1.07;

/// Where the grid may go on `display`: under a margin at the top, between one either side, and over room at the bottom for the
/// focused TV's name.
fn grid_area(d: Rect) -> Rect {
    Rect { x: d.x + d.w * 0.06, y: d.y + d.h * 0.07, w: d.w * 0.88, h: d.h * 0.73 }
}

/// The grid for `n` TVs on `display`: how many across, how many down, and how wide each is (never wider than the row's focused
/// one). Whichever way has them biggest, and of two as big the one with fewer across.
pub fn grid(display: Rect, n: usize) -> (usize, usize, f32) {
    let n = n.max(1);
    let a = grid_area(display);
    let most = size(display).0;
    let mut best = (1, n, 0.0);
    for across in 1..=n {
        let down = n.div_ceil(across);
        let by_width = a.w / (across as f32 + GAP * (across as f32 - 1.0));
        let by_height = a.h / (down as f32 * 9.0 / 16.0 + GAP * (down as f32 - 1.0));
        let wide = by_width.min(by_height).min(most);
        if wide > best.2 + 0.5 {
            best = (across, down, wide);
        }
    }
    best
}

/// Where the top of the focused TV's name goes in `view` on `display`, with `n` TVs: under it, or in the grid under them all.
pub fn label_top(view: View, display: Rect, n: usize) -> f32 {
    match view {
        View::Grid => {
            let (_, down, wide) = grid(display, n);
            let tall = down as f32 * wide * 9.0 / 16.0 + (down as f32 - 1.0) * wide * GAP;
            let a = grid_area(display);
            a.y + (a.h + tall) / 2.0 + wide * GAP * LIFTED + display.h * 0.03
        }
        _ => focus_middle(display).1 + size(display).1 * float_scale(view) / 2.0 + display.h * 0.085,
    }
}

/// How big the focused TV is in `view`: smaller when floating, to leave the void room around it.
fn float_scale(view: View) -> f32 {
    if view == View::Float { 0.8 } else { 1.0 }
}

/// Where TV `i` of `n` waits in the void when it doesn't have the focus, floating: on an arc about the focused one, from its left
/// a little below the middle, over the top, round to its right, every other one further back, and with a lot of them, some further back again; smaller
/// and darker the further, turned a little towards the middle, and kept on the display. Each has a place of its own, whichever has the focus, so that
/// only the one coming forward and the one going back move.
fn home(display: Rect, i: usize, n: usize) -> Place {
    let (w, h) = size(display);
    let (cx, cy) = focus_middle(display);
    let e = eye(display);
    let layers = n.div_ceil(7).clamp(2, 5);
    let deep = (i % layers) as f32;
    let far = deep / (layers - 1) as f32;
    let z = -(w * 0.55 + deep * w * 0.75);
    let scale = 0.55;
    let shrink = 1.0 / (1.0 - z / e);
    let (half_w, half_h) = (w * scale * shrink / 2.0, h * scale * shrink / 2.0);
    let t = (i as f32 + 0.5) / n.max(1) as f32;
    let angle = (160.0 + t * 220.0f32).to_radians();
    // Where it's seen: wide either side, and lower over the top, where there's less room.
    let up = if angle.sin() < 0.0 { 0.40 } else { 0.30 };
    let px = (cx + angle.cos() * display.w * (0.36 + 0.04 * far)).clamp(display.x + half_w + display.w * 0.02, display.x + display.w - half_w - display.w * 0.02);
    let py = (cy + angle.sin() * display.h * up).clamp(display.y + half_h + display.h * 0.03, display.y + display.h * 0.86 - half_h);
    let turn = -((px - cx) / display.w * 60.0).clamp(-24.0, 24.0);
    Place { x: cx + (px - cx) / shrink, y: cy + (py - cy) / shrink, z, scale, turn, dim: 0.3 + 0.16 * far, shown: 1.0 - 0.12 * far }
}

/// The focused TV of `n` as it's seen on `display`, for the glow about it, in the views where that's what tells it from the rest.
pub fn ringed(view: View, display: Rect, focus: usize, n: usize) -> Option<Rect> {
    if n == 0 {
        return None;
    }
    match view {
        View::Mosaic => {
            let places = mosaic(display, n);
            Some(places.get(slot(&places, focus, focus)).copied().unwrap_or(display))
        }
        View::Grid => {
            let (p, (w, h)) = (place(view, display, focus, focus, n), size(display));
            let (w, h) = (w * p.scale, h * p.scale);
            Some(Rect { x: p.x - w / 2.0, y: p.y - h / 2.0, w, h })
        }
        View::Row | View::Float | View::Full => None,
    }
}

/// Where TV `i` of `n` goes in `view` on `display`, with TV `focus` focused.
pub fn place(view: View, display: Rect, i: usize, focus: usize, n: usize) -> Place {
    let (cx, cy) = focus_middle(display);
    let d = i as f32 - focus as f32;
    match view {
        View::Grid => {
            let (across, down, wide) = grid(display, n);
            let (tall, gap) = (wide * 9.0 / 16.0, wide * GAP);
            let a = grid_area(display);
            let (row, col) = (i / across, i % across);
            // A last row that isn't full is in the middle, under the rest.
            let in_row = across.min(n.saturating_sub(row * across)).max(1) as f32;
            let row_wide = in_row * wide + (in_row - 1.0) * gap;
            let all_tall = down as f32 * tall + (down as f32 - 1.0) * gap;
            let x = a.x + (a.w - row_wide) / 2.0 + col as f32 * (wide + gap) + wide / 2.0;
            let y = a.y + (a.h - all_tall) / 2.0 + row as f32 * (tall + gap) + tall / 2.0;
            let focused = i == focus;
            let scale = wide / size(display).0 * if focused { LIFTED } else { 1.0 };
            // None dimmed, as in a mosaic.
            Place { x, y, z: 0.0, scale, turn: 0.0, dim: 0.0, shown: 1.0 }
        }
        View::Mosaic => {
            let places = mosaic(display, n);
            let r = places.get(slot(&places, i, focus)).copied().unwrap_or(display);
            let (x, y) = r.middle();
            // None dimmed: every one's watched in a mosaic. The focused one's known by a glow about it instead (`ringed`).
            Place { x, y, z: 0.0, scale: r.w / size(display).0, turn: 0.0, dim: 0.0, shown: 1.0 }
        }
        View::Float => {
            if i == focus {
                Place { x: cx, y: cy, z: 0.0, scale: float_scale(view), turn: 0.0, dim: 0.0, shown: 1.0 }
            } else {
                home(display, i, n)
            }
        }
        View::Full => {
            let (w, h) = size(display);
            let scale = (display.w / w).max(display.h / h);
            let (mx, my) = display.middle();
            if d == 0.0 {
                Place { x: mx, y: my, z: 0.0, scale, turn: 0.0, dim: 0.0, shown: 1.0 }
            } else {
                // The rest go on past the edges, where the row would have them, and out of sight.
                let side = d.signum();
                Place { x: mx + side * display.w * (0.75 + 0.25 * d.abs()), y: my, z: -200.0, scale: 0.6, turn: -side * 50.0, dim: 0.6, shown: 0.0 }
            }
        }
        View::Row => {
            if d == 0.0 {
                return Place { x: cx, y: cy, z: 0.0, scale: 1.0, turn: 0.0, dim: 0.0, shown: 1.0 };
            }
            let (side, far) = (d.signum(), d.abs());
            let (w, _) = size(display);
            // The first either side just clears the focused one as it's seen, turned to it; each after is nearer the last than the
            // first is to the focus, further back and further round, tucked behind it, as on a curve going away.
            let first = w * 0.85;
            let step = w * 0.2;
            let x = cx + side * (first + (far - 1.0) * step);
            let z = -(w * 0.3 + (far - 1.0) * w * 0.13);
            let turn = -side * (55.0 + (far - 1.0).min(4.0) * 2.0);
            let dim = (0.32 + (far - 1.0) * 0.1).min(0.8);
            let shown = if far > SEEN { 0.0 } else { (1.0 - (far - 1.0) * 0.12).clamp(0.0, 1.0) };
            Place { x, y: cy, z, scale: SIDE, turn, dim, shown }
        }
    }
}

/// A mosaic's tiles: the grid of 16:9 cells they're laid on, how many across and down, and each tile's corner in it (a column,
/// which may be half way along one, and a row) and how many cells it is across and down, the biggest first and then as they're
/// read, left to right and down.
#[derive(Clone, PartialEq, Debug)]
pub struct Tiling {
    pub across: u32,
    pub down: u32,
    pub tiles: Vec<(f32, f32, u32)>,
}

/// A TV's shape, wide for tall.
const WIDE: f32 = 16.0 / 9.0;

/// The gap between a mosaic's TVs, as much of the display's height: a hairline, so that each is seen as one.
const SEAM: f32 = 0.003;

/// How much of a display `wide` for tall a tiling's grid covers, `across` by `down` cells of 16:9, as big as it can be on it.
fn fits(across: u32, down: u32, wide: f32) -> f32 {
    let r = across as f32 * WIDE / down as f32;
    r.min(wide) / r.max(wide)
}

/// How `n` TVs are laid out as a mosaic on a display `wide` for tall, worked out once for each and kept: of every way of laying
/// them on a grid of 16:9 cells, up to six by six, each TV a square of cells and none over another and none more than three times
/// as wide as another, the one that covers the most of the display; of two that cover as much, the one whose biggest is the
/// nearest the size of its smallest, and then the one whose TVs are nearer one size all through. Two and three go as asked for,
/// two from corner to corner and three as two over one, unless TVs all of one size cover clearly more another way (two side by
/// side on a very wide display).
pub fn tiling(n: usize, wide: f32) -> Tiling {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static KEPT: OnceLock<Mutex<HashMap<(usize, u32), Tiling>>> = OnceLock::new();
    let key = (n, (wide * 100.0).round() as u32);
    let kept = KEPT.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(t) = kept.lock().ok().and_then(|k| k.get(&key).cloned()) {
        return t;
    }
    let t = work_out(n.max(1), wide);
    if let Ok(mut k) = kept.lock() {
        k.insert(key, t.clone());
    }
    t
}

/// A tiling's worth: how much of the display it covers, how many times as wide as its smallest TV its biggest is, and how near
/// one size its TVs are all through (the sum of the squares of each one's share of the display: the less, the nearer). It's
/// shown by its TVs' outline, not its grid's, which may have a row or a column more than they take.
fn worth(t: &Tiling, wide: f32) -> (f32, f32, f32) {
    let (across, down) = outline(t);
    let cells = across * down;
    let fit = fits_f(across, down, wide);
    let covered: f32 = t.tiles.iter().map(|&(_, _, s)| (s * s) as f32).sum::<f32>() / cells * fit;
    let even: f32 = t.tiles.iter().map(|&(_, _, s)| ((s * s) as f32 / cells * fit).powi(2)).sum();
    (covered, spread(t), even)
}

/// How many cells across and down a tiling's TVs reach, from the first's corner to the last's.
fn outline(t: &Tiling) -> (f32, f32) {
    let (mut l, mut tp, mut r, mut b) = (f32::MAX, f32::MAX, 0.0f32, 0.0f32);
    for &(x, y, s) in &t.tiles {
        (l, tp, r, b) = (l.min(x), tp.min(y), r.max(x + s as f32), b.max(y + s as f32));
    }
    ((r - l).max(1.0), (b - tp).max(1.0))
}

/// `fits`, for an outline.
fn fits_f(across: f32, down: f32, wide: f32) -> f32 {
    let r = across * WIDE / down;
    r.min(wide) / r.max(wide)
}

/// How many times as wide as its smallest TV a tiling's biggest is.
fn spread(t: &Tiling) -> f32 {
    let (big, small) = t.tiles.iter().fold((0, u32::MAX), |(b, s), &(_, _, x)| (b.max(x), s.min(x)));
    big as f32 / small.max(1) as f32
}

/// The most times as wide as another a TV of a mosaic may be.
const SPREAD: f32 = 3.0;

fn work_out(n: usize, wide: f32) -> Tiling {
    // As many as an even grid has room for, past what's worth searching.
    if n > 36 {
        let mut best: Option<(f32, Tiling)> = None;
        for across in 1..=n as u32 {
            let down = (n as u32).div_ceil(across);
            let tiles = (0..n as u32).map(|i| ((i % across) as f32, (i / across) as f32, 1)).collect();
            let t = Tiling { across, down, tiles };
            let w = worth(&t, wide).0;
            if best.as_ref().is_none_or(|b| w > b.0) {
                best = Some((w, t));
            }
        }
        return best.map(|b| b.1).unwrap_or(Tiling { across: 1, down: 1, tiles: vec![(0.0, 0.0, 1)] });
    }
    let asked = match n {
        2 => Some(Tiling { across: 2, down: 2, tiles: vec![(0.0, 0.0, 1), (1.0, 1.0, 1)] }),
        3 => Some(Tiling { across: 2, down: 2, tiles: vec![(0.0, 0.0, 1), (1.0, 0.0, 1), (0.5, 1.0, 1)] }),
        _ => None,
    };
    // What was asked for stands unless TVs all of one size cover half as much again another way; of those searched, one that
    // covers more, or as much with its biggest nearer its smallest, or its TVs nearer one size all through.
    let mut asked_best = asked.is_some();
    let most_spread = if n <= 3 { 1.0 } else { SPREAD };
    let mut best: Option<((f32, f32, f32), Tiling)> = asked.map(|t| (worth(&t, wide), t));
    // The grids that cover the most of the display first, and of those the fewest cells, which are quickest; all of them share
    // what time there is.
    let mut grids: Vec<(u32, u32)> = (1..=6u32).flat_map(|a| (1..=6u32).map(move |d| (a, d))).filter(|&(a, d)| (a * d) as usize >= n).collect();
    grids.sort_by(|x, y| fits(y.0, y.1, wide).total_cmp(&fits(x.0, x.1, wide)).then((x.0 * x.1).cmp(&(y.0 * y.1))));
    let mut steps = 1_500_000u32;
    for (across, down) in grids {
        let fit = fits(across, down, wide);
        let floor = best.as_ref().map_or(0.0, |b| b.0.0);
        if fit + 1e-4 < floor || steps == 0 {
            continue;
        }
        // Nothing beats TVs all of one size covering all a grid can.
        if let Some((b, _)) = &best
            && !asked_best
            && b.1 == 1.0
            && b.0 >= fit - 0.002
        {
            break;
        }
        for t in tilings(across, down, n, fit, floor, &mut steps) {
            let w = worth(&t, wide);
            if w.1 > most_spread + 1e-3 {
                continue;
            }
            let better = match &best {
                None => true,
                Some((b, _)) if asked_best => w.0 > b.0 * 1.5,
                Some((b, _)) => w.0 > b.0 + 0.002 || ((w.0 - b.0).abs() <= 0.002 && (w.1 < b.1 || (w.1 == b.1 && w.2 < b.2 - 1e-6))),
            };
            if better {
                best = Some((w, t));
                asked_best = false;
            }
        }
    }
    best.map(|b| b.1).unwrap_or(Tiling { across: 1, down: 1, tiles: vec![(0.0, 0.0, 1)] })
}

/// Every way of laying `n` squares of cells on a grid `across` by `down`, none over another, with no more cells left empty than
/// could still cover as much as `floor` of the display, which the grid covers `fit` of: each the biggest first, then as read.
fn tilings(across: u32, down: u32, n: usize, fit: f32, floor: f32, steps: &mut u32) -> Vec<Tiling> {
    struct Search {
        across: u32,
        down: u32,
        n: usize,
        most_empty: usize,
        taken: Vec<bool>,
        tiles: Vec<(u32, u32, u32)>,
        found: Vec<Tiling>,
        /// How many more steps it may take: this keeps it from taking long.
        steps: u32,
        /// Which way through: the sizes nearest the room there is for each first, or the biggest.
        even_first: bool,
    }
    impl Search {
        fn more(&mut self, empty: usize) {
            if self.steps == 0 || self.found.len() >= 600 {
                return;
            }
            self.steps -= 1;
            let left = self.taken.iter().filter(|t| !**t).count();
            if self.tiles.len() == self.n {
                // The rest left empty, if that many may be.
                if empty + left <= self.most_empty {
                    let mut t: Vec<(f32, f32, u32)> = self.tiles.iter().map(|&(x, y, s)| (x as f32, y as f32, s)).collect();
                    t.sort_by(|a, b| b.2.cmp(&a.2).then(a.1.total_cmp(&b.1)).then(a.0.total_cmp(&b.0)));
                    self.found.push(Tiling { across: self.across, down: self.down, tiles: t });
                }
                return;
            }
            if self.tiles.len() + left < self.n {
                return;
            }
            let Some(at) = self.taken.iter().position(|t| !t) else { return };
            let (x, y) = ((at as u32) % self.across, (at as u32) / self.across);
            let biggest = (self.across - x).min(self.down - y);
            let across = self.across;
            let cell = move |dx: u32, dy: u32| ((y + dy) * across + x + dx) as usize;
            // The biggest first; or, the other way through, the size nearest the room there is for each still to come, which finds
            // as many as a grid of six by six has room for, all near one size, quickly.
            let mut sizes: Vec<u32> = (1..=biggest).rev().collect();
            if self.even_first {
                let each = left as f32 / (self.n - self.tiles.len()) as f32;
                sizes.sort_by(|a, b| ((a * a) as f32 - each).abs().total_cmp(&((b * b) as f32 - each).abs()).then(b.cmp(a)));
            }
            for s in sizes {
                if !(0..s).all(|dy| (0..s).all(|dx| !self.taken[cell(dx, dy)])) {
                    continue;
                }
                let square: Vec<usize> = (0..s).flat_map(|dy| (0..s).map(move |dx| (dx, dy))).map(|(dx, dy)| cell(dx, dy)).collect();
                for &c in &square {
                    self.taken[c] = true;
                }
                self.tiles.push((x, y, s));
                self.more(empty);
                self.tiles.pop();
                for &c in &square {
                    self.taken[c] = false;
                }
            }
            // Or this cell left empty.
            if empty < self.most_empty {
                self.taken[at] = true;
                self.more(empty + 1);
                self.taken[at] = false;
            }
        }
    }
    let cells = (across * down) as usize;
    let most_empty = if fit <= 0.0 { 0 } else { ((((1.0 - (floor - 0.002) / fit) * cells as f32).floor()).max(0.0) as usize).min(cells - n) };
    // Each way through with a share of the time of its own.
    let mut found = Vec::new();
    for even_first in [false, true] {
        let share = (*steps).min(70_000);
        let mut search = Search { across, down, n, most_empty, taken: vec![false; cells], tiles: Vec::new(), found: Vec::new(), steps: share, even_first };
        search.more(0);
        *steps -= share - search.steps;
        found.append(&mut search.found);
    }
    found
}

/// Where each of a mosaic's places is on `display`, for `n` TVs: the outline of the tiling's TVs as big as it goes on it, in its
/// middle, each place a little in from its cells' edges for the seam. The biggest first.
pub fn mosaic(display: Rect, n: usize) -> Vec<Rect> {
    let t = tiling(n, display.w / display.h.max(1.0));
    let (left, top) = t.tiles.iter().fold((f32::MAX, f32::MAX), |(l, tp), &(x, y, _)| (l.min(x), tp.min(y)));
    let (across, down) = outline(&t);
    let r = across * WIDE / down;
    let (gw, gh) = if r >= display.w / display.h { (display.w, display.w / r) } else { (display.h * r, display.h) };
    let (gx, gy) = (display.x + (display.w - gw) / 2.0, display.y + (display.h - gh) / 2.0);
    let (cw, ch) = (gw / across, gh / down);
    let seam = display.h * SEAM / 2.0;
    // In from its cells' sides by the seam, and as tall as that leaves it at 16:9, in their middle.
    t.tiles
        .iter()
        .map(|&(x, y, s)| {
            let w = s as f32 * cw - 2.0 * seam;
            let h = w / WIDE;
            Rect { x: gx + (x - left) * cw + seam, y: gy + (y - top) * ch + (s as f32 * ch - h) / 2.0, w, h }
        })
        .collect()
}

/// Which of the mosaic's places TV `i` has, with TV `focus` focused: where they're all one size, its own; otherwise the focused
/// one has the biggest, and the first TV, whose that is, has the focused one's, so that only those two move as the focus does.
pub fn slot(places: &[Rect], i: usize, focus: usize) -> usize {
    let one_size = places.windows(2).all(|p| (p[0].w - p[1].w).abs() < 1.0);
    if one_size || focus >= places.len() {
        i
    } else if i == focus {
        0
    } else if i == 0 {
        focus
    } else {
        i
    }
}

/// The TV next to TV `focus` in `view`, the way (`dx`, `dy`) goes (one of them 1 or -1, the other 0), as they're seen: the
/// nearest whose middle's that way, the straighter the nearer; none if there's none.
pub fn toward(view: View, display: Rect, n: usize, focus: usize, (dx, dy): (f32, f32)) -> Option<usize> {
    let f = place(view, display, focus, focus, n);
    (0..n)
        .filter(|&i| i != focus)
        .filter_map(|i| {
            let p = place(view, display, i, focus, n);
            let (vx, vy) = (p.x - f.x, p.y - f.y);
            let along = vx * dx + vy * dy;
            let aside = (vx * dy - vy * dx).abs();
            (along > 1.0).then_some((i, along + aside * 2.0))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|b| b.0)
}

/// Which TV each of the other displays shows, as how far along from the focused one: the displays to the right of the taskbar's
/// the next ones, the nearest first (1, 2, ...), and those to the left the ones before (-1, -2, ...). One above or below goes with
/// the right, as it's nearer.
pub fn sides(main: Rect, others: &[Rect]) -> Vec<i32> {
    let (mx, _) = main.middle();
    let by_distance = |right: bool| {
        let mut o: Vec<usize> = (0..others.len()).filter(|&i| (others[i].middle().0 >= mx) == right).collect();
        o.sort_by(|&a, &b| (others[a].middle().0 - mx).abs().total_cmp(&(others[b].middle().0 - mx).abs()));
        o
    };
    let mut sides = vec![0; others.len()];
    for (k, i) in by_distance(true).into_iter().enumerate() {
        sides[i] = k as i32 + 1;
    }
    for (k, i) in by_distance(false).into_iter().enumerate() {
        sides[i] = -(k as i32 + 1);
    }
    sides
}

/// Where the picture goes on another display: 16:9, as big as fits with a margin about it, in the middle.
pub fn wall_picture(at: Rect) -> Rect {
    let w = (at.w * 0.9).min(at.h * 0.9 * 16.0 / 9.0);
    let h = w * 9.0 / 16.0;
    Rect { x: at.x + (at.w - w) / 2.0, y: at.y + (at.h - h) / 2.0, w, h }
}

/// How far in front of the screen the eye is, for the perspective everything's seen in: as far for a TV's size on any display,
/// so that the row looks the same on all of them.
pub fn eye(display: Rect) -> f32 {
    size(display).0 * 2.5
}

/// Where TV `i` is seen in `view` on `display`, turned and in perspective: (left, top, right, bottom), about its corners.
pub fn seen_box(view: View, display: Rect, i: usize, focus: usize, n: usize) -> (f32, f32, f32, f32) {
    let (w, h) = size(display);
    let p = place(view, display, i, focus, n);
    let (fx, fy) = focus_middle(display);
    let e = eye(display);
    let (cos, sin) = (p.turn.to_radians().cos(), p.turn.to_radians().sin());
    let (half_w, half_h) = (w * p.scale / 2.0, h * p.scale / 2.0);
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (lx, ly) in [(-half_w, -half_h), (half_w, -half_h), (-half_w, half_h), (half_w, half_h)] {
        // Turned about its upright: its right edge comes forward as it turns to the left.
        let (x, z, y) = (p.x + lx * cos, p.z - lx * sin, p.y + ly);
        let k = 1.0 / (1.0 - z / e);
        let (sx, sy) = (fx + (x - fx) * k, fy + (y - fy) * k);
        b = (b.0.min(sx), b.1.min(sy), b.2.max(sx), b.3.max(sy));
    }
    b
}

/// Which TV is at `at` on `display`, in `view`: the one drawn over the rest there, if any is.
pub fn hit(view: View, display: Rect, n: usize, focus: usize, (x, y): (f32, f32)) -> Option<usize> {
    let inside = |(l, t, r, b): (f32, f32, f32, f32)| (l..=r).contains(&x) && (t..=b).contains(&y);
    match view {
        View::Full => inside((display.x, display.y, display.x + display.w, display.y + display.h)).then_some(focus.min(n.saturating_sub(1))).filter(|_| n > 0),
        _ => order(view, display, n, focus).into_iter().rev().filter(|&i| place(view, display, i, focus, n).shown > 0.0).find(|&i| inside(seen_box(view, display, i, focus, n))),
    }
}

/// The order the TVs are drawn in, in `view`: the furthest back first, and of two as far back the one further from the focus, so
/// that the focused one's last, over the rest. The compositor draws a container's visuals in their order, never by how far away
/// each is.
pub fn order(view: View, display: Rect, n: usize, focus: usize) -> Vec<usize> {
    let z: Vec<f32> = (0..n).map(|i| place(view, display, i, focus, n).z).collect();
    let mut o: Vec<usize> = (0..n).collect();
    o.sort_by(|&a, &b| z[a].total_cmp(&z[b]).then(b.abs_diff(focus).cmp(&a.abs_diff(focus))).then((b < focus).cmp(&(a < focus))));
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Rect = Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 };

    #[test]
    fn the_focused_tv_is_big_in_the_middle_and_the_rest_go_back_either_side() {
        let n = 7;
        let mid = place(View::Row, HD, 3, 3, n);
        assert_eq!((mid.x, mid.scale, mid.turn, mid.dim), (960.0, 1.0, 0.0, 0.0));
        let (w, h) = size(HD);
        assert!((w / h - 16.0 / 9.0).abs() < 1e-4 && w <= 1920.0 * 0.44 + 0.01 && h <= 1080.0 * 0.5 + 0.01);
        for i in [0, 1, 2, 4, 5, 6] {
            let p = place(View::Row, HD, i, 3, n);
            let near = place(View::Row, HD, if i < 3 { i + 1 } else { i - 1 }, 3, n);
            // Further off: further out, further back, darker, and turned towards the middle.
            assert!((p.x - 960.0).abs() > (near.x - 960.0).abs() || near.x == 960.0, "{i}");
            assert!(p.z < near.z && p.z < 0.0, "{i}");
            assert!(p.dim > near.dim, "{i}");
            assert_eq!(p.turn.signum(), if i < 3 { 1.0 } else { -1.0 }, "{i}");
        }
    }

    /// Where the inner and outer edges of TV `i` are seen across `d`, turned (its outer edge towards whoever's watching) and in
    /// perspective.
    fn edges(d: Rect, i: usize, focus: usize, n: usize) -> (f32, f32) {
        let (left, _, right, _) = seen_box(View::Row, d, i, focus, n);
        if i < focus { (right, left) } else { (left, right) }
    }

    #[test]
    fn a_click_finds_the_tv_it_lands_on() {
        let (cx, cy) = focus_middle(HD);
        assert_eq!(hit(View::Row, HD, 5, 2, (cx, cy)), Some(2));
        let (l, t, r, b) = seen_box(View::Row, HD, 3, 2, 5);
        assert_eq!(hit(View::Row, HD, 5, 2, ((l + r) / 2.0, (t + b) / 2.0)), Some(3));
        let (l, t, r, b) = seen_box(View::Row, HD, 1, 2, 5);
        assert_eq!(hit(View::Row, HD, 5, 2, ((l + r) / 2.0, (t + b) / 2.0)), Some(1));
        assert_eq!(hit(View::Row, HD, 5, 2, (cx, 1070.0)), None);
        assert_eq!(hit(View::Full, HD, 5, 2, (5.0, 5.0)), Some(2));
        // In the grid, every TV where it's seen; and the gaps between them none.
        for i in 0..5 {
            let p = place(View::Grid, HD, i, 2, 5);
            assert_eq!(hit(View::Grid, HD, 5, 2, (p.x, p.y)), Some(i), "{i}");
        }
        let (a, b) = (place(View::Grid, HD, 0, 2, 5), place(View::Grid, HD, 1, 2, 5));
        assert_eq!(hit(View::Grid, HD, 5, 2, ((a.x + b.x) / 2.0, a.y)), None);
        // Floating, the focused one, and one waiting in the void.
        assert_eq!(hit(View::Float, HD, 5, 2, focus_middle(HD)), Some(2));
        let (l, t, r, b) = seen_box(View::Float, HD, 0, 2, 5);
        assert_eq!(hit(View::Float, HD, 5, 2, ((l + r) / 2.0, (t + b) / 2.0)), Some(0));
    }

    /// Whether two boxes overlap, by more than `by` pixels each way.
    fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), by: f32) -> bool {
        a.0 + by < b.2 && b.0 + by < a.2 && a.1 + by < b.3 && b.1 + by < a.3
    }

    const DISPLAYS: [Rect; 4] = [HD, Rect { x: 0.0, y: 0.0, w: 1280.0, h: 720.0 }, Rect { x: 0.0, y: 0.0, w: 3440.0, h: 1440.0 }, Rect { x: 2560.0, y: 0.0, w: 1080.0, h: 1920.0 }];

    #[test]
    fn the_grid_has_every_tv_on_the_display_none_over_another_and_room_for_the_name_under_it() {
        for d in DISPLAYS {
            for n in (1..=13).chain([20, 27, 33]) {
                let focus = n / 2;
                let boxes: Vec<_> = (0..n).map(|i| seen_box(View::Grid, d, i, focus, n)).collect();
                for (i, b) in boxes.iter().enumerate() {
                    assert!(b.0 >= d.x && b.2 <= d.x + d.w && b.1 >= d.y && b.3 <= d.y + d.h, "{d:?} {n} {i}: {b:?}");
                    assert!(b.3 < label_top(View::Grid, d, n), "{d:?} {n} {i}: the name goes under them");
                    for (j, c) in boxes.iter().enumerate().skip(i + 1) {
                        assert!(!overlap(*b, *c, 0.0), "{d:?} {n}: {i} and {j}");
                    }
                }
                assert!(label_top(View::Grid, d, n) < d.y + d.h * 0.92, "{d:?} {n}");
                // None's dimmed: the focused one has the glow about it, right at its edge.
                assert!((0..n).all(|i| place(View::Grid, d, i, focus, n).dim == 0.0));
                let (r, b) = (ringed(View::Grid, d, focus, n).unwrap(), boxes[focus]);
                assert!((r.x - b.0).abs() < 0.1 && (r.y - b.1).abs() < 0.1 && (r.x + r.w - b.2).abs() < 0.1 && (r.y + r.h - b.3).abs() < 0.1, "{d:?} {n}: {r:?} {b:?}");
                // All the same size, but the focused one, which is a little bigger; and big enough to watch.
                let (_, _, wide) = grid(d, n);
                assert!(wide >= d.w.min(d.h * 16.0 / 9.0) * if n > 20 { 0.11 } else { 0.15 }, "{d:?} {n}: {wide}");
            }
        }
        assert_eq!((grid(HD, 4).0, grid(HD, 4).1), (2, 2));
        assert_eq!((grid(HD, 5).0, grid(HD, 5).1), (3, 2));
        assert_eq!((grid(HD, 9).0, grid(HD, 9).1), (3, 3));
    }

    #[test]
    fn floating_every_tv_has_a_place_of_its_own_on_the_display_and_the_focused_one_is_in_front() {
        for d in DISPLAYS {
            for n in (1..=13).chain([20, 27, 33]) {
                for focus in [0, n / 2, n - 1] {
                    let f = seen_box(View::Float, d, focus, focus, n);
                    let (fx, fy) = ((f.0 + f.2) / 2.0, (f.1 + f.3) / 2.0);
                    let mut middles = Vec::new();
                    for i in (0..n).filter(|i| *i != focus) {
                        let b = seen_box(View::Float, d, i, focus, n);
                        let slack = d.w * 0.01;
                        assert!(b.0 >= d.x - slack && b.2 <= d.x + d.w + slack && b.1 >= d.y - slack && b.3 <= d.y + d.h + slack, "{d:?} {n} {focus} {i}: {b:?}");
                        let (mx, my) = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
                        // Never hidden behind the focused one: its middle shows.
                        assert!(!((f.0..=f.2).contains(&mx) && (f.1..=f.3).contains(&my)), "{d:?} {n} {focus} {i}");
                        assert!(place(View::Float, d, i, focus, n).z < 0.0);
                        middles.push((mx, my));
                    }
                    for (a, (ax, ay)) in middles.iter().enumerate() {
                        for (bx, by) in middles.iter().skip(a + 1) {
                            assert!((ax - bx).hypot(ay - by) > d.w.min(d.h) * 0.03, "{d:?} {n} {focus}: two in one place");
                        }
                    }
                    // The one in front is drawn last.
                    assert_eq!(order(View::Float, d, n, focus).last(), Some(&focus));
                    let _ = (fx, fy);
                }
            }
        }
        // Each keeps its place whichever has the focus.
        assert_eq!(place(View::Float, HD, 3, 0, 6), place(View::Float, HD, 3, 5, 6));
    }

    #[test]
    fn the_other_displays_show_the_tvs_beside_the_focused_one_as_they_stand_beside_the_taskbar_s() {
        let left = Rect { x: -1920.0, y: 0.0, w: 1920.0, h: 1080.0 };
        let right = Rect { x: 1920.0, y: 0.0, w: 2560.0, h: 1440.0 };
        let further = Rect { x: 4480.0, y: 0.0, w: 1920.0, h: 1080.0 };
        let above = Rect { x: 0.0, y: -1080.0, w: 1920.0, h: 1080.0 };
        assert_eq!(sides(HD, &[further, left, right]), vec![2, -1, 1]);
        assert_eq!(sides(HD, &[above]), vec![1]);
        assert!(sides(HD, &[]).is_empty());
        let p = wall_picture(right);
        assert!((p.w / p.h - 16.0 / 9.0).abs() < 1e-3 && p.x > right.x && p.x + p.w < right.x + right.w && p.y > right.y && p.y + p.h < right.y + right.h);
        // A tall one, across its width.
        let tall = wall_picture(Rect { x: 0.0, y: 0.0, w: 1080.0, h: 1920.0 });
        assert!((tall.w - 972.0).abs() < 0.5 && (tall.y + tall.h / 2.0 - 960.0).abs() < 0.5);
    }

    #[test]
    fn a_mosaic_covers_as_much_of_the_display_as_its_tvs_can_none_over_another() {
        let tall = Rect { x: 0.0, y: 0.0, w: 1080.0, h: 1920.0 };
        let sixteen_ten = Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1200.0 };
        let ultra = Rect { x: 0.0, y: 0.0, w: 3440.0, h: 1440.0 };
        for d in [HD, sixteen_ten, ultra, tall] {
            for n in 1..=34 {
                let started = std::time::Instant::now();
                let places = mosaic(d, n);
                let took = started.elapsed();
                assert_eq!(places.len(), n, "{d:?} {n}");
                assert!(took.as_millis() < 400, "{d:?} {n}: {took:?}");
                for (i, a) in places.iter().enumerate() {
                    assert!(a.x >= d.x - 0.5 && a.y >= d.y - 0.5 && a.x + a.w <= d.x + d.w + 0.5 && a.y + a.h <= d.y + d.h + 0.5, "{d:?} {n} {i}: on the display");
                    assert!((a.w / a.h - 16.0 / 9.0).abs() < 0.02, "{d:?} {n} {i}: 16:9");
                    for b in &places[i + 1..] {
                        assert!(a.x + a.w <= b.x + 0.5 || b.x + b.w <= a.x + 0.5 || a.y + a.h <= b.y + 0.5 || b.y + b.h <= a.y + 0.5, "{d:?} {n}: over one another");
                    }
                }
                // The biggest first.
                assert!(places.windows(2).all(|p| p[0].w >= p[1].w - 0.5), "{d:?} {n}");
                let covered: f32 = places.iter().map(|r| r.w * r.h).sum::<f32>() / (d.w * d.h);
                // On a 16:9 display, all of it, but for the counts no square can be cut into: two and three as asked, five with
                // one place empty.
                if d == HD {
                    // Less the seams between them; past sixteen, more than there are sets for, near enough.
                    let least = match n {
                        2 => 0.48,
                        3 => 0.72,
                        5 => 0.86,
                        17.. => 0.92,
                        _ => 0.96,
                    };
                    assert!(covered > least, "{n}: {covered}");
                }
            }
        }
        // Two from corner to corner, three as two over one; on a very wide display, two side by side.
        assert_eq!(tiling(2, 16.0 / 9.0).tiles, vec![(0.0, 0.0, 1), (1.0, 1.0, 1)]);
        assert_eq!(tiling(3, 16.0 / 9.0).tiles, vec![(0.0, 0.0, 1), (1.0, 0.0, 1), (0.5, 1.0, 1)]);
        let (across, down) = outline(&tiling(2, 3440.0 / 1440.0));
        assert_eq!(across / down, 2.0);
        // One, whatever grid it was found on, in the middle.
        for d in [HD, sixteen_ten, ultra, tall] {
            let one = mosaic(d, 1)[0];
            assert!((one.middle().0 - d.middle().0).abs() < 0.5 && (one.middle().1 - d.middle().1).abs() < 0.5, "{d:?} {one:?}");
        }
        assert_eq!(tiling(4, 16.0 / 9.0).tiles.len(), 4);
        let one = mosaic(HD, 1)[0];
        assert!(one.w > 1910.0 && one.h > 1074.0 && (one.middle().0 - 960.0).abs() < 0.5 && (one.middle().1 - 540.0).abs() < 0.5, "{one:?}");
        assert_eq!(tiling(2, 1920.0 / 1200.0).tiles, vec![(0.0, 0.0, 1), (1.0, 1.0, 1)], "16:10 is near enough 16:9");
    }

    #[test]
    fn in_a_mosaic_of_sizes_the_focused_tv_has_the_biggest_place_and_only_two_move_with_the_focus() {
        let n = 8;
        let places = mosaic(HD, n);
        assert!(places[0].w > places[1].w * 1.5);
        for focus in 0..n {
            let mine = place(View::Mosaic, HD, focus, focus, n).scale;
            assert!((0..n).filter(|&i| i != focus).all(|i| place(View::Mosaic, HD, i, focus, n).scale < mine), "{focus}");
        }
        let moved = (0..n).filter(|&i| place(View::Mosaic, HD, i, 3, n) != place(View::Mosaic, HD, i, 4, n)).count();
        assert_eq!(moved, 3, "the one leaving the biggest place, the one coming to it, and the first, which fills in");
        // None's dimmed, the focused one or the rest.
        assert!((0..n).all(|i| place(View::Mosaic, HD, i, 2, n).dim == 0.0));
        // All one size: none moves.
        let four: Vec<_> = (0..4).map(|i| (place(View::Mosaic, HD, i, 0, 4).x, place(View::Mosaic, HD, i, 0, 4).y)).collect();
        assert_eq!(four, (0..4).map(|i| (place(View::Mosaic, HD, i, 3, 4).x, place(View::Mosaic, HD, i, 3, 4).y)).collect::<Vec<_>>());
        // Down from the top left of four: the one under it.
        assert_eq!(toward(View::Mosaic, HD, 4, 0, (0.0, 1.0)), Some(2));
        assert_eq!(toward(View::Mosaic, HD, 4, 0, (0.0, -1.0)), None);
        assert_eq!(toward(View::Mosaic, HD, 4, 0, (1.0, 0.0)), Some(1));
        // A click lands on the one it's on.
        for i in 0..n {
            let p = place(View::Mosaic, HD, i, 2, n);
            assert_eq!(hit(View::Mosaic, HD, n, 2, (p.x, p.y)), Some(i), "{i}");
        }
    }

    #[test]
    fn with_no_tvs_there_is_nothing_to_find_and_nothing_goes_wrong() {
        for view in [View::Row, View::Grid, View::Mosaic, View::Float, View::Full] {
            assert_eq!(hit(view, HD, 0, 0, HD.middle()), None, "{view:?}");
            assert!(order(view, HD, 0, 0).is_empty());
            assert_eq!(toward(view, HD, 0, 0, (1.0, 0.0)), None);
            let _ = label_top(view, HD, 0);
        }
        assert_eq!(grid(HD, 0).0, 1);
    }

    #[test]
    fn tab_goes_through_the_views_and_round() {
        assert_eq!(View::Row.next(1), View::Grid);
        assert_eq!(View::Float.next(1), View::Row);
        assert_eq!(View::Row.next(-1), View::Float);
        assert_eq!(View::of_key("grid"), Some(View::Grid));
        assert_eq!(View::of_key("full"), None);
    }

    #[test]
    fn the_first_either_side_never_covers_the_focused_one_and_the_row_stays_on_the_display() {
        for d in [HD, Rect { x: 0.0, y: 0.0, w: 1280.0, h: 720.0 }, Rect { x: 0.0, y: 0.0, w: 3440.0, h: 1440.0 }, Rect { x: 0.0, y: 0.0, w: 1080.0, h: 1920.0 }] {
            let (w, _) = size(d);
            let (cx, _) = focus_middle(d);
            let (inner, outer) = edges(d, 4, 3, 7);
            assert!(inner > cx + w / 2.0 + w * 0.02, "{d:?}: {inner} against {}", cx + w / 2.0);
            assert!(outer < d.x + d.w, "{d:?}: {outer}");
            let (inner, outer) = edges(d, 2, 3, 7);
            assert!(inner < cx - w / 2.0 - w * 0.02 && outer > d.x, "{d:?}: {inner} {outer}");
            // The second either side shows past the first, but not by much.
            let (_, second) = edges(d, 5, 3, 7);
            let (_, first) = edges(d, 4, 3, 7);
            assert!(second > first && second - first < w * 0.25, "{d:?}: {first} {second}");
        }
    }

    #[test]
    fn the_focused_tv_is_drawn_last_and_the_furthest_first() {
        assert_eq!(order(View::Row, HD, 5, 2), vec![0, 4, 1, 3, 2]);
        assert_eq!(order(View::Row, HD, 4, 0), vec![3, 2, 1, 0]);
        assert_eq!(order(View::Row, HD, 1, 0), vec![0]);
        assert_eq!(order(View::Grid, HD, 4, 1).last(), Some(&1));
    }

    #[test]
    fn full_screen_covers_the_display_and_the_rest_go() {
        let (w, h) = size(HD);
        let p = place(View::Full, HD, 2, 2, 4);
        assert!(w * p.scale >= 1920.0 - 0.5 && h * p.scale >= 1080.0 - 0.5);
        assert_eq!((p.x, p.y), (960.0, 540.0));
        for i in [0, 1, 3] {
            assert_eq!(place(View::Full, HD, i, 2, 4).shown, 0.0);
        }
    }

    #[test]
    fn a_tall_display_keeps_the_focused_tv_on_it() {
        let tall = Rect { x: 1920.0, y: 0.0, w: 1080.0, h: 1920.0 };
        let (w, h) = size(tall);
        assert!(w <= 1080.0 && h <= 1920.0);
        let p = place(View::Row, tall, 0, 0, 1);
        assert_eq!(p.x, 1920.0 + 540.0);
    }
}
