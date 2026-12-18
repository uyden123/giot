//! Bubbles on screen (typewriter, buttons, placement, pause while hidden) and the script cursor feeding them (a scene, or lines the show builds).

use crate::bubble::{self, BubbleHit, BubbleLayout, BubbleSpec, BubbleStyle, Placement, Typewriter};
use crate::character::expression::Expression;
use crate::character::CharacterId;
use crate::dialogue::Ctx;
use crate::geom::{PointF, RectF};
use crate::render::text::Fonts;
use crate::scene::{Advance, ChoiceEffect, Scene, SceneAction, SceneEnv, SceneRun, Step};
use crate::tuning::BUBBLE_POP_MS;
use std::collections::VecDeque;
use tiny_skia::PixmapMut;

/// Who a bubble or beat belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Who {
    Actor(CharacterId),
    /// The trip-day postcard or a paper card (button strip anchored to it).
    Card,
    /// Whoever is at the window of Giọt's house.
    House,
}

/// What ends a bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wait {
    /// `Typewriter::read_deadline_ms`.
    Timed,
    /// A click on the bubble once typed.
    Click,
    /// A button.
    Choice,
}

pub(super) struct Talk {
    pub who: Who,
    pub spec: BubbleSpec,
    pub wait: Wait,
    pub layout: Option<BubbleLayout>,
    pub tw: Option<Typewriter>,
    pub placement: Option<Placement>,
    pub visible: bool,
    /// First frame the show saw the text fully typed (ignore timer origin, restarted on interaction).
    pub done_seen: Option<u64>,
    pub clicked: bool,
    pub chosen: Option<usize>,
    /// Where the tail last pointed, for a speaker that has left the stage.
    pub last_anchor: Option<(PointF, RectF)>,
    /// First frame it was placed (shown or not).
    pub first_ms: Option<u64>,
    last_ms: Option<u64>,
}

impl Talk {
    pub fn new(who: Who, speaker: CharacterId, text: String, choices: Vec<String>, style: BubbleStyle, wait: Wait) -> Talk {
        Talk {
            who,
            spec: BubbleSpec { text, choices, speaker, style },
            wait,
            layout: None,
            tw: None,
            placement: None,
            visible: false,
            done_seen: None,
            clicked: false,
            chosen: None,
            last_anchor: None,
            first_ms: None,
            last_ms: None,
        }
    }

    /// Lays out once per bubble, again when the scale changes.
    pub fn ensure_layout(&mut self, fonts: &mut Fonts, scale: f32) {
        if self.layout.as_ref().is_none_or(|l| (l.scale - scale).abs() > f32::EPSILON) {
            self.layout = Some(bubble::layout(&self.spec, fonts, scale));
        }
    }

    /// Places the bubble for this frame, or hides it (typewriter and ignore timer pause while hidden).
    pub fn place(&mut self, anchor: Option<(PointF, RectF)>, work: RectF, scale: f32, now_ms: u64) {
        let dt = self.last_ms.map_or(0, |last| now_ms.saturating_sub(last));
        self.last_ms = Some(now_ms);
        self.first_ms.get_or_insert(now_ms);
        if anchor.is_some() {
            self.last_anchor = anchor;
        }
        let (Some((anchor, speaker_box)), Some((size, chars))) = (anchor, self.layout.as_ref().map(|l| (l.size, l.chars))) else {
            if self.visible || self.tw.is_some() {
                self.pause(dt);
            }
            self.visible = false;
            return;
        };
        if self.tw.is_none() {
            self.tw = Some(Typewriter::new(now_ms, chars));
        } else if !self.visible {
            self.pause(dt);
        }
        self.placement = Some(bubble::place(size, anchor, speaker_box, work, scale));
        self.visible = true;
        if self.done_seen.is_none() && self.typed(now_ms) {
            self.done_seen = Some(now_ms);
        }
    }

    fn pause(&mut self, dt: u64) {
        if let Some(tw) = self.tw.as_mut() {
            tw.start_ms = tw.start_ms.saturating_add(dt);
        }
        if let Some(seen) = self.done_seen.as_mut() {
            *seen = seen.saturating_add(dt);
        }
    }

    pub fn typed(&self, now_ms: u64) -> bool {
        self.tw.is_some_and(|tw| tw.done(now_ms))
    }

    pub fn read_over(&self, now_ms: u64) -> bool {
        self.tw.is_some_and(|tw| now_ms >= tw.read_deadline_ms())
    }

    /// Waiting on the user (a question or a click-to-advance step) once fully typed.
    pub fn waiting(&self) -> bool {
        matches!(self.wait, Wait::Click | Wait::Choice)
    }

    pub fn finished(&self, now_ms: u64) -> bool {
        match self.wait {
            Wait::Timed => self.read_over(now_ms),
            Wait::Click => self.clicked,
            Wait::Choice => self.chosen.is_some(),
        }
    }

    pub fn hit(&self, p: PointF) -> BubbleHit {
        match (&self.layout, &self.placement) {
            (Some(l), Some(pl)) if self.visible => bubble::hit(l, pl, p),
            _ => BubbleHit::Outside,
        }
    }

    /// A click on the bubble: buttons count once typed, a click while typing completes the text.
    pub fn click(&mut self, p: PointF, now_ms: u64) -> bool {
        match self.hit(p) {
            BubbleHit::Outside => false,
            BubbleHit::Button(i) if self.typed(now_ms) => {
                if self.wait == Wait::Choice {
                    self.chosen = Some(i);
                }
                true
            }
            BubbleHit::Button(_) | BubbleHit::Body => {
                if !self.typed(now_ms) {
                    if let Some(tw) = self.tw.as_mut() {
                        tw.finish();
                    }
                } else if self.wait == Wait::Click {
                    self.clicked = true;
                }
                true
            }
        }
    }

    pub fn rect(&self) -> Option<RectF> {
        self.placement.filter(|_| self.visible).map(|p| p.rect)
    }

    pub fn draw(&self, pm: &mut PixmapMut<'_>, fonts: &mut Fonts, now_ms: u64, cursor: PointF) {
        let (Some(layout), Some(placement), Some(tw)) = (&self.layout, &self.placement, &self.tw) else { return };
        let hover = match self.hit(cursor) {
            BubbleHit::Button(i) if self.typed(now_ms) => Some(i),
            _ => None,
        };
        let pop = now_ms.saturating_sub(tw.start_ms) as f32 / BUBBLE_POP_MS as f32;
        bubble::draw(pm, &self.spec, layout, placement, tw.revealed(now_ms), hover, pop, fonts);
    }

    #[cfg(test)]
    pub fn button_center(&self, i: usize) -> Option<PointF> {
        let (layout, placement) = (self.layout.as_ref()?, self.placement.as_ref()?);
        layout.buttons.get(i).map(|b| b.translate(placement.body.left, placement.body.top).center())
    }

    #[cfg(test)]
    pub fn body_center(&self) -> Option<PointF> {
        self.placement.map(|p| p.body.center())
    }
}

/// Text source of a beat, resolved when the beat starts.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum BeatText {
    Silent,
    Literal(String),
    Ctx(Ctx),
    /// The reminder question: `remind`/`remind_nag`/`app_react`/`ride`, then an optional team line.
    Question { team: Option<Ctx> },
    /// Already expanded bubbles (quiz text and explanation, the postcard strip).
    Bubbles(Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Beat {
    pub who: Who,
    pub text: BeatText,
    pub action: SceneAction,
    pub expr: Option<Expression>,
    pub choices: Vec<(String, Option<ChoiceEffect>)>,
    pub advance: Advance,
    pub hold_ms: Option<u32>,
    /// Quiz question id answered by this beat's buttons.
    pub quiz: Option<String>,
    /// A prop the scene raises from this step until the next one starts.
    pub prop: Option<crate::scene::ScenePropKind>,
}

impl Beat {
    pub fn line(who: CharacterId, ctx: Ctx) -> Beat {
        Beat { who: Who::Actor(who), text: BeatText::Ctx(ctx), action: SceneAction::None, expr: None, choices: Vec::new(), advance: Advance::Timed, hold_ms: None, quiz: None, prop: None }
    }

    pub fn from_step(step: &Step, advance: Advance) -> Beat {
        let text = match (&step.text, step.ctx) {
            (Some(t), _) => BeatText::Literal(t.clone()),
            (None, Some(ctx)) => BeatText::Ctx(ctx),
            (None, None) => BeatText::Silent,
        };
        Beat {
            who: Who::Actor(step.speaker),
            text,
            action: step.action,
            expr: step.expr,
            choices: step.choices.iter().map(|c| (c.label.clone(), c.effect.clone())).collect(),
            advance,
            hold_ms: step.hold_ms,
            quiz: None,
            prop: step.prop,
        }
    }
}

/// What finishing a script records (never on replay, never when abandoned).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Completion {
    None,
    Chapter(u8),
    Anniversary(u32),
    LevelUp(u8),
    /// An easter egg scene: records the egg and announces it.
    Egg(crate::easter::EasterEgg),
}

pub(super) enum Cursor {
    Scene { scene: Box<Scene>, run: SceneRun, env: SceneEnv },
    Beats(VecDeque<Beat>),
}

impl Cursor {
    pub fn scene(scene: &Scene, env: SceneEnv) -> Cursor {
        Cursor::Scene { run: SceneRun::start(scene, env), scene: Box::new(scene.clone()), env }
    }

    pub fn beats(beats: Vec<Beat>) -> Cursor {
        Cursor::Beats(beats.into())
    }

    pub fn current(&self) -> Option<Beat> {
        match self {
            Cursor::Scene { scene, run, .. } => run.current(scene).map(|st| Beat::from_step(st, scene.advance)),
            Cursor::Beats(q) => q.front().cloned(),
        }
    }

    pub fn advance(&mut self, choice: Option<usize>) -> Option<ChoiceEffect> {
        match self {
            Cursor::Scene { scene, run, env } => run.advance(scene, choice, *env),
            Cursor::Beats(q) => q.pop_front().and_then(|b| choice.and_then(|i| b.choices.get(i).and_then(|(_, e)| e.clone()))),
        }
    }

    pub fn finished(&self) -> bool {
        match self {
            Cursor::Scene { run, .. } => run.finished,
            Cursor::Beats(q) => q.is_empty(),
        }
    }

    pub fn scene_id(&self) -> Option<&str> {
        match self {
            Cursor::Scene { scene, .. } => Some(&scene.id),
            Cursor::Beats(_) => None,
        }
    }

    pub fn title_known(&mut self) {
        if let Cursor::Scene { env, .. } = self {
            env.title_set = true;
        }
    }

    /// Lines the show inserts right after the current beat (quiz result, joke reply).
    pub fn insert_next(&mut self, beats: Vec<Beat>) {
        if let Cursor::Beats(q) = self {
            for b in beats.into_iter().rev() {
                q.push_front(b);
            }
        }
    }
}
