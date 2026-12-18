//! One actor on stage: its driver (entrance/activity, physics, scripted motion), the scene-action overlay, and the draw data that sizes its layer.

use crate::activity::ActivityKind;
use crate::alive::{Alive, AliveInput, ExprSmoother};
use crate::anim::{clamp01, ease_in_out, ease_out_back, ease_out_cubic, lerp, lerp_point, progress};
use crate::character::accessory::AccessoryKind;
use crate::character::expression::{self, Expression, ExpressionParams, Particle};
use crate::character::{BodyAnchors, Character, CharacterId, DrawParams, HeldProp, HitRegions, Pose, Tint};
use crate::entrance::{ActorDirective, Entrance, EntranceCtx, EntranceEvent, EntranceId, GardenSpot, Phase, Reaction};
use crate::events::EventKind;
use crate::frame::{FrameRequest, MonitorInfo, WindowInfo};
use crate::geom::{PointF, RectF};
use crate::physics::{self, Body, PhysicsEvent, Support};
use crate::platform::{self, Ride, RideOutcome};
use crate::render::props::{self, Prop, PropSpec};
use crate::render::{self, particles};
use crate::performance::{PerformFrame, RoutineRun};
use crate::scene::SceneAction;
use crate::smooth::LayerFit;
use crate::time::LocalDateTime;
use crate::tuning::{BLINK_DURATION_MS, BLINK_MAX_MS, BLINK_MIN_MS, MELT_DISSOLVE};
use tiny_skia::PixmapMut;

/// What the `Script` driver runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mover {
    Entrance(EntranceId),
    Activity(ActivityKind),
    HideSeek,
    Event(EventKind),
}

pub(super) struct Phys {
    pub body: Body,
    pub held: bool,
    pub rested: bool,
    /// Pose while a wall splat lasts.
    pub splat_until: u64,
    /// Seconds rested on a window top and the seed of its `platform::top_stand` cycle; both restart at `Rested`.
    pub stand_t: f32,
    pub stand_seed: u32,
    /// Riding state while rested on a window, so the body follows it sideways, sways and gets flung like `WindowRide`.
    pub ride: Option<Ride>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Style {
    Slide,
    Hop,
    Float,
    Walk,
    Run,
    /// One lap around the work-area edge from `from` (projected onto the bottom), feet on the edge, running on the walls and upside down along the top.
    Lap { work: RectF, rightward: bool },
    /// Exits: Cục Đá melts into vapor, Trà Sữa fades, Mây Mẹ drifts up and fades, Giọt runs off the side edge (`SceneAction::RunOff`).
    Melt,
    Fade,
    DriftUp,
    RunOff,
}

impl Style {
    fn is_exit(self) -> bool {
        matches!(self, Style::Melt | Style::Fade | Style::DriftUp | Style::RunOff)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Motion {
    pub from: PointF,
    pub to: PointF,
    pub start_ms: u64,
    pub dur_ms: u64,
    pub style: Style,
}

impl Motion {
    pub fn done(&self, now_ms: u64) -> bool {
        now_ms >= self.start_ms.saturating_add(self.dur_ms)
    }
}

pub(super) enum Driver {
    Script { e: Box<dyn Entrance>, mover: Mover, started_ms: u64, limit_ms: Option<u64> },
    Physics(Phys),
    Motion(Motion),
    /// A trick of `performance::routine` played where Giọt stands.
    Perform(Box<Perform>),
    Done,
}

/// A running trick: the routine clock, where it began and which way she faces.
pub(super) struct Perform {
    pub from: PointF,
    pub left: bool,
    pub run: RoutineRun,
    pub elapsed_s: f32,
    pub done: bool,
}

/// A scene action playing on top of whatever drives the actor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Overlay {
    pub action: SceneAction,
    pub start_ms: u64,
    pub dur_ms: u64,
    pub held: Option<HeldProp>,
    /// Where a staged action's projectile comes from or goes to (+1 right, -1 left; `fx`).
    pub side: f32,
}

/// Everything `render` needs for one actor this frame (screen px).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ActorFrame {
    pub rect: RectF,
    pub feet: PointF,
    pub pose: Pose,
    pub expr: Expression,
    /// `expr` eased by the actor's `ExprSmoother`; what the art draws.
    pub expr_params: ExpressionParams,
    pub t: f32,
    pub look: PointF,
    pub blink: f32,
    pub squash: f32,
    pub rotation: f32,
    pub flip_x: bool,
    pub plumpness: f32,
    pub held: Option<HeldProp>,
    pub dissolve: f32,
    pub scale: f32,
    pub talking: bool,
    pub leaving: bool,
    /// Output of the actor's `alive::Alive`.
    pub alive: crate::alive::AliveFrame,
    pub accessories: Vec<AccessoryKind>,
    pub tint: Option<Tint>,
    pub props: Vec<PropSpec>,
    /// The expression particle the character draws itself; kept to size the layer.
    pub particle: Option<(Particle, PointF)>,
    pub bursts: Vec<(Particle, PointF, f32, u32)>,
    pub clip_in: Option<RectF>,
    pub clip_out: Option<RectF>,
    pub name_tag: Option<(String, PointF)>,
    pub hits: HitRegions,
    pub head_top: PointF,
}

impl ActorFrame {
    pub fn params(&self) -> DrawParams<'_> {
        DrawParams {
            pose: self.pose,
            expr: self.expr_params,
            t: self.t,
            look: self.look,
            blink: self.blink,
            squash: self.squash,
            rotation: self.rotation,
            flip_x: self.flip_x,
            plumpness: self.plumpness,
            accessories: &self.accessories,
            held: self.held,
            tint: self.tint,
            dissolve: self.dissolve,
            scale: self.scale,
            talking: self.talking,
            leaving: self.leaving,
            alive: self.alive,
        }
    }
}

/// Read-only stage facts for one frame.
pub(super) struct Env<'a> {
    pub monitor: &'a MonitorInfo,
    pub scale: f32,
    pub cursor: PointF,
    pub now: LocalDateTime,
    pub mono_ms: u64,
    pub dt: f32,
    pub level: u8,
    pub foreground: Option<&'a WindowInfo>,
    pub windows: &'a [WindowInfo],
    pub tracked: Option<Option<&'a WindowInfo>>,
    pub platform: Option<&'a WindowInfo>,
    pub garden: Option<GardenSpot>,
    pub land_on_windows: bool,
}

pub(super) struct Actor {
    pub id: CharacterId,
    /// `None` = Giọt's own art (the world's character).
    pub art: Option<Box<dyn Character>>,
    pub tint: Option<Tint>,
    pub nick: Option<String>,
    pub accessories: Vec<AccessoryKind>,
    pub driver: Driver,
    pub dir: ActorDirective,
    pub born_ms: u64,
    pub overlay: Option<Overlay>,
    pub bursts: Vec<(Particle, u64)>,
    pub extra_props: Vec<(Prop, PointF, u64)>,
    pub dissolve: f32,
    pub plumpness: f32,
    /// The shiny golden day (`DailyFlags::shiny`), Giọt only.
    pub shiny: bool,
    pub expr_default: Option<Expression>,
    /// Pose forced from `start` until `until` (both mono ms); a split pose's phase is derived from the window.
    pub pose_until: Option<(Pose, u64, u64)>,
    /// Next leg of a scripted motion (the chase runs there and back).
    pub queued: Option<Motion>,
    /// Mirror the body (face left) regardless of the driver, e.g. Cục Đá turned toward the pot it waters.
    pub facing_left: Option<bool>,
    /// Springs, fidgets and shimmer; one per actor, so every appearance starts at rest.
    pub alive: Alive,
    /// The layer rect, snapped to a grid and shrunk only after a while, so a breathing pose never resizes the window (§ Smooth motion).
    fit: LayerFit,
    smoother: ExprSmoother,
    blink_next: u64,
    blink_at: Option<u64>,
    pub frame: Option<ActorFrame>,
}

impl Actor {
    pub fn new(id: CharacterId, art: Option<Box<dyn Character>>, driver: Driver, at: PointF, now_ms: u64, rng: &mut fastrand::Rng) -> Actor {
        Actor {
            id,
            art,
            tint: None,
            nick: None,
            accessories: Vec::new(),
            driver,
            dir: ActorDirective::at(at),
            born_ms: now_ms,
            overlay: None,
            bursts: Vec::new(),
            extra_props: Vec::new(),
            dissolve: 0.0,
            plumpness: 1.0,
            shiny: false,
            expr_default: None,
            pose_until: None,
            queued: None,
            facing_left: None,
            alive: Alive::new(now_ms ^ ((id as u64 + 1) << 40)),
            fit: LayerFit::default(),
            smoother: ExprSmoother::new(),
            blink_next: now_ms + rng.u64(BLINK_MIN_MS..=BLINK_MAX_MS),
            blink_at: None,
            frame: None,
        }
    }

    pub fn art<'a>(&'a self, giot: &'a dyn Character) -> &'a dyn Character {
        self.art.as_deref().unwrap_or(giot)
    }

    /// Physical art box (w, h).
    pub fn size(&self, giot: &dyn Character, scale: f32) -> (f32, f32) {
        let (w, h) = self.art(giot).logical_size();
        (w * scale, h * scale)
    }

    pub fn gone(&self) -> bool {
        matches!(self.driver, Driver::Done)
    }

    pub fn phase(&self) -> Option<Phase> {
        match &self.driver {
            Driver::Script { e, .. } => Some(e.phase()),
            _ => None,
        }
    }

    pub fn react(&mut self, reaction: Reaction) {
        if let Driver::Script { e, .. } = &mut self.driver {
            e.react(reaction);
        }
    }

    /// Ready to speak: entrance in Talk with an anchor, an arrived motion, or a rested body.
    pub fn ready(&self, now_ms: u64) -> bool {
        match &self.driver {
            Driver::Script { e, .. } => e.phase() == Phase::Talk && self.dir.bubble_anchor.is_some(),
            Driver::Physics(p) => p.rested,
            Driver::Motion(m) => !m.style.is_exit() && m.done(now_ms),
            Driver::Perform(_) | Driver::Done => false,
        }
    }

    /// Upright enough to hand to an activity at its feet (no rope, no rotation, nothing clipped away).
    pub fn upright(&self) -> bool {
        self.dir.rotation.abs() < 0.05 && !matches!(self.dir.pose, Pose::Hang) && self.dir.clip_in.is_none() && self.dir.clip_out.is_none()
    }

    pub fn leaving(&self) -> bool {
        match &self.driver {
            Driver::Script { e, mover, .. } => e.phase() == Phase::Exit || *mover == Mover::Activity(ActivityKind::Leave),
            Driver::Motion(m) => m.style.is_exit(),
            _ => false,
        }
    }

    pub fn start_overlay(&mut self, action: SceneAction, now_ms: u64, dur_ms: u64, held: Option<HeldProp>) {
        self.overlay = Some(Overlay { action, start_ms: now_ms, dur_ms, held, side: 1.0 });
    }

    /// A staged action (`fx`) starting at `start_ms` (it may lie ahead: nothing shows before it) from `side`.
    pub fn start_staged(&mut self, action: SceneAction, start_ms: u64, dur_ms: u64, held: Option<HeldProp>, side: f32) {
        self.overlay = Some(Overlay { action, start_ms, dur_ms, held, side });
        for &(p, delay) in super::fx::bursts(action) {
            self.bursts.push((p, start_ms + delay));
        }
    }

    pub fn burst(&mut self, p: Particle, now_ms: u64) {
        self.bursts.push((p, now_ms));
    }

    /// Advances the driver one frame; returns the entrance and physics events of this frame.
    pub fn drive(&mut self, giot: &dyn Character, env: &Env<'_>) -> (Vec<EntranceEvent>, Vec<PhysicsEvent>) {
        let size = self.size(giot, env.scale);
        let plump = self.plumpness;
        let scale = env.scale;
        let mut entrance_events = Vec::new();
        let mut physics_events = Vec::new();
        if let (Driver::Motion(m), Some(q)) = (&self.driver, self.queued) {
            if m.done(env.mono_ms) {
                self.driver = Driver::Motion(Motion { start_ms: env.mono_ms, ..q });
                self.queued = None;
            }
        }
        let Actor { art, driver, dir, dissolve, bursts, .. } = self;
        let art: &dyn Character = art.as_deref().unwrap_or(giot);
        let mut next: Option<Driver> = None;
        match driver {
            Driver::Script { e, .. } => {
                let body = |pose: Pose, feet: PointF| art.anchors(feet, &DrawParams::plain(pose, scale, plump));
                let ctx = EntranceCtx {
                    monitor: env.monitor,
                    scale,
                    actor: size,
                    cursor: env.cursor,
                    now: env.now,
                    mono_ms: env.mono_ms,
                    level: env.level,
                    foreground: env.foreground,
                    windows: env.windows,
                    tracked: env.tracked,
                    platform: env.platform,
                    garden: env.garden,
                    body: &body,
                };
                let mut d = e.update(&ctx, env.dt);
                entrance_events = std::mem::take(&mut d.events);
                if let Some(vel) = entrance_events.iter().find_map(|ev| match ev {
                    EntranceEvent::HandOffToPhysics { vel } => Some(*vel),
                    _ => None,
                }) {
                    let mut body = Body::new(d.feet);
                    body.release(vel);
                    next = Some(Driver::Physics(Phys { body, held: false, rested: false, splat_until: 0, stand_t: 0.0, stand_seed: 0, ride: None }));
                } else if e.phase() == Phase::Done {
                    next = Some(Driver::Done);
                }
                *dir = d;
            }
            Driver::Physics(p) => {
                let mut d = ActorDirective::at(p.body.feet);
                let mut sway = 0.0;
                if p.held {
                    d.pose = Pose::Held { swing: (env.mono_ms as f32 / 1000.0 * 6.0).sin() };
                } else {
                    if let (true, Support::Window(key)) = (p.rested, p.body.support) {
                        if let Some(win) = env.windows.iter().find(|w| w.key == key) {
                            let ride = p.ride.get_or_insert_with(|| Ride::start(win, p.body.feet.x));
                            match ride.track(Some(win), env.dt, scale) {
                                RideOutcome::Steady { sway: s, .. } => {
                                    sway = s;
                                    p.body.feet.x = win.frame.left + ride.offset_x;
                                }
                                RideOutcome::Flung { vel, .. } => {
                                    p.body.vel = vel;
                                    p.body.support = Support::Air;
                                    p.rested = false;
                                    p.ride = None;
                                }
                                RideOutcome::Lost { .. } => {}
                            }
                        }
                    }
                    let world = physics::World { work: env.monitor.work, windows: env.windows, scale, actor: size, land_on_windows: env.land_on_windows };
                    physics_events = p.body.step(&world, env.dt);
                    for ev in &physics_events {
                        match ev {
                            PhysicsEvent::HitWall { .. } => p.splat_until = env.mono_ms + 700,
                            PhysicsEvent::Rested => {
                                p.rested = true;
                                p.stand_t = 0.0;
                                p.ride = None;
                                p.stand_seed = env.mono_ms as u32;
                            }
                            _ => {}
                        }
                    }
                    d.feet = p.body.feet;
                    d.squash = p.body.squash;
                    d.pose = if let Some(regroup) = p.body.puddle_regroup() {
                        Pose::Puddle { regroup }
                    } else if env.mono_ms < p.splat_until {
                        Pose::Squashed { amount: 0.6 }
                    } else if p.body.support == Support::Air {
                        Pose::Fall
                    } else {
                        Pose::Stand
                    };
                    if let (true, Support::Window(key), Pose::Stand) = (p.rested, p.body.support, d.pose) {
                        if let Some(win) = env.windows.iter().find(|w| w.key == key) {
                            p.stand_t += env.dt;
                            let span = Ride::span(&win.frame, &env.monitor.work, size.0);
                            let stand = platform::top_stand(p.stand_t, span, p.body.feet.x - win.frame.left, p.stand_seed, scale);
                            d.feet.x = win.frame.left + stand.x;
                            d.rotation = sway;
                            d.pose = stand.pose;
                            d.flip_x = stand.flip_x;
                            if stand.pose == Pose::LieDown {
                                d.expr = Some(Expression::Curious);
                            }
                            let home = PointF::new(win.frame.left + stand.home, d.feet.y);
                            d.bubble_anchor = Some(art.anchors(home, &DrawParams::plain(stand.pose, scale, plump)).head_top);
                        }
                    }
                    let keep_windows = matches!(p.body.support, Support::Air | Support::Window(_));
                    d.request = FrameRequest { windows: keep_windows, track: None, app: false };
                }
                *dir = d;
            }
            Driver::Motion(m) => {
                let (d, dis) = motion_directive(m, env.mono_ms, size);
                *dissolve = dis;
                if m.style.is_exit() && m.done(env.mono_ms) {
                    next = Some(Driver::Done);
                }
                *dir = d;
            }
            Driver::Perform(p) => {
                let frame = p.run.update(env.dt);
                p.elapsed_s += env.dt;
                p.done = frame.done;
                let sign = if p.left { -1.0 } else { 1.0 };
                let feet = PointF::new(p.from.x + sign * frame.dx * scale, p.from.y);
                let mut d = ActorDirective::at(feet);
                d.pose = frame.pose;
                d.held = frame.held;
                d.expr = frame.expr;
                d.flip_x = p.left;
                let anchors = art.anchors(feet, &DrawParams::plain(frame.pose, scale, plump));
                d.props.extend(performance_prop(&frame, &anchors, feet, p.elapsed_s, scale, size.1));
                if let Some(burst) = frame.burst {
                    bursts.push((burst, env.mono_ms));
                }
                *dir = d;
            }
            Driver::Done => {}
        }
        if let Some(n) = next {
            *driver = n;
        }
        (entrance_events, physics_events)
    }

    /// Applies the scene overlay, forced poses and expression, then fills `frame` for render and layer sizing.
    #[allow(clippy::too_many_arguments)]
    pub fn compose(&mut self, giot: &dyn Character, env: &Env<'_>, base_expr: Expression, step_expr: Option<Expression>, talking: bool, rng: &mut fastrand::Rng, name_tag: Option<(f32, f32)>) {
        if self.gone() {
            self.frame = None;
            return;
        }
        let now = env.mono_ms;
        let scale = env.scale;
        let (_, h) = self.size(giot, scale);
        let mut d = self.dir.clone();
        let mut expr = d.expr.or(self.expr_default).unwrap_or(base_expr);
        let mut dissolve = self.dissolve;
        let mut props_out = d.props.clone();
        if let Some(o) = self.overlay.filter(|o| now >= o.start_ms) {
            let t = now.saturating_sub(o.start_ms) as f32 / 1000.0;
            if now >= o.start_ms.saturating_add(o.dur_ms) && o.action != SceneAction::Sit {
                self.overlay = None;
                if o.action == SceneAction::Melt {
                    self.dissolve = MELT_DISSOLVE;
                    dissolve = MELT_DISSOLVE;
                }
            } else {
                let dur = o.dur_ms as f32 / 1000.0;
                if !super::fx::apply(&mut d, &mut expr, &mut dissolve, &mut props_out, o.action, t, dur, o.side, h) {
                    apply_overlay(&mut d, &mut expr, &mut dissolve, &mut props_out, o.action, t, dur, h);
                }
                if o.held.is_some() {
                    d.held = o.held;
                }
            }
        }
        if let Some(left) = self.facing_left {
            d.flip_x = left;
        }
        if let Some((pose, start, until)) = self.pose_until {
            if now < until {
                d.pose = forced_pose(pose, start, until, now);
            } else {
                self.pose_until = None;
            }
        }
        if let Some(e) = step_expr {
            expr = e;
        }
        let blink = self.blink(now, rng);
        let grounded = !matches!(d.pose, Pose::Fall | Pose::Jump | Pose::Hang | Pose::Held { .. });
        let idle_in_talk = self.id == CharacterId::Giot && !talking && matches!(&self.driver, Driver::Script { e, .. } if e.phase() == Phase::Talk);
        let alive = self.alive.update(&AliveInput {
            dt: env.dt,
            mono_ms: now,
            feet: d.feet,
            cursor: env.cursor,
            scale,
            idle_in_talk,
            grounded,
            has_accessory: !self.accessories.is_empty(),
            shiny: self.shiny,
        });
        let expr_params = self.smoother.step(expression::params(expr), env.dt);
        self.bursts.retain(|(p, at)| (now.saturating_sub(*at) as f32 / 1000.0) < particles::burst_duration(*p));
        self.extra_props.retain(|(prop, _, at)| props::lifetime(prop).is_none_or(|life| (now.saturating_sub(*at) as f32 / 1000.0) < life));
        for (prop, at, start) in &self.extra_props {
            let t = now.saturating_sub(*start) as f32 / 1000.0;
            props_out.push(PropSpec { prop: with_time(*prop, t), at: *at });
        }
        let mut frame = ActorFrame {
            rect: RectF::default(),
            feet: d.feet,
            pose: d.pose,
            expr,
            expr_params,
            t: now.saturating_sub(self.born_ms) as f32 / 1000.0,
            look: PointF::default(),
            blink,
            squash: d.squash,
            rotation: d.rotation,
            flip_x: d.flip_x,
            plumpness: self.plumpness,
            held: d.held,
            dissolve,
            scale,
            talking,
            leaving: self.leaving(),
            alive,
            accessories: self.accessories.clone(),
            tint: self.tint,
            props: props_out,
            particle: None,
            bursts: Vec::new(),
            clip_in: d.clip_in,
            clip_out: d.clip_out,
            name_tag: None,
            hits: HitRegions::default(),
            head_top: d.feet,
        };
        let art = self.art(giot);
        let anchors = art.anchors(frame.feet, &frame.params());
        frame.head_top = anchors.head_top;
        frame.look = look_toward(&anchors, env.cursor, h);
        frame.hits = art.hit_regions(frame.feet, &frame.params());
        if let Some(p) = frame.expr_params.particle {
            frame.particle = Some((p, anchors.head_top));
        }
        frame.bursts = self.bursts.iter().filter(|(_, at)| *at <= now).map(|(p, at)| (*p, anchors.head_top, now.saturating_sub(*at) as f32 / 1000.0, (*at % 9973) as u32)).collect();
        frame.name_tag = name_tag.and_then(|(_, th)| self.nick.clone().map(|n| (n, frame.feet.offset(0.0, -(th * 0.5 + NAME_TAG_LIFT * scale)))));
        let wanted = layer_rect(art, &frame, &anchors, name_tag);
        let snapped = self.fit.fit(wanted, env.dt);
        frame.rect = RectF::new(snapped.left as f32, snapped.top as f32, snapped.right as f32, snapped.bottom as f32);
        self.frame = Some(frame);
    }

    fn blink(&mut self, now: u64, rng: &mut fastrand::Rng) -> f32 {
        if let Some(at) = self.blink_at {
            let t = now.saturating_sub(at);
            if t < BLINK_DURATION_MS {
                let half = BLINK_DURATION_MS as f32 / 2.0;
                return 1.0 - (t as f32 - half).abs() / half;
            }
            self.blink_at = None;
        }
        if now >= self.blink_next {
            self.blink_at = Some(now);
            self.blink_next = now + rng.u64(BLINK_MIN_MS..=BLINK_MAX_MS);
        }
        0.0
    }

    /// Screen point the bubble tail aims at: the directive's anchor when it gives one, else the head top.
    pub fn bubble_anchor(&self) -> Option<PointF> {
        self.dir.bubble_anchor.or_else(|| self.frame.as_ref().map(|f| f.head_top))
    }

    pub fn speaker_box(&self) -> Option<RectF> {
        self.frame.as_ref().and_then(|f| f.hits.bounds())
    }

    pub fn draw(&self, pm: &mut PixmapMut<'_>, giot: &dyn Character, fonts: &mut crate::render::text::Fonts) {
        let Some(f) = &self.frame else { return };
        let origin = PointF::new(f.rect.left, f.rect.top);
        let local = |p: PointF| PointF::new(p.x - origin.x, p.y - origin.y);
        for spec in f.props.iter().filter(|s| matches!(s.prop, Prop::Rope { .. } | Prop::BigBottle { .. } | Prop::Parachute { .. })) {
            props::draw(pm, spec, origin, f.scale);
        }
        self.art(giot).draw(pm, local(f.feet), &f.params());
        for spec in f.props.iter().filter(|s| !matches!(s.prop, Prop::Rope { .. } | Prop::BigBottle { .. } | Prop::Parachute { .. })) {
            props::draw(pm, spec, origin, f.scale);
        }
        if f.props.iter().any(|spec| matches!(spec.prop, Prop::Skateboard { .. })) {
            particles::draw_skid(pm, local(f.feet), if f.flip_x { 1.0 } else { -1.0 }, f.t % SKID_PERIOD_S, f.scale, 0);
        }
        let pscale = f.scale * f.plumpness;
        for (p, at, t, seed) in &f.bursts {
            particles::draw_burst(pm, *p, local(*at), *t, pscale, *seed);
        }
        if let Some((nick, center)) = &f.name_tag {
            crate::bubble::draw_name_tag(pm, fonts, nick, local(*center), f.scale);
        }
        let to_local = |r: RectF| r.translate(-origin.x, -origin.y);
        render::clip_layer(pm, f.clip_in.map(to_local), f.clip_out.map(to_local));
    }
}

/// Logical px between the feet and the bottom of the visitor's name tag: worn on the lower body, clear of the bubble above the head and of the taskbar below the feet.
const NAME_TAG_LIFT: f32 = 2.0;

/// Props whose look depends on time get this frame's age.
fn with_time(prop: Prop, t: f32) -> Prop {
    match prop {
        Prop::Splash { .. } => Prop::Splash { t },
        Prop::Pop { .. } => Prop::Pop { t },
        Prop::Vapor { .. } => Prop::Vapor { t },
        Prop::Rain { .. } => Prop::Rain { t },
        Prop::Zzz { .. } => Prop::Zzz { t },
        other => other,
    }
}

/// The scene prop a trick beat raises (`performance::Beat::prop`), placed where its art expects it.
fn performance_prop(frame: &PerformFrame, a: &BodyAnchors, feet: PointF, t: f32, scale: f32, height: f32) -> Option<PropSpec> {
    let (prop, at) = match frame.prop? {
        "flash" => (Prop::Flash { t: t % 0.9 }, a.hand),
        "juggle_drops" => (Prop::JuggleDrops { t }, feet.offset(0.0, -0.55 * height)),
        "lantern" => (Prop::Lantern { t }, a.head_top.offset(46.0 * scale, -10.0 * scale)),
        "splash" => (Prop::Splash { t: t % 0.9 }, feet),
        "rain_cloud" => (Prop::RainCloud { t, fade: (t / 0.5).min(1.0) }, a.head_top),
        _ => return None,
    };
    Some(PropSpec { prop, at })
}

/// Dust under a skateboard wheel: a fresh puff every `SKID_PERIOD_S`, rolling out behind the board.
const SKID_PERIOD_S: f32 = 1.2;

fn look_toward(a: &BodyAnchors, cursor: PointF, h: f32) -> PointF {
    let reach = (h * 2.0).max(1.0);
    let l = PointF::new(((cursor.x - a.eyes.x) / reach).clamp(-1.0, 1.0), ((cursor.y - a.eyes.y) / reach).clamp(-1.0, 1.0));
    if l.x.is_finite() && l.y.is_finite() {
        l
    } else {
        PointF::default()
    }
}

/// Hit regions, every anchor and the upright art box, inflated by the margin; plus particles, props and the name tag.
fn layer_rect(art: &dyn Character, f: &ActorFrame, a: &BodyAnchors, name_tag: Option<(f32, f32)>) -> RectF {
    let (lw, lh) = art.logical_size();
    let (w, h) = (lw * f.scale, lh * f.scale);
    let mut r = RectF::new(f.feet.x - w * 0.5, f.feet.y - h, f.feet.x + w * 0.5, f.feet.y);
    if let Some(b) = f.hits.bounds() {
        r = r.union(&b);
    }
    for p in [a.head_top, a.eyes, a.hand, a.cup, a.neck] {
        r = r.union(&RectF::new(p.x, p.y, p.x, p.y));
    }
    r = r.inflate(art.logical_margin() * f.scale);
    let pscale = f.scale * f.plumpness;
    let around = |kind: Particle, at: PointF| particles::bounds(kind, pscale).translate(at.x, at.y);
    if let Some((p, at)) = f.particle {
        r = r.union(&around(p, at));
    }
    for (p, at, _, _) in &f.bursts {
        r = r.union(&around(*p, *at));
    }
    for spec in &f.props {
        r = r.union(&props::bounds(spec, f.scale));
        if matches!(spec.prop, Prop::Skateboard { .. }) {
            r = r.union(&particles::skid_bounds(f.scale).translate(f.feet.x, f.feet.y));
        }
    }
    if let (Some((tw, th)), Some((_, c))) = (name_tag, &f.name_tag) {
        r = r.union(&RectF::from_xywh(c.x - tw * 0.5, c.y - th * 0.5, tw, th));
    }
    let r = RectF::new(r.left.floor(), r.top.floor(), r.right.ceil(), r.bottom.ceil());
    if [r.left, r.top, r.right, r.bottom].iter().all(|v| v.is_finite()) {
        r
    } else {
        RectF::default()
    }
}

/// Directive of a scripted motion and the dissolve it implies.
fn motion_directive(m: &Motion, now_ms: u64, (w, h): (f32, f32)) -> (ActorDirective, f32) {
    let elapsed = now_ms.saturating_sub(m.start_ms) as f32 / 1000.0;
    let dur = (m.dur_ms as f32 / 1000.0).max(0.001);
    let p = progress(elapsed, dur);
    let mut d = ActorDirective::at(m.to);
    let facing_left = m.to.x < m.from.x - 0.5;
    d.flip_x = facing_left;
    let mut dissolve = 0.0;
    match m.style {
        Style::Slide => d.feet = lerp_point(m.from, m.to, ease_out_cubic(p)),
        Style::Float => d.feet = lerp_point(m.from, m.to, ease_in_out(p)),
        Style::Walk | Style::Run | Style::RunOff => {
            d.feet = lerp_point(m.from, m.to, p);
            let running = m.style == Style::Run || m.style == Style::RunOff;
            let stride_s = if running { 0.35 } else { 0.6 };
            let phase = (elapsed / stride_s).fract();
            d.pose = if p >= 1.0 {
                Pose::Stand
            } else if running {
                Pose::Run { phase }
            } else {
                Pose::Walk { phase }
            };
        }
        Style::Hop => {
            let hops = ((m.from.dist(m.to) / w.max(1.0)).round()).clamp(1.0, 4.0);
            let local = (p * hops).fract();
            let lift = if p >= 1.0 { 0.0 } else { 4.0 * local * (1.0 - local) * 0.35 * h };
            let base = lerp_point(m.from, m.to, p);
            d.feet = base.offset(0.0, -lift);
            d.pose = if p >= 1.0 { Pose::Stand } else { Pose::Jump };
            d.squash = if p >= 1.0 { 1.0 } else { 1.0 + 0.1 * (std::f32::consts::PI * local).sin() };
        }
        Style::Lap { work, rightward } => {
            let (feet, rotation) = lap_point(work, rightward, m.from.x, p, h);
            d.feet = feet;
            d.rotation = rotation;
            d.flip_x = !rightward;
            d.pose = if p >= 1.0 { Pose::Stand } else { Pose::Run { phase: (elapsed / 0.35).fract() } };
        }
        Style::Melt => {
            d.feet = m.from;
            dissolve = lerp(MELT_DISSOLVE, 1.0, p);
            d.props.push(PropSpec { prop: Prop::Vapor { t: elapsed }, at: m.from });
        }
        Style::Fade => {
            d.feet = lerp_point(m.from, m.to, ease_in_out(p));
            dissolve = p;
        }
        Style::DriftUp => {
            d.feet = lerp_point(m.from, m.to, ease_in_out(p));
            dissolve = clamp01((p - 0.5) * 2.0);
        }
    }
    (d, dissolve)
}

/// Feet and rotation `p` (0..=1) of the way around `work`, starting on the bottom edge at `start_x`; the body turns through each corner over about half its height.
fn lap_point(work: RectF, rightward: bool, start_x: f32, p: f32, h: f32) -> (PointF, f32) {
    let (w, ht) = (work.width().max(1.0), work.height().max(1.0));
    let perimeter = 2.0 * (w + ht);
    let s0 = (start_x - work.left).clamp(0.0, w);
    let travelled = clamp01(p) * perimeter;
    let s = if rightward { s0 + travelled } else { s0 - travelled }.rem_euclid(perimeter);
    // Bottom left to right, right wall up, top right to left, left wall down; the feet stay on the edge.
    let edges = [w, ht, w, ht];
    let (mut k, mut at) = (0usize, s);
    while k < 3 && at >= edges[k] {
        at -= edges[k];
        k += 1;
    }
    let feet = match k {
        0 => PointF::new(work.left + at, work.bottom),
        1 => PointF::new(work.right, work.bottom - at),
        2 => PointF::new(work.right - at, work.top),
        _ => PointF::new(work.left, work.top + at),
    };
    let turn = (h * 0.5).min(w * 0.25).min(ht * 0.25).max(1.0);
    let quarter = std::f32::consts::FRAC_PI_2;
    let mut rotation = -quarter * k as f32;
    if at > edges[k] - turn {
        rotation -= 0.5 * quarter * (at - (edges[k] - turn)) / turn;
    } else if at < turn {
        rotation += 0.5 * quarter * (1.0 - at / turn);
    }
    (feet, rotation)
}

/// Body language of one scene action (§ Show/director/scene contract, Scene actions).
#[allow(clippy::too_many_arguments)]
fn apply_overlay(d: &mut ActorDirective, expr: &mut Expression, dissolve: &mut f32, props_out: &mut Vec<PropSpec>, action: SceneAction, t: f32, dur: f32, h: f32) {
    let cycle = |period: f32| (t / period).fract();
    let p = progress(t, dur.max(0.001));
    match action {
        SceneAction::Jump | SceneAction::Gift => {
            let air = 0.55;
            if t < air {
                let u = t / air;
                d.feet = d.feet.offset(0.0, -4.0 * u * (1.0 - u) * 0.35 * h);
                d.pose = Pose::Jump;
            }
        }
        SceneAction::Cry => *expr = Expression::Moved,
        SceneAction::Hug => d.pose = Pose::Hug,
        SceneAction::HighFive => d.pose = Pose::HighFive,
        SceneAction::Pant => d.squash = 1.0 + 0.05 * (t * 14.0).sin(),
        SceneAction::Melt => {
            *dissolve = MELT_DISSOLVE * ease_out_cubic(p);
            props_out.push(PropSpec { prop: Prop::Vapor { t }, at: d.feet });
        }
        SceneAction::Water => {
            d.pose = Pose::Water { phase: cycle(1.0) };
            d.held = Some(HeldProp::WateringCan);
        }
        SceneAction::PlantSeed => {
            d.pose = Pose::Water { phase: cycle(1.5) };
            d.held = Some(HeldProp::Seed);
        }
        SceneAction::Tremble => *expr = Expression::Panicked,
        SceneAction::LookAround => {
            *expr = Expression::Curious;
            d.flip_x = cycle(1.0) >= 0.5;
        }
        SceneAction::Wave => d.pose = Pose::Wave { phase: cycle(0.4) },
        SceneAction::Sit => d.pose = Pose::Sit { swing: (t * 3.0).sin() },
        SceneAction::Sleep => {
            d.pose = Pose::Sleep;
            *expr = Expression::Sleeping;
        }
        SceneAction::Stretch => d.pose = Pose::Stretch { phase: cycle(2.0) },
        SceneAction::Clap => d.pose = Pose::Clap { phase: cycle(0.3) },
        SceneAction::Spin => d.pose = Pose::Spin { phase: p },
        SceneAction::Dance => d.pose = Pose::Dance { phase: cycle(0.8) },
        SceneAction::Giggle => {
            d.pose = Pose::Giggle { phase: cycle(0.4) };
            *expr = Expression::Laughing;
        }
        SceneAction::Blush => *expr = Expression::Shy,
        SceneAction::Sparkle => {}
        SceneAction::Harvest => {
            d.pose = if p > 0.6 { Pose::Jump } else { Pose::Stand };
            let lift = if p > 0.6 { ease_out_back(clamp01((p - 0.6) / 0.4)) * 0.1 * h } else { 0.0 };
            d.feet = d.feet.offset(0.0, -lift);
        }
        SceneAction::None
        | SceneAction::Enter
        | SceneAction::Exit
        | SceneAction::Chase
        | SceneAction::Rain
        | SceneAction::ShowGarden
        | SceneAction::HideGarden
        | SceneAction::ShowPostcard
        | SceneAction::HidePostcard
        | SceneAction::Explore => {}
        // Staged actions are `fx::apply`'s; the overlay never reaches here with one.
        SceneAction::Bonk
        | SceneAction::Soak
        | SceneAction::Tickle
        | SceneAction::PlaneHit
        | SceneAction::ThrowPillow
        | SceneAction::ThrowBalloon
        | SceneAction::ThrowFeather
        | SceneAction::ThrowPlane
        | SceneAction::RunOff
        | SceneAction::Dress
        | SceneAction::Selfie
        | SceneAction::Fertilize
        | SceneAction::ShowSeed
        | SceneAction::Shop
        | SceneAction::OpenPack
        | SceneAction::Carry
        | SceneAction::PotShine
        | SceneAction::Cheer
        | SceneAction::ShowFruit
        | SceneAction::ReadNote
        | SceneAction::Focus => {}
    }
}

/// Poses forced for a while: the one-shot ones run their 0..1 phase over the window, the loops cycle at their own period.
fn forced_pose(pose: Pose, start: u64, until: u64, now: u64) -> Pose {
    let elapsed = now.saturating_sub(start) as f32;
    let over_window = clamp01(elapsed / until.saturating_sub(start).max(1) as f32);
    match pose {
        Pose::Split { .. } => Pose::Split { phase: over_window },
        Pose::Spin { .. } => Pose::Spin { phase: over_window },
        Pose::Backflip { .. } => Pose::Backflip { phase: over_window },
        Pose::Giggle { .. } => Pose::Giggle { phase: (elapsed / 400.0).fract() },
        Pose::Dizzy { .. } => Pose::Dizzy { phase: (elapsed / 900.0).fract() },
        Pose::Drink { .. } => Pose::Drink { phase: over_window },
        Pose::Stretch { .. } => Pose::Stretch { phase: over_window },
        Pose::Cartwheel { .. } => Pose::Cartwheel { phase: over_window },
        Pose::Bow { .. } => Pose::Bow { phase: over_window },
        Pose::Wave { .. } => Pose::Wave { phase: (elapsed / 400.0).fract() },
        Pose::Cheer { .. } => Pose::Cheer { phase: (elapsed / 900.0).fract() },
        Pose::Dance { .. } => Pose::Dance { phase: (elapsed / 800.0).fract() },
        Pose::Focus { .. } => Pose::Focus { phase: (elapsed / 4000.0).fract() },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    const WORK: RectF = RectF::new(0.0, 0.0, 1920.0, 1040.0);

    fn near(a: PointF, b: PointF) -> bool {
        a.dist(b) < 0.5
    }

    fn same_angle(a: f32, b: f32) -> bool {
        (a - b).rem_euclid(TAU).min((b - a).rem_euclid(TAU)) < 1e-3
    }

    #[test]
    fn resting_on_a_window_top_plays_the_shared_stand_cycle_inside_the_window() {
        let giot = crate::character::giot::GiotCharacter::new();
        let monitor = MonitorInfo { rect: WORK, work: WORK, dpi: 96, taskbar: crate::frame::Edge::Bottom, taskbar_autohide: false };
        let date = crate::time::Date::new(2026, 1, 1).unwrap();
        let frame = RectF::new(400.0, 500.0, 1000.0, 900.0);
        let win = WindowInfo { key: crate::frame::WindowKey(5), frame, visible: true, minimized: false, maximized: false, cloaked: false, foreground: true, z: 0 };
        let windows = [win];
        let env = |mono_ms| Env {
            monitor: &monitor,
            scale: 1.0,
            cursor: PointF::default(),
            now: LocalDateTime::at(date, crate::time::TimeOfDay(600)),
            mono_ms,
            dt: 0.033,
            level: 3,
            foreground: None,
            windows: &windows,
            tracked: None,
            platform: None,
            garden: None,
            land_on_windows: true,
        };
        let mut rng = fastrand::Rng::with_seed(1);
        let body = Body::new(PointF::new(700.0, 300.0));
        let mut actor = Actor::new(CharacterId::Giot, None, Driver::Physics(Phys { body, held: false, rested: false, splat_until: 0, stand_t: 0.0, stand_seed: 0, ride: None }), body.feet, 0, &mut rng);
        let mut seen = Vec::new();
        for i in 0..1_200u64 {
            actor.drive(&giot, &env(i * 33));
            if matches!(&actor.driver, Driver::Physics(p) if p.rested) {
                seen.push((actor.dir.pose, actor.dir.feet, actor.dir.bubble_anchor));
            }
        }
        assert!(seen.len() > 600, "lands on the window and rests");
        assert!(seen.iter().all(|(_, f, anchor)| f.y == frame.top && (frame.left + 50.0..=frame.right - 50.0).contains(&f.x) && anchor.is_some()));
        assert!(seen.iter().any(|(p, ..)| matches!(p, Pose::Walk { .. })) && seen.iter().any(|(p, ..)| matches!(p, Pose::Sit { .. })));
        let xs: Vec<f32> = seen.iter().map(|(_, f, _)| f.x).collect();
        assert!(xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min) > 20.0, "walks while resting on the window");
    }

    #[test]
    fn a_melt_overlay_leaves_its_dissolve_for_the_exit_to_continue() {
        let giot = crate::character::giot::GiotCharacter::new();
        let monitor = MonitorInfo { rect: WORK, work: WORK, dpi: 96, taskbar: crate::frame::Edge::Bottom, taskbar_autohide: false };
        let date = crate::time::Date::new(2026, 1, 1).unwrap();
        let env = |mono_ms| Env {
            monitor: &monitor,
            scale: 1.0,
            cursor: PointF::default(),
            now: LocalDateTime::at(date, crate::time::TimeOfDay(600)),
            mono_ms,
            dt: 0.016,
            level: 0,
            foreground: None,
            windows: &[],
            tracked: None,
            platform: None,
            garden: None,
            land_on_windows: false,
        };
        let mut rng = fastrand::Rng::with_seed(1);
        let body = Body::new(PointF::new(500.0, 1040.0));
        let driver = Driver::Physics(Phys { body, held: false, rested: true, splat_until: 0, stand_t: 0.0, stand_seed: 0, ride: None });
        let mut actor = Actor::new(CharacterId::CucDa, None, driver, body.feet, 0, &mut rng);
        actor.start_overlay(SceneAction::Melt, 0, 3_000, None);
        let mut dissolve_at = |now| {
            actor.compose(&giot, &env(now), Expression::Happy, None, false, &mut rng, None);
            actor.frame.as_ref().expect("composed").dissolve
        };
        assert!((dissolve_at(3_000 - 1) - MELT_DISSOLVE).abs() < 0.01);
        assert_eq!(dissolve_at(3_000), MELT_DISSOLVE, "overlay just expired");
        assert_eq!(dissolve_at(5_000), MELT_DISSOLVE, "stays melted through the next beat");
        assert_eq!(motion_directive(&Motion { from: PointF::default(), to: PointF::default(), start_ms: 0, dur_ms: 1_200, style: Style::Melt }, 0, (10.0, 10.0)).1, MELT_DISSOLVE, "exit starts where the overlay ended");
    }

    #[test]
    fn a_body_resting_on_a_window_follows_it_sideways_sways_and_gets_flung() {
        let giot = crate::character::giot::GiotCharacter::new();
        let monitor = MonitorInfo { rect: WORK, work: WORK, dpi: 96, taskbar: crate::frame::Edge::Bottom, taskbar_autohide: false };
        let date = crate::time::Date::new(2026, 1, 1).unwrap();
        let mut win = WindowInfo { key: crate::frame::WindowKey(5), frame: RectF::new(400.0, 500.0, 1000.0, 900.0), visible: true, minimized: false, maximized: false, cloaked: false, foreground: true, z: 0 };
        let env = |mono_ms, windows: &'static [WindowInfo]| Env {
            monitor: &monitor,
            scale: 1.0,
            cursor: PointF::default(),
            now: LocalDateTime::at(date, crate::time::TimeOfDay(600)),
            mono_ms,
            dt: 0.033,
            level: 3,
            foreground: None,
            windows,
            tracked: None,
            platform: None,
            garden: None,
            land_on_windows: true,
        };
        let mut rng = fastrand::Rng::with_seed(1);
        let body = Body::new(PointF::new(700.0, 300.0));
        let mut actor = Actor::new(CharacterId::Giot, None, Driver::Physics(Phys { body, held: false, rested: false, splat_until: 0, stand_t: 0.0, stand_seed: 0, ride: None }), body.feet, 0, &mut rng);
        let mut ms = 0;
        let mut step = |actor: &mut Actor, win: &WindowInfo| {
            ms += 33;
            let windows: &'static [WindowInfo] = Box::leak(Box::new([*win]));
            actor.drive(&giot, &env(ms, windows));
        };
        for _ in 0..400 {
            step(&mut actor, &win);
        }
        let Driver::Physics(p) = &actor.driver else { panic!("physics") };
        assert!(p.rested);
        let (rested_x, left) = (p.body.feet.x, win.frame.left);
        let mut swayed = false;
        for i in 0..20 {
            win.frame = win.frame.translate(if i < 10 { 3.0 } else { -6.0 }, 0.0);
            step(&mut actor, &win);
            swayed |= actor.dir.rotation.abs() > 0.01;
            let Driver::Physics(p) = &actor.driver else { panic!("physics") };
            assert!(p.rested && p.body.feet.x - win.frame.left == rested_x - left, "keeps its place on the window");
        }
        assert!(swayed, "sways when the window changes direction");
        win.frame = win.frame.translate(400.0, 0.0);
        step(&mut actor, &win);
        let Driver::Physics(p) = &actor.driver else { panic!("physics") };
        assert!(!p.rested && p.body.support == Support::Air && p.body.vel.x > 1000.0, "flung along the yank: {:?}", p.body.vel);
    }

    #[test]
    fn a_forced_split_pose_runs_from_apart_to_merged_over_its_window() {
        let split = |now| match forced_pose(Pose::Split { phase: 0.0 }, 1_000, 3_000, now) {
            Pose::Split { phase } => phase,
            other => panic!("{other:?}"),
        };
        assert_eq!((split(1_000), split(2_000), split(3_000)), (0.0, 0.5, 1.0));
        assert_eq!(forced_pose(Pose::Sleep, 1_000, 3_000, 2_000), Pose::Sleep);
    }

    #[test]
    fn a_lap_runs_the_walls_and_the_top_and_ends_where_it_started() {
        let (w, h) = (WORK.width(), WORK.height());
        let perimeter = 2.0 * (w + h);
        let at = |rightward, travelled: f32| lap_point(WORK, rightward, 960.0, travelled / perimeter, 140.0);
        let (start, rot) = at(true, 0.0);
        assert!(near(start, PointF::new(960.0, 1040.0)) && same_angle(rot, 0.0));
        let (right_wall, rot) = at(true, w / 2.0 + h / 2.0);
        assert!(near(right_wall, PointF::new(1920.0, 520.0)) && same_angle(rot, -FRAC_PI_2), "{right_wall:?} {rot}");
        let (top, rot) = at(true, w + h);
        assert!(near(top, PointF::new(960.0, 0.0)) && same_angle(rot, PI), "upside down on the top edge");
        let (left_wall, rot) = at(false, w / 2.0 + h / 2.0);
        assert!(near(left_wall, PointF::new(0.0, 520.0)) && same_angle(rot, FRAC_PI_2), "{left_wall:?} {rot}");
        for rightward in [true, false] {
            assert!(near(at(rightward, perimeter).0, start), "one full lap");
        }
    }

    #[test]
    fn a_lap_has_no_jumps_even_through_the_corners() {
        let steps = 2_000;
        for rightward in [true, false] {
            let mut prev = lap_point(WORK, rightward, 300.0, 0.0, 140.0);
            for i in 1..=steps {
                let next = lap_point(WORK, rightward, 300.0, i as f32 / steps as f32, 140.0);
                assert!(prev.0.dist(next.0) < 4.0, "feet jump at step {i}");
                assert!((prev.1 - next.1).rem_euclid(TAU).min((next.1 - prev.1).rem_euclid(TAU)) < 0.1, "rotation jump at step {i}");
                prev = next;
            }
        }
    }
}
