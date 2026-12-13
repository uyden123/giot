//! `window_edge`: peeks from an edge of the foreground window (`ctx.foreground` frame = DWMWA_EXTENDED_FRAME_BOUNDS), always kept inside the work area; falls back to the screen edge if the window vanishes.

use super::{react_gesture, react_len, ActorDirective, Entrance, EntranceCtx, EntranceEvent, Phase, Reaction};
use crate::anim::{ease_in_out, ease_out_back, ease_out_cubic, lerp, lerp_point, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::frame::{WindowInfo, WindowKey};
use crate::geom::{PointF, RectF};
use std::f32::consts::{PI, TAU};

const ENTER_S: f32 = 0.8;
const PEEK_S: f32 = 2.0;
/// The last part of Peek, when Giọt slips out from behind the edge.
const POP_OUT_S: f32 = 0.6;
const EXIT_S: f32 = 0.7;
/// Hop from a vanished window's edge to the screen edge.
const BLEND_S: f32 = 0.4;
const BLEND_HOP_HEIGHTS: f32 = 0.3;
const TILT_RAD: f32 = 0.18;
const TILT_PERIOD_S: f32 = 1.4;
/// Fully out, the feet stand this many widths past a side edge: the cup side shows, the back stays behind the frame.
const OUT_WIDTHS: f32 = 0.3;
/// Head and eyes above the top edge while peeking over it.
const TOP_PEEK_HEIGHTS: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cover {
    Window { key: WindowKey, frame: RectF, side: Side },
    /// Work-area side edge: no usable foreground window, no room beside it, or it vanished.
    Screen { right: bool },
}

/// Feet positions fully hidden, peeking (half out) and fully out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spots {
    hidden: PointF,
    half: PointF,
    out: PointF,
}

impl Spots {
    /// `amount` 0 hidden .. 0.5 half .. 1 out (values past 1 overshoot outward).
    fn place(&self, amount: f32) -> PointF {
        if amount <= 0.5 {
            lerp_point(self.hidden, self.half, amount * 2.0)
        } else {
            lerp_point(self.half, self.out, (amount - 0.5) * 2.0)
        }
    }
}

fn usable(w: &WindowInfo) -> bool {
    w.visible && !w.minimized && !w.maximized && !w.cloaked && !w.frame.is_empty()
}

/// Spots behind `side` of `frame`, or `None` when that edge cannot hide Giọt or the visible part would leave the work area.
fn window_spots(frame: RectF, side: Side, top_frac: f32, work: RectF, actor: (f32, f32)) -> Option<Spots> {
    let (w, h) = actor;
    match side {
        Side::Left | Side::Right => {
            let (lo, hi) = ((frame.top + h).max(work.top + h), frame.bottom.min(work.bottom));
            if lo > hi || frame.width() < w + 1.0 {
                return None;
            }
            let y = (frame.center().y + 0.5 * h).clamp(lo, hi);
            let (edge, dir) = if side == Side::Right { (frame.right, 1.0) } else { (frame.left, -1.0) };
            let out_x = edge + dir * OUT_WIDTHS * w;
            let outer = out_x + dir * 0.5 * w;
            if edge.min(outer) < work.left || edge.max(outer) > work.right {
                return None;
            }
            Some(Spots { hidden: PointF::new(edge - dir * (0.5 * w + 1.0), y), half: PointF::new(edge, y), out: PointF::new(out_x, y) })
        }
        Side::Top => {
            let (lo, hi) = ((frame.left + 0.5 * w).max(work.left + 0.5 * w), (frame.right - 0.5 * w).min(work.right - 0.5 * w));
            if lo > hi || frame.top - h < work.top || frame.top >= work.bottom || frame.height() < h + 1.0 {
                return None;
            }
            let x = lerp(lo, hi, top_frac);
            Some(Spots {
                hidden: PointF::new(x, frame.top + h + 1.0),
                half: PointF::new(x, frame.top + TOP_PEEK_HEIGHTS * h),
                out: PointF::new(x, frame.top),
            })
        }
    }
}

fn screen_spots(right: bool, work: RectF, actor: (f32, f32)) -> Spots {
    let w = actor.0;
    let (edge, dir) = if right { (work.right, -1.0) } else { (work.left, 1.0) };
    let at = |x: f32| PointF::new(x, work.bottom);
    Spots { hidden: at(edge - dir * (0.5 * w + 1.0)), half: at(edge), out: at(edge + dir * 0.75 * w) }
}

pub struct WindowEdge {
    phase: Phase,
    t: f32,
    cover: Cover,
    /// Where along a top edge Giọt peeks, 0 = left end .. 1 = right end.
    top_frac: f32,
    /// Last out amount (0 hidden .. 1 out), where React and Exit start from.
    amount: f32,
    from_amount: f32,
    /// Hop toward a new cover: start feet and seconds elapsed.
    blend: Option<(PointF, f32)>,
    last_feet: PointF,
    reaction: Option<Reaction>,
    burst_pending: bool,
}

impl WindowEdge {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> WindowEdge {
        let work = ctx.monitor.work;
        let top_frac = 0.25 + 0.5 * rng.f32();
        let window_cover = ctx.foreground.filter(|w| usable(w)).and_then(|w| {
            let sides: Vec<Side> =
                [Side::Left, Side::Right, Side::Top].into_iter().filter(|s| window_spots(w.frame, *s, top_frac, work, ctx.actor).is_some()).collect();
            let side = sides.get(rng.usize(..sides.len().max(1))).copied()?;
            Some(Cover::Window { key: w.key, frame: w.frame, side })
        });
        let cover = window_cover.unwrap_or(Cover::Screen { right: rng.bool() });
        let mut edge = WindowEdge {
            phase: Phase::Enter,
            t: 0.0,
            cover,
            top_frac,
            amount: 0.0,
            from_amount: 0.0,
            blend: None,
            last_feet: PointF::default(),
            reaction: None,
            burst_pending: false,
        };
        edge.last_feet = edge.spots(ctx).hidden;
        edge
    }

    fn spots(&self, ctx: &EntranceCtx<'_>) -> Spots {
        let work = ctx.monitor.work;
        match self.cover {
            Cover::Window { frame, side, .. } => window_spots(frame, side, self.top_frac, work, ctx.actor)
                .unwrap_or_else(|| screen_spots(self.last_feet.x > work.center().x, work, ctx.actor)),
            Cover::Screen { right } => screen_spots(right, work, ctx.actor),
        }
    }

    /// Applies this frame's re-read of the window: follow it, move to another edge of it, or hop to the screen edge.
    fn follow(&mut self, ctx: &EntranceCtx<'_>) {
        let Cover::Window { key, side, .. } = self.cover else { return };
        let Some(reread) = ctx.tracked else { return };
        let work = ctx.monitor.work;
        let next = reread
            .filter(|w| usable(w))
            .and_then(|w| {
                [side, Side::Left, Side::Right, Side::Top]
                    .into_iter()
                    .find(|s| window_spots(w.frame, *s, self.top_frac, work, ctx.actor).is_some())
                    .map(|s| Cover::Window { key, frame: w.frame, side: s })
            })
            .unwrap_or(Cover::Screen { right: self.last_feet.x > work.center().x });
        if !matches!(next, Cover::Window { side: s, .. } if s == side) {
            self.blend = Some((self.last_feet, 0.0));
        }
        self.cover = next;
    }

    fn phase_amount(&self) -> f32 {
        let hold = PEEK_S - POP_OUT_S;
        match self.phase {
            Phase::Enter => 0.5 * ease_out_cubic(progress(self.t, ENTER_S)),
            Phase::Peek if self.t < hold => 0.5,
            Phase::Peek => lerp(0.5, 1.0, ease_out_back(progress(self.t - hold, POP_OUT_S))),
            Phase::Talk => 1.0,
            Phase::React => lerp(self.from_amount, 1.0, ease_out_back(progress(self.t, POP_OUT_S))),
            Phase::Exit => self.from_amount * (1.0 - ease_in_out(progress(self.t, EXIT_S))),
            Phase::Done => 0.0,
        }
    }

    fn tick(&mut self, dt: f32) {
        if let Some((from, b)) = self.blend {
            self.blend = (b + dt < BLEND_S).then_some((from, b + dt));
        }
        self.t += dt;
        let next = match self.phase {
            Phase::Enter if self.t >= ENTER_S => Phase::Peek,
            Phase::Peek if self.t >= PEEK_S => Phase::Talk,
            Phase::React if self.t >= react_len(self.reaction) => Phase::Exit,
            Phase::Exit if self.t >= EXIT_S => Phase::Done,
            _ => return,
        };
        if next == Phase::Exit {
            self.from_amount = self.amount;
        }
        self.phase = next;
        self.t = 0.0;
    }
}

impl Entrance for WindowEdge {
    fn phase(&self) -> Phase {
        self.phase
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.follow(ctx);
        self.tick(dt.max(0.0));
        let h = ctx.actor.1;
        self.amount = self.phase_amount();
        let mut d = ActorDirective::at(self.spots(ctx).place(self.amount));
        if let Some((from, b)) = self.blend {
            let p = progress(b, BLEND_S);
            d.feet = lerp_point(from, d.feet, ease_in_out(p)).offset(0.0, -BLEND_HOP_HEIGHTS * h * (PI * p).sin());
            d.pose = Pose::Jump;
        }
        let peeking = self.phase == Phase::Peek && self.t < PEEK_S - POP_OUT_S;
        match self.phase {
            Phase::Enter => d.expr = Some(Expression::Curious),
            Phase::Peek => {
                d.expr = Some(if peeking { Expression::Curious } else { Expression::Happy });
                if peeking {
                    d.rotation = TILT_RAD * (TAU * self.t / TILT_PERIOD_S).sin();
                }
            }
            Phase::React => match react_gesture(self.reaction, self.t) {
                Some((Pose::Jump, _)) if self.blend.is_some() => {}
                Some((pose, lift)) => {
                    d.feet = d.feet.offset(0.0, -lift * h);
                    d.pose = pose;
                }
                None => {}
            },
            Phase::Talk | Phase::Exit | Phase::Done => {}
        }
        if matches!(self.phase, Phase::Talk | Phase::React) {
            d.bubble_anchor = Some((ctx.body)(d.pose, d.feet).head_top);
        }
        d.clip_in = Some(ctx.monitor.work);
        match self.cover {
            Cover::Window { key, frame, side } => {
                d.clip_out = Some(frame);
                d.flip_x = side == Side::Left;
                if self.phase != Phase::Done {
                    d.request.track = Some(key);
                }
            }
            Cover::Screen { right } => d.flip_x = right,
        }
        if self.burst_pending {
            self.burst_pending = false;
            d.events.push(EntranceEvent::Burst(Particle::Heart));
        }
        self.last_feet = d.feet;
        d
    }

    fn react(&mut self, reaction: Reaction) {
        match reaction {
            Reaction::Grabbed => self.phase = Phase::Done,
            Reaction::Leave if !matches!(self.phase, Phase::Exit | Phase::Done) => {
                self.from_amount = self.amount;
                self.phase = Phase::Exit;
                self.t = 0.0;
            }
            Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored
                if matches!(self.phase, Phase::Enter | Phase::Peek | Phase::Talk) =>
            {
                self.from_amount = self.amount;
                self.phase = Phase::React;
                self.t = 0.0;
                self.reaction = Some(reaction);
                self.burst_pending = reaction == Reaction::Drank;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::BodyAnchors;
    use crate::frame::MonitorInfo;
    use crate::time::{Date, LocalDateTime, TimeOfDay};

    const ACTOR: (f32, f32) = (100.0, 140.0);
    const DT: f32 = 1.0 / 30.0;

    fn monitor() -> MonitorInfo {
        MonitorInfo::new(RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(0.0, 0.0, 1920.0, 1040.0), 96)
    }

    fn body(_: Pose, feet: PointF) -> BodyAnchors {
        BodyAnchors::approx(feet, ACTOR)
    }

    fn window(frame: RectF) -> WindowInfo {
        WindowInfo { key: WindowKey(42), frame, visible: true, minimized: false, maximized: false, cloaked: false, foreground: true, z: 0 }
    }

    fn ctx<'a>(m: &'a MonitorInfo, fg: Option<&'a WindowInfo>, tracked: Option<Option<&'a WindowInfo>>) -> EntranceCtx<'a> {
        let now = LocalDateTime::at(Date::new(2026, 12, 14).expect("valid date"), TimeOfDay::hm(10, 0));
        EntranceCtx {
            monitor: m,
            scale: 1.0,
            actor: ACTOR,
            cursor: PointF::new(960.0, 500.0),
            now,
            mono_ms: 0,
            level: 3,
            foreground: fg,
            windows: &[],
            tracked,
            platform: None,
            garden: None,
            body: &body,
        }
    }

    fn run_until(e: &mut WindowEdge, c: &EntranceCtx<'_>, phase: Phase) -> f32 {
        let mut t = 0.0;
        while e.phase() != phase && t < 30.0 {
            e.update(c, DT);
            t += DT;
        }
        t
    }

    fn art(d: &ActorDirective) -> RectF {
        RectF::new(d.feet.x - ACTOR.0 * 0.5, d.feet.y - ACTOR.1, d.feet.x + ACTOR.0 * 0.5, d.feet.y)
    }

    /// The part of the art box left over by `clip_out` (which always covers one whole side of it here), within `bounds`.
    fn visible(d: &ActorDirective, bounds: RectF) -> Option<RectF> {
        let mut r = art(d).intersection(&bounds)?;
        if let Some(o) = d.clip_out {
            if o.top <= r.top && o.bottom >= r.bottom {
                if o.left <= r.left {
                    r.left = r.left.max(o.right);
                }
                if o.right >= r.right {
                    r.right = r.right.min(o.left);
                }
            }
            if o.left <= r.left && o.right >= r.right {
                if o.top <= r.top {
                    r.top = r.top.max(o.bottom);
                }
                if o.bottom >= r.bottom {
                    r.bottom = r.bottom.min(o.top);
                }
            }
        }
        (!r.is_empty()).then_some(r)
    }

    fn visible_share(d: &ActorDirective, bounds: RectF) -> f32 {
        visible(d, bounds).map_or(0.0, |r| r.width() * r.height() / (ACTOR.0 * ACTOR.1))
    }

    #[test]
    fn peeks_out_from_behind_the_foreground_window_inside_the_work_area() {
        let m = monitor();
        let fg = window(RectF::new(400.0, 200.0, 1200.0, 800.0));
        for seed in 0..20 {
            let c = ctx(&m, Some(&fg), Some(Some(&fg)));
            let mut e = WindowEdge::new(&c, &mut fastrand::Rng::with_seed(seed));
            assert!(matches!(e.cover, Cover::Window { key: WindowKey(42), .. }), "seed {seed}");
            let first = e.update(&c, DT);
            assert_eq!(first.clip_out, Some(fg.frame));
            assert_eq!(first.request.track, Some(WindowKey(42)));
            assert!(visible_share(&first, m.rect) < 0.15, "starts hidden behind the frame");
            let enter_s = run_until(&mut e, &c, Phase::Peek);
            assert!(enter_s <= 1.5 + DT);
            let peek_s = run_until(&mut e, &c, Phase::Talk);
            assert!(peek_s <= 2.5 + DT);
            let talk = e.update(&c, DT);
            let r = visible(&talk, m.rect).expect("visible while talking");
            assert!(visible_share(&talk, m.rect) > 0.5, "seed {seed}: mostly out");
            assert!(m.work.left <= r.left && r.right <= m.work.right && m.work.top <= r.top && r.bottom <= m.work.bottom, "seed {seed}: {r:?}");
            assert!(talk.bubble_anchor.is_some_and(|a| !fg.frame.contains(a)), "head is out from behind the window");
        }
    }

    #[test]
    fn never_peeks_from_an_edge_without_room() {
        let m = monitor();
        let at_right = window(RectF::new(900.0, 200.0, 1920.0, 800.0));
        let short = window(RectF::new(400.0, 300.0, 1200.0, 380.0));
        for seed in 0..30 {
            let e = WindowEdge::new(&ctx(&m, Some(&at_right), None), &mut fastrand::Rng::with_seed(seed));
            assert!(matches!(e.cover, Cover::Window { side: Side::Left | Side::Top, .. }), "seed {seed}: {:?}", e.cover);
            let e = WindowEdge::new(&ctx(&m, Some(&short), None), &mut fastrand::Rng::with_seed(seed));
            assert!(matches!(e.cover, Cover::Screen { .. }), "too short to hide behind");
        }
        let mut maxed = window(m.work);
        maxed.maximized = true;
        assert!(matches!(WindowEdge::new(&ctx(&m, Some(&maxed), None), &mut fastrand::Rng::with_seed(1)).cover, Cover::Screen { .. }));
        assert!(matches!(WindowEdge::new(&ctx(&m, None, None), &mut fastrand::Rng::with_seed(1)).cover, Cover::Screen { .. }));
    }

    #[test]
    fn follows_a_moved_window_and_falls_back_to_the_screen_edge_when_it_vanishes() {
        let m = monitor();
        let fg = window(RectF::new(400.0, 200.0, 1200.0, 800.0));
        let c = ctx(&m, Some(&fg), Some(Some(&fg)));
        let mut e = WindowEdge::new(&c, &mut fastrand::Rng::with_seed(3));
        run_until(&mut e, &c, Phase::Talk);
        let before = e.update(&c, DT);
        let mut moved = fg;
        moved.frame = fg.frame.translate(60.0, 40.0);
        let after = e.update(&ctx(&m, Some(&moved), Some(Some(&moved))), DT);
        assert!((after.feet.x - before.feet.x - 60.0).abs() < 0.01 && (after.feet.y - before.feet.y - 40.0).abs() < 0.01);
        assert_eq!(after.clip_out, Some(moved.frame));

        let gone = ctx(&m, None, Some(None));
        let hop = e.update(&gone, DT);
        assert_eq!(hop.clip_out, None);
        assert_eq!(hop.request.track, None);
        assert_eq!(hop.pose, Pose::Jump);
        let settled = (0..30).map(|_| e.update(&gone, DT)).last().expect("frames");
        assert_eq!(settled.feet.y, m.work.bottom);
        assert!(settled.feet.x - ACTOR.0 * 0.5 >= m.work.left - 0.01 && settled.feet.x + ACTOR.0 * 0.5 <= m.work.right + 0.01);
        assert!(settled.bubble_anchor.is_some(), "keeps talking at the screen edge");
        assert_eq!(e.phase(), Phase::Talk);
    }

    #[test]
    fn minimized_window_also_falls_back() {
        let m = monitor();
        let fg = window(RectF::new(400.0, 200.0, 1200.0, 800.0));
        let c = ctx(&m, Some(&fg), Some(Some(&fg)));
        let mut e = WindowEdge::new(&c, &mut fastrand::Rng::with_seed(8));
        e.update(&c, DT);
        let mut mini = fg;
        mini.minimized = true;
        e.update(&ctx(&m, None, Some(Some(&mini))), DT);
        assert!(matches!(e.cover, Cover::Screen { .. }));
    }

    #[test]
    fn drink_hearts_then_ducks_back_behind_the_window() {
        let m = monitor();
        let fg = window(RectF::new(400.0, 200.0, 1200.0, 800.0));
        let c = ctx(&m, Some(&fg), Some(Some(&fg)));
        let mut e = WindowEdge::new(&c, &mut fastrand::Rng::with_seed(11));
        run_until(&mut e, &c, Phase::Talk);
        e.react(Reaction::Drank);
        assert_eq!(e.update(&c, DT).events, vec![EntranceEvent::Burst(Particle::Heart)]);
        run_until(&mut e, &c, Phase::Exit);
        let exit_s = run_until(&mut e, &c, Phase::Done);
        assert!(exit_s <= 1.2 + DT);
        let last = e.update(&c, DT);
        assert!(visible_share(&last, m.rect) < 0.01, "hidden again");
        let mut g = WindowEdge::new(&c, &mut fastrand::Rng::with_seed(11));
        g.react(Reaction::Leave);
        assert_eq!(g.phase(), Phase::Exit);
        g.react(Reaction::Grabbed);
        assert_eq!(g.phase(), Phase::Done);
    }
}
