//! The companion layer (docs/arch/architecture.md § Pet mode, § Pomodoro): a small Giọt walking along the taskbar edge, or sitting with a book while a Pomodoro focus round runs, at its own low frame rate.
//! It is the one thing that runs with no show on screen; it steps aside whenever a show, a game or the fullscreen rule says so.

use super::actor::plain_params;
use super::talk::{Talk, Wait, Who};
use super::*;
use crate::bubble::BubbleStyle;
use crate::character::expression;
use crate::character::{DrawParams, HeldProp, HitRegions, Pose};
use crate::geom::RectI;
use crate::petmode::{PetFrame, PetInput, PetWalker};
use crate::render::particles;
use crate::smooth::LayerFit;

/// Share of the monitor scale a focused Giọt is drawn at (the pet uses `[pet] size`).
const FOCUS_SIZE: f32 = 0.7;
/// Where the focused Giọt sits along the work area, from its left edge.
const FOCUS_X_SHARE: f32 = 0.2;
/// Seconds of one slow breath of `Pose::Focus`.
const FOCUS_BREATH_S: f32 = 4.0;

/// What was drawn last frame: enough to render and to place the bubble.
struct Drawn {
    feet: PointF,
    pose: Pose,
    flip_x: bool,
    expr: Expression,
    scale: f32,
    rect: RectF,
    hits: HitRegions,
    head_top: PointF,
    accessories: Vec<AccessoryKind>,
    plumpness: f32,
    t: f32,
    heart_at: Option<u64>,
    clock_ms: u64,
}

pub(crate) struct Companion {
    walker: PetWalker,
    fit: LayerFit,
    drawn: Option<Drawn>,
    /// The snapped layer rect of the last frame; the art is drawn relative to it.
    layer: Option<RectI>,
    bubble: Option<Talk>,
    work: Option<RectF>,
    scale: f32,
    born_ms: Option<u64>,
    heart_at: Option<u64>,
    last_ms: u64,
}

impl Companion {
    pub(crate) fn new(seed: u64) -> Companion {
        Companion { walker: PetWalker::new(seed), fit: LayerFit::default(), drawn: None, layer: None, bubble: None, work: None, scale: 1.0, born_ms: None, heart_at: None, last_ms: 0 }
    }

    /// Pet mode is on, or a Pomodoro focus round runs.
    pub(crate) fn active(&self, core: &Core) -> bool {
        core.demo.is_none() && (core.cfg.pet.enabled || core.focusing())
    }

    /// One companion frame: the walker or the focused Giọt, its bubble, and the layers they need. `stage_busy` = a show owns the stage.
    pub(crate) fn update(&mut self, input: &FrameInput, core: &mut Core, stage_busy: bool, fonts: &mut Fonts) -> Vec<LayerSpec> {
        if !self.active(core) || input.monitors.is_empty() {
            self.reset();
            return Vec::new();
        }
        let monitor = input.monitors.iter().find(|m| m.rect.contains(PointF::default())).copied().unwrap_or(input.monitors[0]);
        let focus = core.focusing();
        let born = *self.born_ms.get_or_insert(input.mono_ms);
        let clicked = input.mouse.iter().any(|e| e.layer == LayerId::Companion && e.kind == MouseKind::LeftDown);
        let scale = monitor.scale(1.0) * if focus { FOCUS_SIZE } else { core.cfg.pet.size };
        let frame = if focus {
            self.focus_frame(&monitor, scale, input)
        } else {
            self.walker.update(input.dt, &PetInput { cursor: input.cursor, work: monitor.work, taskbar: monitor.taskbar, scale, clicked, fullscreen: input.fullscreen, stage_busy })
        };
        self.work = Some(monitor.work);
        self.scale = scale;
        if !frame.visible || stage_busy || input.fullscreen {
            self.drawn = None;
            self.layer = None;
            self.bubble = None;
            self.fit.reset();
            return Vec::new();
        }
        if frame.heart {
            self.heart_at = Some(input.mono_ms);
        }
        if (frame.chat || (focus && clicked)) && self.bubble.is_none() {
            self.speak(core, input, if focus { Ctx::PomoFocus } else { Ctx::PetModeChat });
        }
        self.drawn = Some(self.compose(core, input, &frame, scale, focus, input.mono_ms.saturating_sub(born)));
        self.bubble_step(input, fonts);
        let mut layers = Vec::new();
        self.layer = self.drawn.as_ref().map(|d| self.fit.fit(d.rect, input.dt));
        if let Some(rect) = self.layer {
            layers.push(LayerSpec { id: LayerId::Companion, rect, visible: true });
        }
        if let Some(r) = self.bubble.as_ref().and_then(|b| b.rect()) {
            layers.push(LayerSpec { id: LayerId::Bubble, rect: r.to_rect_i(), visible: true });
        }
        self.last_ms = input.mono_ms;
        layers
    }

    fn reset(&mut self) {
        self.drawn = None;
        self.layer = None;
        self.bubble = None;
        self.born_ms = None;
        self.heart_at = None;
        self.fit.reset();
    }

    /// The Pomodoro's Giọt: sitting at the work-area edge, breathing, never moving.
    fn focus_frame(&self, monitor: &MonitorInfo, scale: f32, input: &FrameInput) -> PetFrame {
        let work = monitor.work;
        let top = monitor.taskbar == Edge::Top;
        let feet = PointF::new(work.left + work.width() * FOCUS_X_SHARE, if top { work.top + 96.0 * scale } else { work.bottom });
        let phase = (input.mono_ms as f32 / 1000.0 / FOCUS_BREATH_S).fract();
        PetFrame { visible: true, feet, pose: Pose::Focus { phase }, flip_x: false, expr: Some(Expression::Determined), heart: false, chat: false }
    }

    fn speak(&mut self, core: &mut Core, input: &FrameInput, ctx: Ctx) {
        let lines = core.line(CharacterId::Giot, ctx, input.now, &LineExtra::default(), false);
        if let Some(text) = lines.into_iter().next() {
            self.bubble = Some(Talk::new(Who::Actor(CharacterId::Giot), CharacterId::Giot, text, Vec::new(), BubbleStyle::Speech, Wait::Timed));
        }
    }

    fn compose(&self, core: &Core, input: &FrameInput, frame: &PetFrame, scale: f32, focus: bool, age_ms: u64) -> Drawn {
        let expr = frame.expr.unwrap_or_else(|| core.expression(input.now, input.mono_ms));
        let plumpness = core.plumpness(input.now);
        let accessories = core.worn(input.now.date);
        let art: &dyn Character = &*core.giot;
        let params = DrawParams {
            pose: frame.pose,
            expr: expression::params(expr),
            t: age_ms as f32 / 1000.0,
            held: focus.then_some(HeldProp::Book),
            flip_x: frame.flip_x,
            accessories: &accessories,
            ..plain_params(frame.pose, scale, plumpness)
        };
        let anchors = art.anchors(frame.feet, &params);
        let hits = art.hit_regions(frame.feet, &params);
        let t = params.t;
        let (lw, lh) = art.logical_size();
        let mut rect = RectF::new(frame.feet.x - lw * scale * 0.5, frame.feet.y - lh * scale, frame.feet.x + lw * scale * 0.5, frame.feet.y);
        if let Some(b) = hits.bounds() {
            rect = rect.union(&b);
        }
        rect = rect.inflate(art.logical_margin() * scale);
        let burst = particles::bounds(Particle::Heart, scale).translate(anchors.head_top.x, anchors.head_top.y);
        rect = rect.union(&burst);
        Drawn {
            feet: frame.feet,
            pose: frame.pose,
            flip_x: frame.flip_x,
            expr,
            scale,
            rect,
            hits,
            head_top: anchors.head_top,
            accessories,
            plumpness,
            t,
            heart_at: self.heart_at,
            clock_ms: input.mono_ms,
        }
    }

    /// The bubble follows the head, takes a click to dismiss and goes when it was read.
    fn bubble_step(&mut self, input: &FrameInput, fonts: &mut Fonts) {
        let (Some(work), Some(d)) = (self.work, self.drawn.as_ref()) else { return };
        let anchor = d.hits.bounds().map(|b| (d.head_top, b));
        let Some(bubble) = self.bubble.as_mut() else { return };
        for e in input.mouse.iter().filter(|e| e.layer == LayerId::Bubble && e.kind == MouseKind::LeftDown) {
            bubble.click(e.pos, input.mono_ms);
        }
        bubble.ensure_layout(fonts, self.scale.max(1.0));
        bubble.place(anchor, work, self.scale.max(1.0), input.mono_ms);
        if bubble.read_over(input.mono_ms) || bubble.clicked {
            self.bubble = None;
        }
    }

    pub(crate) fn render(&self, pm: &mut PixmapMut<'_>, _fonts: &mut Fonts, core: &Core) {
        let (Some(d), Some(layer)) = (&self.drawn, self.layer) else { return };
        let origin = PointF::new(layer.left as f32, layer.top as f32);
        let local = |p: PointF| PointF::new(p.x - origin.x, p.y - origin.y);
        let params = DrawParams {
            pose: d.pose,
            expr: expression::params(d.expr),
            t: d.t,
            held: matches!(d.pose, Pose::Focus { .. }).then_some(HeldProp::Book),
            flip_x: d.flip_x,
            accessories: &d.accessories,
            ..plain_params(d.pose, d.scale, d.plumpness)
        };
        core.giot.draw(pm, local(d.feet), &params);
        if let Some(at) = d.heart_at.filter(|at| d.clock_ms.saturating_sub(*at) < 1_500) {
            particles::draw_burst(pm, Particle::Heart, local(d.head_top), d.clock_ms.saturating_sub(at) as f32 / 1000.0, d.scale, at as u32);
        }
    }

    /// The bubble of the companion, when no show draws the bubble layer.
    pub(crate) fn render_bubble(&self, pm: &mut PixmapMut<'_>, fonts: &mut Fonts, now_ms: u64, cursor: PointF) {
        if let Some(b) = self.bubble.as_ref().filter(|b| b.visible) {
            b.draw(pm, fonts, now_ms, cursor);
        }
    }
}
