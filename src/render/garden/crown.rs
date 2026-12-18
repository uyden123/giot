//! Giant crowns (docs/arch/architecture.md § Garden: size, species and play): each tree-like kind grows its own silhouette out of a few large lit leaf
//! masses, and the plant's seed leans, mirrors and reshapes it, so no two giants of one kind stand alike.

use super::*;
use crate::render::kit;

/// The silhouette a tree-like giant grows into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Crown {
    /// Apple: a broad round dome.
    Dome,
    /// Orange: a tall dense oval.
    Oval,
    /// Mango: a wide flat umbrella on a bare trunk, fruit on long stalks.
    Umbrella,
    /// Peach blossom: a gnarled open frame carrying clouds of flowers.
    Blossom,
    /// Bonsai pine: flat needle pads stacked on a twisting trunk.
    Tiers,
    /// Money tree: a braided trunk under a round umbrella of broad leaves.
    Braid,
    /// Rose: canes arching out from the base like a fountain.
    Fountain,
    /// Tomato: a vine climbing between two stakes, trusses of fruit on it.
    Staked,
    /// Chili: stems fanning from the base to a wide flat top.
    Vase,
    /// Watermelon: a vine on three poles tied at the top, melons in slings.
    Teepee,
    /// Strawberry: rings of leaves stacked into a tower, berries spilling over every rim.
    Tower,
    /// Grape vine: a pergola with the vine along its beam and bunches hanging under it.
    Pergola,
    /// Pineapple: a rosette of sword leaves around a tall fruiting stalk.
    Rosette,
    /// Four-leaf clover: a mound of clover on long stems with pompom flowers.
    Meadow,
}

/// A leaf mass: a body and three lobes, in units of the mass's half size.
const LOBES: [(f32, f32, f32, f32); 4] = [(0.0, 0.08, 0.9, 0.85), (-0.42, -0.28, 0.55, 0.55), (0.4, -0.3, 0.55, 0.52), (0.05, -0.5, 0.5, 0.45)];
/// A flat mass: bonsai pads, strawberry rings.
const PAD: [(f32, f32, f32, f32); 4] = [(0.0, 0.0, 0.92, 0.8), (-0.55, 0.12, 0.45, 0.7), (0.55, 0.1, 0.45, 0.7), (-0.1, -0.35, 0.5, 0.6)];

/// Mass layouts as (x, y, half x, half y) in units of the crown box; each stays inside it.
type Table = [(f32, f32, f32, f32)];
const DOME: [(f32, f32, f32, f32); 7] = [(0.0, 0.2, 0.5, 0.5), (0.0, -0.45, 0.46, 0.5), (-0.5, -0.1, 0.44, 0.48), (0.5, -0.15, 0.44, 0.48), (-0.58, 0.45, 0.36, 0.42), (0.58, 0.48, 0.36, 0.42), (0.0, 0.62, 0.4, 0.34)];
const OVAL: [(f32, f32, f32, f32); 7] = [(0.0, 0.3, 0.55, 0.4), (0.0, -0.3, 0.55, 0.42), (-0.42, 0.0, 0.5, 0.36), (0.44, 0.05, 0.5, 0.36), (-0.35, 0.6, 0.48, 0.34), (0.38, 0.58, 0.48, 0.34), (0.0, -0.68, 0.45, 0.28)];
const UMBRELLA: [(f32, f32, f32, f32); 7] = [(0.0, 0.05, 0.38, 0.7), (-0.45, 0.2, 0.36, 0.62), (0.45, 0.18, 0.36, 0.62), (-0.74, 0.42, 0.22, 0.5), (0.74, 0.4, 0.22, 0.5), (-0.2, -0.38, 0.32, 0.55), (0.24, -0.4, 0.3, 0.52)];
const BLOSSOM: [(f32, f32, f32, f32); 7] = [(-0.15, 0.25, 0.36, 0.36), (0.55, 0.0, 0.32, 0.34), (-0.6, -0.1, 0.32, 0.34), (0.15, -0.5, 0.34, 0.34), (-0.4, -0.6, 0.28, 0.3), (0.62, 0.55, 0.3, 0.3), (-0.65, 0.58, 0.28, 0.3)];
const BRAID: [(f32, f32, f32, f32); 6] = [(0.0, 0.15, 0.5, 0.55), (-0.5, 0.25, 0.42, 0.48), (0.5, 0.22, 0.42, 0.48), (0.0, -0.45, 0.48, 0.48), (-0.48, -0.3, 0.4, 0.42), (0.5, -0.32, 0.4, 0.42)];

/// How a crown's leaves, flowers and fruit look: leaf length and width as fractions of a mass, the longest leaf in px, fruit per mass,
/// the stalk fruit hangs from as a share of the mass height, flowers per mass and their size.
#[derive(Clone, Copy)]
struct Habit {
    len: f32,
    wid: f32,
    max: f32,
    fruit: usize,
    string: f32,
    flowers: usize,
    bloom: f32,
}

fn habit(crown: Crown) -> Habit {
    let h = |len, wid, max, fruit, string, flowers, bloom| Habit { len, wid, max, fruit, string, flowers, bloom };
    match crown {
        Crown::Dome => h(0.3, 0.62, 22.0, 2, 0.12, 1, 1.0),
        Crown::Oval => h(0.3, 0.66, 20.0, 2, 0.0, 1, 1.0),
        Crown::Umbrella => h(0.6, 0.3, 28.0, 1, 0.9, 1, 1.0),
        Crown::Blossom => h(0.26, 0.95, 14.0, 1, 0.1, 4, 1.1),
        Crown::Tiers => h(0.75, 0.2, 13.0, 1, 0.25, 0, 1.0),
        Crown::Braid => h(0.26, 0.95, 20.0, 1, 0.5, 0, 1.0),
        Crown::Fountain => h(0.32, 0.62, 16.0, 0, 0.0, 2, 1.6),
        Crown::Staked => h(0.32, 0.55, 18.0, 0, 0.0, 1, 0.8),
        Crown::Vase => h(0.36, 0.36, 18.0, 2, 0.0, 1, 0.9),
        Crown::Teepee => h(0.3, 0.85, 20.0, 0, 0.0, 1, 1.0),
        Crown::Tower => h(0.3, 0.8, 16.0, 0, 0.0, 1, 0.9),
        Crown::Pergola => h(0.32, 0.85, 22.0, 0, 0.0, 0, 1.0),
        Crown::Rosette | Crown::Meadow => h(0.3, 0.85, 16.0, 0, 0.0, 0, 1.0),
    }
}

/// One leaf mass: center, half size, how far it has grown in (0..1), a salt for its leaves and whether it is a flat pad.
#[derive(Clone, Copy)]
struct Mass {
    c: (f32, f32),
    half: (f32, f32),
    g: f32,
    salt: usize,
    flat: bool,
}

/// A woody part: its curve, its width and how far along it has grown (0..1).
#[derive(Clone, Copy)]
struct Wood {
    c: Curve,
    w: f32,
    g: f32,
}

/// Fruit that hangs on its own rather than on a mass: `count` fruit `drop` below `at` (above it when `up`), `size` × the giant's fruit.
#[derive(Clone, Copy)]
struct Hang {
    at: (f32, f32),
    drop: f32,
    count: usize,
    size: f32,
    sling: bool,
    up: bool,
}

/// Everything a crown is built from, back to front.
struct Frame {
    poles: Vec<Wood>,
    wood: Vec<Wood>,
    masses: Vec<Mass>,
    hangs: Vec<Hang>,
    /// Flowers at cane tips: where and how far grown.
    tips: Vec<((f32, f32), f32)>,
    /// The crown's middle and reach, so its masses are lit as one volume.
    center: (f32, f32),
    extent: f32,
}

/// Where a crown stands: its top (`cx`, `cy`), trunk height `t`, half reach `r`, the seed's mirror and lean, the trunk width and the seed.
#[derive(Clone, Copy)]
struct Site {
    cx: f32,
    cy: f32,
    t: f32,
    r: f32,
    flip: f32,
    lean: f32,
    lw: f32,
    seed: u32,
}

impl Site {
    fn new(gi: &Giant, gr: &Grow) -> Site {
        let (cx, cy) = gi.crown(gr);
        let flip = if hash01(960, gr.seed) < 0.5 { -1.0 } else { 1.0 };
        Site { cx, cy, t: (SOIL.1 - cy).max(1.0), r: gi.reach(), flip, lean: gi.lean(gr), lw: (4.0 + 3.6 * gi.p).min(26.0), seed: gr.seed }
    }

    /// Where a pole's foot stands: on the ground, its round end kept above the layer's bottom edge.
    fn ground(&self) -> f32 {
        -(self.lw * 0.25 + 2.0)
    }

    /// A pole's foot: on the ground beside the pot, never in front of it.
    fn foot(&self, share: f32) -> f32 {
        (self.r * share).max(52.0)
    }
}

/// Mass `i` of `n` grows in after the ones before it; all are full well before the last stage.
fn grown(gi: &Giant, i: usize, n: usize) -> f32 {
    smooth(clamp01(gi.p * 1.5 + 0.6 - i as f32 * 5.0 / n.max(1) as f32))
}

/// Keeps a mass inside the giant's reach.
fn fit(m: Mass, r: f32) -> Mass {
    let lim = (r - m.half.0).max(0.0);
    Mass { c: (m.c.0.clamp(-lim, lim), m.c.1), ..m }
}

fn seeded(gr: &Grow, k: usize) -> f32 {
    hash01(k + 900, gr.seed)
}

/// The crown box: top at the crown point, `bare` of the trunk below it, `wf` of the reach wide at most, `aspect` = half width / half height.
fn crown_box(s: &Site, bare: f32, wf: f32, aspect: f32) -> ((f32, f32), (f32, f32)) {
    let hy = s.t * (1.0 - bare) * 0.5;
    let hx = (s.r * wf - s.lean.abs()).max(4.0).min(hy * aspect);
    ((s.cx, s.cy + hy), (hx, hy))
}

/// Masses from `table` inside the crown box; the seed nudges and resizes each one.
fn place(gi: &Giant, gr: &Grow, s: &Site, c: (f32, f32), half: (f32, f32), table: &Table) -> Vec<Mass> {
    let n = table.len();
    table
        .iter()
        .enumerate()
        .map(|(i, &(u, v, su, sv))| {
            let j = |k: usize| seeded(gr, i * 7 + k + 30) * 2.0 - 1.0;
            let kept = i < 2 || seeded(gr, i + 40) > 0.2;
            let g = if kept { grown(gi, i, n) } else { 0.0 };
            let m = Mass {
                c: (c.0 + (u + 0.12 * j(0)) * s.flip * half.0, c.1 + (v + 0.1 * j(1)) * half.1),
                half: (su * half.0 * (1.0 + 0.16 * j(2)) * g, sv * half.1 * (1.0 + 0.16 * j(3)) * g),
                g,
                salt: 800 + i,
                flat: false,
            };
            fit(m, s.r)
        })
        .collect()
}

fn frame(gi: &Giant, gr: &Grow, crown: Crown) -> Frame {
    let s = Site::new(gi, gr);
    match crown {
        Crown::Dome => tabled(gi, gr, &s, (0.4, 0.92, 1.5), &DOME, false),
        Crown::Oval => tabled(gi, gr, &s, (0.3, 0.7, 0.62), &OVAL, false),
        Crown::Umbrella => tabled(gi, gr, &s, (0.6, 0.95, 2.6), &UMBRELLA, false),
        Crown::Blossom => tabled(gi, gr, &s, (0.42, 0.92, 1.3), &BLOSSOM, true),
        Crown::Braid => tabled(gi, gr, &s, (0.48, 0.9, 1.5), &BRAID, false),
        Crown::Tiers => tiers(gi, gr, &s),
        Crown::Fountain => fountain(gi, gr, &s),
        Crown::Staked => staked(gi, gr, &s),
        Crown::Vase => vase(gi, gr, &s),
        Crown::Teepee => teepee(gi, &s),
        Crown::Tower => tower(gi, gr, &s),
        Crown::Pergola => pergola(gi, gr, &s),
        Crown::Rosette => rosette(gi, gr, &s),
        Crown::Meadow => meadow(gi, &s),
    }
}

fn empty(center: (f32, f32), extent: f32) -> Frame {
    Frame { poles: Vec::new(), wood: Vec::new(), masses: Vec::new(), hangs: Vec::new(), tips: Vec::new(), center, extent }
}

/// A trunk into a crown of tabled masses with a scaffold branch to each; `gnarled` kinks the branches and adds side twigs.
fn tabled(gi: &Giant, gr: &Grow, s: &Site, shape: (f32, f32, f32), table: &Table, gnarled: bool) -> Frame {
    let bare = (shape.0 + 0.12 * (seeded(gr, 20) - 0.5)).clamp(0.2, 0.7);
    let (c, half) = crown_box(s, bare, shape.1, shape.2 * (0.8 + 0.4 * seeded(gr, 21)));
    let mut f = empty(c, half.0.max(half.1));
    f.masses = place(gi, gr, s, c, half, table);
    let fork = (s.cx * 0.8, c.1 + half.1 * 0.55);
    let bow = s.flip * s.r * if gnarled { 0.3 } else { 0.05 };
    f.wood.push(Wood { c: Curve { a: SOIL, c: (bow + s.cx * 0.2, (SOIL.1 + fork.1) * 0.5), b: fork }, w: s.lw, g: 1.0 });
    for (i, m) in f.masses.iter().enumerate().filter(|(_, m)| m.g > 0.0) {
        let to = (fork.0 + (m.c.0 - fork.0) * 0.82, fork.1 + (m.c.1 - fork.1) * 0.82);
        let (dx, dy) = (to.0 - fork.0, to.1 - fork.1);
        let bend = if gnarled { (0.15, 0.75) } else { (0.6, 0.3) };
        let branch = Curve { a: fork, c: (fork.0 + dx * bend.0, fork.1 + dy * bend.1), b: to };
        f.wood.push(Wood { c: branch, w: (s.lw * 0.42).max(1.6), g: m.g });
        if gnarled && i > 0 {
            let side = if m.c.0 >= fork.0 { 1.0 } else { -1.0 };
            let from = branch.at(0.6);
            let end = (m.c.0 + side * m.half.0 * 0.55, m.c.1 - m.half.1 * 0.45);
            f.wood.push(Wood { c: Curve { a: from, c: ((from.0 + end.0) * 0.5, from.1), b: end }, w: (s.lw * 0.22).max(1.2), g: m.g });
        }
    }
    f
}

/// Flat needle pads stacked on an S-shaped trunk, alternating sides, the last one on top.
fn tiers(gi: &Giant, gr: &Grow, s: &Site) -> Frame {
    const LEVELS: [f32; 5] = [0.34, 0.5, 0.64, 0.8, 1.0];
    let pad_hy = (s.t * 0.055).max(4.0);
    let twist = 0.6 + 0.8 * seeded(gr, 55);
    let lower = Curve { a: SOIL, c: (s.flip * s.r * 0.38 * twist, SOIL.1 - s.t * 0.22), b: (s.flip * s.r * 0.12 * twist, SOIL.1 - s.t * 0.5) };
    let upper = Curve { a: lower.b, c: (-s.flip * s.r * 0.28 * twist, SOIL.1 - s.t * 0.72), b: (s.cx, s.cy + pad_hy * 1.2) };
    let skip = if seeded(gr, 56) < 0.4 { 1 + (seeded(gr, 57) * 1.99) as usize } else { LEVELS.len() };
    let trunk_at = |f: f32| if f <= 0.5 { lower.at(f * 2.0) } else { upper.at((f - 0.5) * 2.0) };
    let mut f = empty((s.cx, SOIL.1 - s.t * 0.6), s.t * 0.45);
    f.wood.push(Wood { c: lower, w: s.lw, g: 1.0 });
    f.wood.push(Wood { c: upper, w: s.lw * 0.75, g: 1.0 });
    for (i, &lv) in LEVELS.iter().enumerate().filter(|(i, _)| *i != skip) {
        let g = grown(gi, i, LEVELS.len());
        let side = if i == LEVELS.len() - 1 {
            0.0
        } else if i % 2 == 0 {
            s.flip
        } else {
            -s.flip
        };
        let at = trunk_at(lv.min(0.98));
        let hx = s.r * (0.46 - 0.2 * lv) * (0.75 + 0.5 * seeded(gr, i + 60));
        let c = (at.0 + side * s.r * (0.5 - 0.3 * lv), at.1 - pad_hy * 0.3);
        let m = fit(Mass { c, half: (hx * g, pad_hy * (1.0 + 0.25 * seeded(gr, i + 70)) * g), g, salt: 820 + i, flat: true }, s.r);
        if side != 0.0 {
            let to = (m.c.0 * 0.85 + at.0 * 0.15, m.c.1 + pad_hy * 0.3);
            f.wood.push(Wood { c: Curve { a: at, c: ((at.0 + to.0) * 0.5, at.1 + pad_hy * 0.6), b: to }, w: s.lw * 0.35, g });
        }
        f.masses.push(m);
    }
    f
}

/// Canes arching out from a low mound, leaf masses along them and a rose at every tip.
fn fountain(gi: &Giant, gr: &Grow, s: &Site) -> Frame {
    const CANES: usize = 7;
    let mut f = empty((s.cx, SOIL.1 - s.t * 0.5), s.t * 0.5);
    let g0 = grown(gi, 0, CANES + 1);
    f.masses.push(fit(Mass { c: (0.0, SOIL.1 - s.t * 0.14), half: (s.r * 0.55 * g0, s.t * 0.12 * g0), g: g0, salt: 840, flat: false }, s.r));
    for i in 0..CANES {
        let u = (i as f32 / (CANES - 1) as f32 * 2.0 - 1.0) * s.flip;
        let g = grown(gi, i + 1, CANES + 1);
        let rise = s.t * (1.0 - 0.32 * u.abs()) * (0.9 + 0.1 * seeded(gr, i + 80));
        let end = (u * s.r * 0.86 + s.lean * (1.0 - u.abs()), SOIL.1 - rise * (0.95 - 0.5 * u.abs()));
        let cane = Curve { a: (u * 5.0, SOIL.1), c: (u * s.r * 0.3 + s.lean * 0.5, SOIL.1 - rise * 1.02), b: end };
        f.wood.push(Wood { c: cane, w: (s.lw * 0.3).max(1.6), g });
        for (k, along) in [0.62f32, 0.9].into_iter().enumerate() {
            let size = (1.0 - 0.3 * k as f32) * g;
            f.masses.push(fit(Mass { c: cane.at(along * g), half: (s.r * 0.16 * size, s.r * 0.13 * size), g, salt: 850 + i * 2 + k, flat: false }, s.r));
        }
        f.tips.push((cane.at(g), g));
    }
    f
}

/// A vine zigzagging up between two stakes, masses on alternate sides and trusses of fruit at every bend.
fn staked(gi: &Giant, gr: &Grow, s: &Site) -> Frame {
    const BENDS: [f32; 4] = [0.26, 0.5, 0.74, 1.0];
    let hx = s.r * 0.72;
    let mut f = empty((s.cx, SOIL.1 - s.t * 0.5), s.t * 0.5);
    let up = smooth(clamp01((gi.p - 0.4) / 1.0));
    let stake = s.foot(0.4);
    for x in [-stake, stake] {
        f.poles.push(Wood { c: Curve { a: (x, s.ground()), c: (x, (s.cy - 4.0) * 0.5), b: (x + s.lean * 0.3, s.cy + 8.0) }, w: (s.lw * 0.32).max(2.0), g: up });
    }
    let mut from = SOIL;
    for (k, &lv) in BENDS.iter().enumerate() {
        let side = if k % 2 == 0 { s.flip } else { -s.flip };
        let to = if k == BENDS.len() - 1 { (s.cx, s.cy) } else { (side * hx * 0.3 + s.lean * lv, SOIL.1 - s.t * lv) };
        let g = grown(gi, k, BENDS.len());
        let seg = Curve { a: from, c: ((from.0 + to.0) * 0.5 - side * hx * 0.2, (from.1 + to.1) * 0.5), b: to };
        f.wood.push(Wood { c: seg, w: (s.lw * 0.5).max(1.8), g });
        let mid = seg.at(0.55);
        f.masses.push(fit(Mass { c: (mid.0 - side * hx * 0.42, mid.1), half: (hx * 0.4 * g, s.t * 0.085 * g), g, salt: 870 + k * 2, flat: false }, s.r));
        f.masses.push(fit(Mass { c: (mid.0 + side * hx * 0.3, mid.1 - s.t * 0.06), half: (hx * 0.3 * g, s.t * 0.07 * g), g, salt: 871 + k * 2, flat: false }, s.r));
        if k < BENDS.len() - 1 {
            f.hangs.push(Hang { at: (to.0 + side * 6.0, to.1), drop: s.t * 0.035 * (0.8 + 0.4 * seeded(gr, k + 90)), count: 3, size: 0.7 * g, sling: false, up: false });
        }
        from = to;
    }
    f
}

/// Stems fanning from the base to a wide flat top of masses.
fn vase(gi: &Giant, gr: &Grow, s: &Site) -> Frame {
    let stems = 5 + (seeded(gr, 107) * 2.99) as usize;
    let dome = seeded(gr, 108) - 0.3;
    let (c, half) = crown_box(s, 0.45, 0.92, 2.0);
    let mut f = empty(c, half.0.max(half.1));
    let top = c.1 - half.1 * 0.45;
    for i in 0..stems {
        let u = i as f32 / (stems - 1) as f32 * 2.0 - 1.0;
        let g = grown(gi, i, stems + 2);
        let end = (c.0 + u * half.0 * 0.68, top - half.1 * 0.3 * (1.0 - u * u) * dome + half.1 * 0.1 * (seeded(gr, i + 100) - 0.5));
        let stem = Curve { a: (u * 4.0, SOIL.1), c: (u * half.0 * 0.15, (SOIL.1 + end.1) * 0.5), b: end };
        f.wood.push(Wood { c: stem, w: (s.lw * 0.32).max(1.6), g });
        f.masses.push(fit(Mass { c: stem.at(g), half: (half.0 * 0.3 * g, half.1 * 0.42 * g), g, salt: 880 + i, flat: false }, s.r));
    }
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let g = grown(gi, stems + k, stems + 2);
        f.masses.push(fit(Mass { c: (c.0 + side * half.0 * 0.3, top + half.1 * 0.7), half: (half.0 * 0.3 * g, half.1 * 0.38 * g), g, salt: 890 + k, flat: false }, s.r));
    }
    f
}

/// Three poles tied at the top, the vine spiralling up them with masses along both front poles and melons in slings.
fn teepee(gi: &Giant, s: &Site) -> Frame {
    let up = smooth(clamp01((gi.p - 0.4) / 1.0));
    let foot = s.foot(0.78);
    let apex = (s.cx, s.cy + 4.0);
    let pole = |x: f32, y: f32| Curve { a: (x, y), c: ((x + apex.0) * 0.5, (y + apex.1) * 0.5), b: apex };
    let (left, right) = (pole(-foot * s.flip, s.ground()), pole(foot * s.flip, s.ground()));
    let mut f = empty((s.cx, SOIL.1 - s.t * 0.5), s.t * 0.5);
    f.poles.push(Wood { c: pole(s.flip * foot * 0.25, -10.0), w: (s.lw * 0.25).max(1.8), g: up });
    f.poles.push(Wood { c: left, w: (s.lw * 0.32).max(2.0), g: up });
    f.poles.push(Wood { c: right, w: (s.lw * 0.32).max(2.0), g: up });
    let mut from = SOIL;
    for (k, along) in [0.3f32, 0.52, 0.74, 1.0].into_iter().enumerate() {
        let to = if k % 2 == 0 { left.at(along) } else { right.at(along) };
        f.wood.push(Wood { c: Curve { a: from, c: ((from.0 + to.0) * 0.5, from.1 - s.t * 0.04), b: to }, w: (s.lw * 0.3).max(1.6), g: grown(gi, k, 4) });
        from = to;
    }
    for (k, along) in [0.28f32, 0.4, 0.5, 0.62, 0.72, 0.86].into_iter().enumerate() {
        let on = if k % 2 == 0 { &left } else { &right };
        let at = on.at(along);
        let g = grown(gi, k, 6) * up;
        let inward = -at.0.signum() * s.r * 0.06;
        let size = (0.8 + 0.4 * hash01(k + 1500, s.seed)) * g;
        f.masses.push(fit(Mass { c: (at.0 + inward, at.1), half: (s.r * 0.3 * (1.0 - 0.35 * along) * size, s.t * 0.085 * size), g, salt: 900 + k, flat: false }, s.r));
    }
    for (on, along) in [(&left, 0.45f32), (&right, 0.6)] {
        f.hangs.push(Hang { at: on.at(along), drop: s.t * 0.05, count: 1, size: 1.25 * up, sling: true, up: false });
    }
    f
}

/// Rings of leaves stacked into a narrowing tower round a pale pole, berries spilling over every rim.
fn tower(gi: &Giant, gr: &Grow, s: &Site) -> Frame {
    const LEVELS: [f32; 5] = [0.2, 0.42, 0.62, 0.8, 0.95];
    let mut f = empty((s.cx, SOIL.1 - s.t * 0.5), s.t * 0.5);
    let skip = if seeded(gr, 105) < 0.5 { 2 } else { LEVELS.len() };
    let zig = s.r * 0.1 * seeded(gr, 106) * s.flip;
    f.poles.push(Wood { c: Curve { a: SOIL, c: (s.cx * 0.4, (SOIL.1 + s.cy) * 0.5), b: (s.cx, s.cy + 6.0) }, w: (s.lw * 0.35).max(2.0), g: gi.lead_k() });
    for (i, &lv) in LEVELS.iter().enumerate().filter(|(i, _)| *i != skip) {
        let g = grown(gi, i, LEVELS.len());
        let c = (s.cx * lv + if i % 2 == 0 { zig } else { -zig }, SOIL.1 - s.t * lv);
        let half = (s.r * (0.9 - 0.16 * i as f32) * g, (s.t * 0.07).max(5.0) * g);
        f.masses.push(fit(Mass { c, half, g, salt: 910 + i, flat: true }, s.r));
        if i < LEVELS.len() - 1 {
            for (k, u) in [-0.7f32, 0.0, 0.7].into_iter().enumerate() {
                let x = c.0 + half.0 * (u + 0.12 * (seeded(gr, i * 3 + k + 110) - 0.5));
                f.hangs.push(Hang { at: (x, c.1 + half.1 * 0.5), drop: s.t * 0.035, count: 1, size: 0.75 * g, sling: false, up: false });
            }
        }
    }
    f
}

/// Two posts and a beam, the vine climbing to the beam and running along it, bunches hanging below.
fn pergola(gi: &Giant, gr: &Grow, s: &Site) -> Frame {
    let up = smooth(clamp01((gi.p - 0.4) / 1.0));
    let post = s.foot(0.86);
    let bar = s.cy + s.t * (0.06 + 0.08 * seeded(gr, 115)) + 10.0;
    let mut f = empty((s.cx, bar), post);
    for x in [-post, post] {
        f.poles.push(Wood { c: Curve { a: (x, s.ground()), c: (x, (bar - 4.0) * 0.5), b: (x, bar) }, w: (s.lw * 0.45).max(2.4), g: up });
    }
    let beam = smooth(clamp01((gi.p - 0.9) / 0.8));
    f.poles.push(Wood { c: Curve { a: (-post - 8.0, bar), c: (0.0, bar), b: (post + 8.0, bar) }, w: (s.lw * 0.4).max(2.4), g: beam });
    let crest = (s.cx, bar - 2.0);
    f.wood.push(Wood { c: Curve { a: SOIL, c: (s.flip * s.r * 0.3, (SOIL.1 + bar) * 0.5), b: crest }, w: (s.lw * 0.45).max(1.8), g: 1.0 });
    for side in [-1.0f32, 1.0] {
        f.wood.push(Wood { c: Curve { a: crest, c: (side * post * 0.5, bar - 14.0), b: (side * post * 0.95, bar - 3.0) }, w: (s.lw * 0.3).max(1.6), g: beam });
    }
    for (k, u) in [0.0f32, -0.36, 0.36, -0.72, 0.72].into_iter().enumerate() {
        let g = grown(gi, k, 7) * beam.max(if k == 0 { 1.0 } else { 0.0 });
        let x = u * post + s.cx * (1.0 - u.abs()) + post * 0.08 * (seeded(gr, k + 120) - 0.5);
        let size = (0.78 + 0.44 * seeded(gr, k + 125)) * g;
        f.masses.push(fit(Mass { c: (x, bar - s.t * 0.05), half: (post * 0.27 * size, s.t * 0.1 * size), g, salt: 930 + k, flat: false }, s.r));
    }
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate().filter(|&(k, _)| seeded(gr, k + 117) > 0.3) {
        let g = grown(gi, 5 + k, 7) * beam;
        f.masses.push(fit(Mass { c: (side * post, bar + s.t * 0.16), half: (post * 0.13 * g, s.t * 0.11 * g), g, salt: 936 + k, flat: false }, s.r));
    }
    for (k, u) in [-0.54f32, -0.18, 0.18, 0.54].into_iter().enumerate() {
        let x = (u + 0.1 * (seeded(gr, k + 130) - 0.5)) * post;
        f.hangs.push(Hang { at: (x, bar + 4.0), drop: s.t * 0.05 * (0.7 + 0.6 * seeded(gr, k + 140)), count: 1, size: 1.1 * beam, sling: false, up: false });
    }
    f
}

/// How far below the crown point a pineapple's top fruit sits, so the fruit and its leafy crown stay inside the layer.
pub(super) const ROSETTE_DROP: f32 = 30.0;

/// A central fruiting stalk with side shoots; the sword leaves are drawn by `back` itself.
fn rosette(gi: &Giant, gr: &Grow, s: &Site) -> Frame {
    let mut f = empty((s.cx, SOIL.1 - s.t * 0.5), s.t * 0.5);
    let stalk = Curve { a: SOIL, c: (s.lean * 0.3, (SOIL.1 + s.cy) * 0.5), b: (s.cx, s.cy + ROSETTE_DROP) };
    f.wood.push(Wood { c: stalk, w: s.lw.max(2.0), g: 1.0 });
    let pups = smooth(clamp01((gi.p - 2.0) / 1.2));
    for (k, along) in [0.42f32, 0.62].into_iter().enumerate() {
        let side = if k == 0 { s.flip } else { -s.flip };
        let from = stalk.at(along);
        let to = (from.0 + side * s.r * (0.26 + 0.08 * seeded(gr, k + 150)), from.1 - s.t * 0.06);
        f.wood.push(Wood { c: Curve { a: from, c: ((from.0 + to.0) * 0.5, from.1 + 4.0), b: to }, w: (s.lw * 0.3).max(1.6), g: pups });
        f.hangs.push(Hang { at: to, drop: 0.0, count: 1, size: 0.6 * pups, sling: false, up: true });
    }
    f
}

/// A low mound of leaves; the clover stems and flowers are drawn by `front` itself.
fn meadow(gi: &Giant, s: &Site) -> Frame {
    let mut f = empty((0.0, SOIL.1 - s.t * 0.15), s.r);
    for (k, (x, y, hx, hy)) in [(0.0f32, 0.16f32, 0.55f32, 0.13f32), (-0.45, 0.1, 0.35, 0.1), (0.45, 0.1, 0.35, 0.1)].into_iter().enumerate() {
        let g = grown(gi, k, 3);
        f.masses.push(fit(Mass { c: (x * s.r, SOIL.1 - s.t * y), half: (s.r * hx * g, s.t * hy * g), g, salt: 950 + k, flat: false }, s.r));
    }
    f
}

/// The main fruit of the scaled plant in the middle, where `fruit_rect_giant` puts it.
fn body_fruit(gi: &Giant, gr: &Grow) -> Option<(f32, f32)> {
    main_fruit(gi.kind, gr).map(|f| (SOIL.0 + (f.c.0 - SOIL.0) * gi.k, SOIL.1 + (f.c.1 - SOIL.1) * gi.k))
}

/// A mass over the body's main fruit stands behind the body, so the fruit Giọt picks stays in sight.
fn is_back(m: &Mass, fruit: Option<(f32, f32)>, pad: f32) -> bool {
    fruit.is_some_and(|f| {
        let (dx, dy) = ((f.0 - m.c.0) / (m.half.0 + pad).max(1.0), (f.1 - m.c.1) / (m.half.1 + pad).max(1.0));
        dx * dx + dy * dy < 1.0
    })
}

/// Everything of a crown behind the scaled plant: poles, wood, a pineapple's sword leaves and the masses over the body's fruit.
pub(super) fn back(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant, crown: Crown) {
    let f = frame(gi, gr, crown);
    let hb = habit(crown);
    let pole_brush = if crown == Crown::Tower { ink_brush([214, 190, 140], WOOD_INK) } else { wood_brush() };
    for (i, p) in f.poles.iter().enumerate() {
        let brush = if crown == Crown::Teepee && i == 0 { Brush { fill: tone(pole_brush.fill, -0.25), ..pole_brush } } else { pole_brush };
        stalk(pm, ts, p.c.path_to(p.g), p.w, brush);
    }
    if crown == Crown::Teepee && f.poles.iter().all(|p| p.g >= 1.0) {
        let apex = f.poles[1].c.b;
        for k in 0..3 {
            ellipse_at(pm, ts, (apex.0, apex.1 + 4.0 + k as f32 * 3.0), (6.0, 1.6), 0.15, None, col([196, 164, 110], 1.0));
        }
    }
    if crown == Crown::Staked {
        ties(pm, ts, &f);
    }
    if crown == Crown::Rosette {
        sword_leaves(pm, ts, gr, gi);
    }
    let bark = limb_brush(gr, gi);
    for (i, w) in f.wood.iter().enumerate() {
        if crown == Crown::Braid && i == 0 {
            braid(pm, ts, &w.c, w.w, bark);
        } else if w.g > 0.0 {
            stalk(pm, ts, w.c.path_to(w.g), w.w, bark);
        }
    }
    if crown == Crown::Rosette {
        let (stalk, leaves) = (f.wood[0].c, gr.leaf(gi.spec.leaf));
        for (k, along) in [0.3f32, 0.48, 0.66, 0.82].into_iter().enumerate() {
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let len = (8.0 + 3.0 * gi.p) * (1.0 - 0.35 * along);
            leaf(pm, ts, stalk.at(along), stalk.angle_at(along) + side * 0.55, len, len * 0.16, leaves);
        }
    }
    let fruit_at = body_fruit(gi, gr);
    let pad = hb.max;
    for m in f.masses.iter().filter(|m| is_back(m, fruit_at, pad)) {
        mass(pm, ts, gr, gi, &f, m, hb, true);
    }
}

/// Everything of a crown in front of the scaled plant: the other masses, flowers, fruit, the late-stage nest and stars.
pub(super) fn front(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant, crown: Crown, fruit: &Fruit) {
    let f = frame(gi, gr, crown);
    let hb = habit(crown);
    let p = gi.p;
    let fruit_at = body_fruit(gi, gr);
    for m in f.masses.iter().filter(|m| !is_back(m, fruit_at, hb.max)) {
        mass(pm, ts, gr, gi, &f, m, hb, false);
    }
    if crown == Crown::Meadow {
        clover_stems(pm, ts, gr, gi);
    }
    let (fruit_k, flower_k) = (smooth(clamp01((p - 2.2) / 1.0)), smooth(clamp01((p - 1.4) / 1.0)));
    let fruit_size = gi.fruit_size(fruit, 0.9 + 0.3 * p, 24.0) * fruit_k;
    for m in f.masses.iter().filter(|m| m.g > 0.0) {
        for k in 0..hb.flowers {
            let h = |j: usize| hash01(m.salt * 13 + k * 5 + j + 1200, gr.seed);
            let at = (m.c.0 + m.half.0 * (h(0) * 1.2 - 0.6), m.c.1 - m.half.1 * (0.1 + 0.5 * h(1)));
            let size = (3.6 + 1.0 * p) * hb.bloom * flower_k * m.g * (0.8 + 0.4 * h(2));
            if size > 0.3 {
                big_flower(pm, gr.swing(ts), gr, gi, at, size);
            }
        }
        if fruit_size > 0.0 {
            let extra = usize::from(hb.fruit > 0 && hash01(m.salt + 1290, gr.seed) > 0.6);
            for k in 0..hb.fruit + extra {
                let h = |j: usize| hash01(m.salt * 13 + k * 5 + j + 1300, gr.seed);
                let at = (m.c.0 + m.half.0 * (h(0) * 1.3 - 0.65), m.c.1 + m.half.1 * (0.1 + 0.5 * h(1)));
                let drop = hb.string * m.half.1 * (0.7 + 0.6 * h(2));
                let size = fruit_size * (0.8 + 0.3 * h(3)) * m.g;
                if drop > 1.0 {
                    string(pm, ts, at, (at.0, at.1 + drop));
                }
                fruit_art(pm, ts, gr, gi, (at.0, at.1 + drop + fruit.ry * size * 0.8), fruit, size);
            }
        }
    }
    for &(at, g) in &f.tips {
        let size = (6.0 + 1.6 * p) * flower_k * g;
        if size > 0.3 {
            big_flower(pm, gr.swing(ts), gr, gi, at, size);
        }
    }
    let hang_size = gi.fruit_size(fruit, 0.9 + 0.3 * p, 30.0) * smooth(clamp01((p - 1.8) / 1.0));
    for h in &f.hangs {
        hang(pm, ts, gr, gi, h, fruit, hang_size * h.size);
    }
    if crown == Crown::Blossom && p >= 2.0 {
        petals(pm, ts, gr, &f, smooth(clamp01((p - 2.0) / 1.0)));
    }
    if p >= 4.4 && matches!(crown, Crown::Dome | Crown::Oval | Crown::Umbrella | Crown::Braid | Crown::Blossom | Crown::Tiers) {
        if let Some(branch) = f.wood.get(2) {
            nest(pm, ts, branch.c.at(0.7 * branch.g), smooth(clamp01((p - 4.4) / 0.8)));
        }
    }
    if p >= 5.0 {
        let k = smooth(clamp01((p - 5.0) / 0.8));
        for (i, m) in f.masses.iter().enumerate().step_by(2) {
            let at = (m.c.0 + m.half.0 * 0.3, m.c.1 - m.half.1 * 0.7);
            star(pm, ts, at, (2.2 + (gr.t * 3.0 + i as f32).sin()).max(0.5) * k * m.g, col(WHITE, 0.9));
        }
    }
}

/// One mass, lit as part of the whole crown: masses toward the light are warmer, the far side and the ones behind the body cooler.
#[allow(clippy::too_many_arguments)]
fn mass(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant, f: &Frame, m: &Mass, hb: Habit, behind: bool) {
    if m.g <= 0.0 {
        return;
    }
    let lit = ((m.c.0 - f.center.0) * LIGHT.0 + (m.c.1 - f.center.1) * LIGHT.1) / f.extent.max(1.0);
    let k = lit.clamp(-1.0, 1.0) * 0.5 - if behind { 0.45 } else { 0.0 };
    let base = if gi.spec.form == Form::Crown(Crown::Blossom) { mix(gi.spec.bloom, WHITE, 0.2) } else { gi.spec.leaf };
    let rgb = if k >= 0.0 { mix(base, [250, 252, 220], 0.16 * k) } else { mix(base, kit::SHADOW_TINT, 0.22 * -k) };
    let blobs: &Table = if m.flat { &PAD } else { &LOBES };
    canopy(pm, ts, gr, m.c, m.half, blobs, Foliage { rgb, len: hb.len, wid: hb.wid, salt: m.salt, max: hb.max, lit: true }, None);
}

/// Fruit hanging on its own: a string, then one fruit or a truss of three; a melon rests in a sling, a pup sits on its shoot.
fn hang(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant, h: &Hang, fruit: &Fruit, size: f32) {
    if size <= 0.05 {
        return;
    }
    let (rx, ry) = (fruit.rx * size, fruit.ry * size);
    if h.up {
        fruit_art(pm, ts, gr, gi, (h.at.0, h.at.1 - ry * 0.6), fruit, size);
        return;
    }
    let end = (h.at.0, h.at.1 + h.drop);
    string(pm, ts, h.at, end);
    if h.count == 1 {
        let c = (end.0, end.1 + ry * 0.9);
        fruit_art(pm, ts, gr, gi, c, fruit, size);
        if h.sling {
            sling(pm, gr.swing(ts), c, (rx, ry), end);
        }
        return;
    }
    for (dx, dy) in [(-0.8f32, 0.9f32), (0.8, 1.1), (0.0, 1.9)].into_iter().take(h.count) {
        fruit_art(pm, ts, gr, gi, (end.0 + dx * rx, end.1 + dy * ry), fruit, size);
    }
}

/// A net cradle under a melon of half size `r` at `c`, tied up to `top`.
fn sling(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), r: (f32, f32), top: (f32, f32)) {
    let twine = col([196, 164, 110], 1.0);
    let mut pb = PathBuilder::new();
    for (lift, spread) in [(0.0f32, 1.0f32), (0.45, 0.8)] {
        pb.move_to(c.0 - r.0 * spread, c.1 - r.1 * lift);
        pb.quad_to(c.0, c.1 + r.1 * (1.25 - lift), c.0 + r.0 * spread, c.1 - r.1 * lift);
    }
    for side in [-1.0f32, 1.0] {
        pb.move_to(c.0 + side * r.0, c.1);
        pb.line_to(top.0, top.1);
    }
    pb.move_to(c.0, c.1 + r.1 * 1.02);
    pb.quad_to(c.0 + r.0 * 0.15, c.1, c.0, c.1 - r.1 * 0.6);
    if let Some(net) = pb.finish() {
        render::stroke(pm, &net, twine, 1.1, ts);
    }
}

/// Twine ties across a tomato's stakes.
fn ties(pm: &mut PixmapMut<'_>, ts: Transform, f: &Frame) {
    let [a, b] = [&f.poles[0], &f.poles[1]];
    for along in [0.35f32, 0.65, 0.92] {
        if a.g >= along {
            string(pm, ts, a.c.at(along), b.c.at(along));
        }
    }
}

/// Three strands twisting round the trunk curve.
fn braid(pm: &mut PixmapMut<'_>, ts: Transform, trunk: &Curve, w: f32, brush: Brush) {
    const STEPS: usize = 28;
    for k in 0..3 {
        let phase = k as f32 * TAU / 3.0;
        let mut pb = PathBuilder::new();
        for step in 0..=STEPS {
            let u = step as f32 / STEPS as f32;
            let off = (u * TAU * 3.0 + phase).sin() * w * 0.32;
            let q = toward(trunk.at(u), trunk.angle_at(u) + PI * 0.5, off);
            if step == 0 {
                pb.move_to(q.0, q.1);
            } else {
                pb.line_to(q.0, q.1);
            }
        }
        stalk(pm, ts, pb.finish(), w * 0.45, brush);
    }
}

/// A pineapple's rosette: long sword leaves fanning from the base, the back row darker.
fn sword_leaves(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant) {
    let s = Site::new(gi, gr);
    let leaves = gr.leaf(gi.spec.leaf);
    let dark = Brush { fill: tone(leaves.fill, -0.22), ..leaves };
    let g = smooth(clamp01(gi.p / 1.5));
    let n = 15 + (seeded(gr, 160) * 4.0) as usize;
    for layer in 0..2 {
        for k in (layer..n).step_by(2) {
            let a = -1.42 + 2.84 * k as f32 / (n - 1) as f32 + 0.08 * (seeded(gr, k + 170) - 0.5);
            let room = (gi.w - 14.0) / a.sin().abs().max(0.15);
            let len = (s.t * 0.46 * (0.62 + 0.38 * a.cos()) * (0.85 + 0.3 * seeded(gr, k + 200)) * g).min(room);
            leaf(pm, ts, (a * 6.0, SOIL.1), a, len, len * 0.12, if layer == 0 { dark } else { leaves });
        }
    }
}

/// A four-leaf clover's stems: each ends in a clover leaf, every fifth one in a pompom flower.
fn clover_stems(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant) {
    let s = Site::new(gi, gr);
    let (leaves, brush) = (gr.leaf(gi.spec.leaf), limb_brush(gr, gi));
    let p = gi.p;
    let flower_k = smooth(clamp01((p - 1.4) / 1.0));
    let n = 16 + (p * 2.0) as usize;
    let lucky = Curve { a: SOIL, c: (s.lean * 0.3, (SOIL.1 + s.cy) * 0.5), b: (s.cx, s.cy + 4.0) };
    stalk(pm, ts, lucky.path_to(gi.lead_k()), 2.0 + 0.3 * p, brush);
    for k in 0..n {
        let h = |j: usize| hash01(k * 3 + j + 1100, gr.seed);
        let g = grown(gi, k, n);
        let a = -1.25 + 2.5 * (k as f32 + 0.5) / n as f32 + 0.12 * (h(0) - 0.5);
        let len = s.t * (0.3 + 0.6 * h(1)) * (1.0 - 0.3 * a.abs()) * g;
        let from = (a * 5.0, SOIL.1);
        let raw = toward(from, a * 0.75, len);
        let tip = (raw.0.clamp(-s.r, s.r) + s.lean * len / s.t, raw.1);
        let stem = Curve { a: from, c: toward(from, a * 0.4, len * 0.55), b: tip };
        stalk(pm, ts, stem.path_to(1.0), 1.6 + 0.25 * p, brush);
        if k % 5 == 2 && flower_k > 0.0 {
            let r = (5.0 + 1.2 * p) * flower_k * g;
            ellipse_at(pm, gr.swing(ts), (tip.0, tip.1 - r * 0.6), (r, r), 0.0, Some(ink_brush(WHITE, [150, 150, 120])), col(WHITE, 1.0));
            ellipse_at(pm, gr.swing(ts), (tip.0, tip.1 + r * 0.1), (r * 0.8, r * 0.35), 0.0, None, col(PINK, 0.55));
        } else {
            clover_leaf(pm, ts, tip, a * 0.5 + 0.785 + gr.jitter(k as f32), (7.0 + 2.0 * p) * (0.75 + 0.35 * h(2)) * g, leaves);
        }
    }
}

/// Petals drifting down from a blossom crown; each falls through the crown on its own loop, pure in `t`.
fn petals(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, f: &Frame, k: f32) {
    let top = f.center.1 - f.extent * 0.6;
    let span = (SOIL.1 - 10.0 - top).max(1.0);
    for i in 0..9 {
        let h = |j: usize| hash01(i * 3 + j + 1400, gr.seed);
        let y = top + (gr.t * 16.0 + h(0) * span) % span;
        let x = f.center.0 + (h(1) * 2.0 - 1.0) * f.extent * 0.85 + (gr.t * 1.3 + h(2) * TAU).sin() * 8.0;
        let fade_in = clamp01((y - top) / 30.0) * clamp01((SOIL.1 - 10.0 - y) / 30.0);
        ellipse_at(pm, ts, (x, y), (2.8 * k, 1.6 * k), gr.t * 2.0 + h(2) * 6.0, None, col(PINK, 0.85 * fade_in));
    }
}

/// A bird's nest with three blue eggs.
fn nest(pm: &mut PixmapMut<'_>, ts: Transform, at: (f32, f32), k: f32) {
    let at = (at.0, at.1 - 3.0 * k);
    ellipse_at(pm, ts, at, (9.0 * k, 3.6 * k), 0.0, Some(ink_brush(BARK, WOOD_INK)), col(BARK, 1.0));
    for dx in [-3.5f32, 0.0, 3.5] {
        ellipse_at(pm, ts, (at.0 + dx * k, at.1 - 2.6 * k), (2.3 * k, 3.0 * k), 0.0, None, col([190, 230, 245], 1.0));
    }
}
