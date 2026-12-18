//! Data-driven multi-character scenes (`assets/scenes.toml`, embedded). Story chapters, cast visits, anniversaries,
//! level-ups, make-up, morning question, harvest and LAN visits are all scenes.
//! `parse`, `embedded`, `get`, `validate` and `missing_required` back the content tests (tests/content_scenes.rs): every branch points to a real step, every speaker exists.

use crate::character::expression::Expression;
use crate::character::CharacterId;
use crate::dialogue::{check_text, Ctx, Feeling, Var};
use crate::easter::EasterEgg;
use crate::story::Story;
use crate::tuning::{ANNIVERSARIES, BUBBLE_MAX_CHARS, BUBBLE_MAX_CHOICES, BUTTON_LABEL_MAX_CHARS};
use serde::Deserialize;
use std::collections::HashSet;

pub const EMBEDDED_SCENES: &str = include_str!("../assets/scenes.toml");

/// Reserved `next` value that ends the scene; no step may use it as an id.
pub const END: &str = "end";

/// Scene ids the code starts directly; each must exist in scenes.toml (story scenes come from story.toml,
/// anniversary scenes, solo and with Mây Mẹ, from `tuning::ANNIVERSARIES`).
pub const REQUIRED_SCENES: &[&str] = &[
    "tra_sua_visit",
    "cuc_da_visit",
    "make_up",
    "morning_ask",
    "harvest",
    "visit",
    "level_up_2",
    "level_up_3",
    "level_up_4",
];

/// Scenes the 0.2.0 code starts: the game invitation and one scene per easter egg (`EasterEgg::scene_id`).
pub const GAME_INVITE_SCENE: &str = "game_invite";

/// What the subject actor (the step's `speaker`) does when the step starts. Closed list: architecture.md § Show/director/scene contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneAction {
    #[default]
    None,
    Enter,
    Exit,
    Jump,
    Cry,
    Hug,
    HighFive,
    Chase,
    Pant,
    Melt,
    Rain,
    ShowGarden,
    HideGarden,
    Water,
    PlantSeed,
    Harvest,
    /// Reveals and unlocks the reward that belongs to this scene: its chapter's `rewards` (story.toml) or its
    /// anniversary's `gift` (`tuning::ANNIVERSARIES`). A `gift` in a scene without a reward fails the content test.
    Gift,
    ShowPostcard,
    HidePostcard,
    Explore,
    Tremble,
    LookAround,
    Wave,
    Sit,
    Sleep,
    Stretch,
    Clap,
    /// One full turn on the spot (`Pose::Spin`) [1 s].
    Spin,
    /// Dancing with notes (`Pose::Dance`, `Particle::Note`) [2 s].
    Dance,
    /// Giggle fit (`Pose::Giggle`, `Expression::Laughing`) [1.5 s].
    Giggle,
    /// Shy blush (`Expression::Shy`, hands on the cheeks) [1.5 s].
    Blush,
    /// Sparkle burst around the subject (`Particle::Sparkle` burst) [1 s].
    Sparkle,
    /// A pillow flies in from the side, bonks the head and drops to the floor; dizzy stars (a coworker's `pillow`) [2.2 s].
    Bonk,
    /// A water balloon bursts on the head, drops rain down, then Giọt shakes herself dry (`splash`) [2.6 s].
    Soak,
    /// A feather sweeps in and tickles; a giggle fit (`tickle`) [2.4 s].
    Tickle,
    /// A paper plane glides in, taps the head and lands beside Giọt (`plane`) [2.4 s].
    PlaneHit,
    /// Wind up and throw a pillow off toward the screen edge (`Pose::Toss`) [1.4 s].
    ThrowPillow,
    /// Throw a water balloon [1.4 s].
    ThrowBalloon,
    /// Blow a feather off on its way [1.4 s].
    ThrowFeather,
    /// Throw a paper plane [1.4 s].
    ThrowPlane,
    /// Run off the nearest side edge of the work area; Giọt is gone after it (blocking) [1.6 s].
    RunOff,
    /// A puff of dressing cloud hides Giọt, bursts and shows the new look, then a turn to show it off [2.6 s].
    Dress,
    /// Arm out with a camera, flash (`Pose::Selfie`) [1.6 s].
    Selfie,
    /// Walk to the pot (shown) and sprinkle fertilizer from a sack over it; sparkle (blocking) [3 s].
    Fertilize,
    /// Hold a seed up for everyone to see [1.2 s].
    ShowSeed,
    /// Hop with a shopping bag, coins fly [1.8 s].
    Shop,
    /// Tear a sticker pack open: confetti and three stickers flying up [2.2 s].
    OpenPack,
    /// The pot and the house shown; Giọt hops in carrying a parcel, sparkle [1.8 s].
    Carry,
    /// The pot shown with a sparkle; Giọt claps beside it [1.2 s].
    PotShine,
    /// Both arms up, hopping, confetti (`Pose::Cheer`) [1.6 s].
    Cheer,
    /// Hold up the ripe fruit of the shared tree (`ShowFruit` of the coworker show) [1.8 s].
    ShowFruit,
    /// Sit down for a moment and read the notebook (`Pose::Read` with a book) [1.8 s].
    ReadNote,
    /// Sit down, head bent over the work (`Pose::Focus`), determined [1.8 s].
    Focus,
}

/// Props a scene step can raise on the prop layer for the length of the step (`prop = "cake"`): the four that had art but no way to appear, and the 0.2.0 additions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenePropKind {
    Cake,
    CloudBeam,
    Firework,
    Lantern,
    /// A paper confetti shower (`Particle::Confetti` burst emitter).
    ConfettiRain,
    /// A warm sun disk above the pot (Ông Mặt Trời scenes).
    SunGlow,
    /// A puddle at the actor's feet.
    Puddle,
    /// A fish bone (Mèo Mướp scenes).
    FishBone,
}

/// The eight 0.2.0 side-character scenes (two per character, `cast::rules::scene_ids`).
pub const NEW3_SCENES: [&str; 8] = ["sun_visit_1", "sun_visit_2", "cat_visit_1", "cat_visit_2", "flask_visit_1", "flask_visit_2", "rain_visit_1", "rain_visit_2"];

/// What pressing a button changes besides branching.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChoiceEffect {
    /// Counts one cup (same path as [Uống rồi!]).
    Drink,
    /// Snooze (same path as [Lát nữa]).
    Later,
    /// Trà Sữa picked: Giọt jealous, no cup counted.
    TeaChosen,
    /// Stores `{ten}` (lowercase pronoun as given).
    SetTitle(String),
    /// Morning answer.
    Feeling(Feeling),
    /// [Chơi!] in the `game_invite` scene: ends the scene and starts a minigame (`ShowRequest::Minigame`, the least recently played the player may play).
    PlayGame,
    /// [Trêu lại!] in a coworker tease (`ShowRequest::Social`): teases the sender back.
    TeaseBack,
    /// [Trồng chung!] in a shared-tree invitation: joins the tree.
    TreeJoin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepCond {
    /// `{ten}` already known (config `user_title` or earlier answer): skip the title question.
    TitleSet,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    /// Button text, <= 20 chars.
    pub label: String,
    /// Step id or `end`; absent = the following step in file order.
    #[serde(default)]
    pub next: Option<String>,
    #[serde(default)]
    pub effect: Option<ChoiceEffect>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Unique within the scene; never `end`.
    pub id: String,
    /// Who talks and/or acts; must be listed in the scene's `cast`.
    pub speaker: CharacterId,
    /// Literal bubble text (<= 60 chars, placeholders per architecture.md). Mutually exclusive with `ctx`.
    #[serde(default)]
    pub text: Option<String>,
    /// Draw a dialogue line for `speaker` in this ctx instead of literal text.
    #[serde(default)]
    pub ctx: Option<Ctx>,
    #[serde(default)]
    pub action: SceneAction,
    /// Expression override for the speaker during this step.
    #[serde(default)]
    pub expr: Option<Expression>,
    /// 0..=3 buttons. With buttons the bubble waits for a click; without, the scene's `advance` decides.
    #[serde(default)]
    pub choices: Vec<Choice>,
    /// Successor when no button is involved (no choices, or skipped); absent = following step; `end` ends.
    #[serde(default)]
    pub next: Option<String>,
    #[serde(default)]
    pub skip_if: Option<StepCond>,
    /// Duration of a silent step (no text/ctx); default per action.
    #[serde(default)]
    pub hold_ms: Option<u32>,
    /// Raise this prop on the prop layer from this step until the next step starts (the subject's own position, or the work-area center when the speaker is off stage).
    #[serde(default)]
    pub prop: Option<ScenePropKind>,
}

/// How a button-less text step moves on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Advance {
    /// After `Typewriter::read_deadline_ms` (cast banter, morning question, harvest).
    #[default]
    Timed,
    /// Waits for a click on the bubble once typed (story chapters, § Câu chuyện). The ignore timeout still
    /// applies to each wait, and ends the show with the scene unfinished.
    Click,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub id: String,
    /// Every actor the scene uses, Giọt included when present. Actors enter on their first step.
    pub cast: Vec<CharacterId>,
    #[serde(default)]
    pub advance: Advance,
    #[serde(rename = "step")]
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneFile {
    #[serde(default, rename = "scene")]
    pub scenes: Vec<Scene>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scenes {
    pub scenes: Vec<Scene>,
}

/// Placeholders allowed in literal `text` besides `{ten}`: `{ly}`/`{muc_tieu}` = own cups today / goal,
/// `{so_ngay}` = days since first meeting; the `visit` scene allows `{nick}` and forbids own counts (a visitor's
/// numbers come from its `visit` ctx lines).
pub fn literal_vars(scene_id: &str) -> &'static [Var] {
    if scene_id == "visit" {
        &[Var::SoNgay, Var::Nick]
    } else {
        &[Var::Ly, Var::MucTieu, Var::SoNgay]
    }
}

impl Scenes {
    /// Parse only; structure is checked by `validate`.
    pub fn parse(text: &str) -> Result<Scenes, String> {
        toml::from_str::<SceneFile>(text).map(|f| Scenes { scenes: f.scenes }).map_err(|e| e.to_string())
    }

    pub fn embedded() -> Result<Scenes, String> {
        Scenes::parse(EMBEDDED_SCENES)
    }

    pub fn get(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }

    /// All structural errors within the scenes: duplicate scene/step ids, step named `end`, dangling `next`, a choice
    /// without `next` on the last step, speakers outside `cast`, ctx not voiced by the speaker, text+ctx both set,
    /// buttons on a silent step, > 3 choices, label > 20 chars, `check_text` failures. Cross-file rules (required
    /// scenes, ctx lines exist, rewards) live in `missing_required` and tests/content_scenes.rs.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        let mut ids = HashSet::new();
        for sc in &self.scenes {
            if !ids.insert(sc.id.as_str()) {
                errs.push(format!("scene {}: duplicate id", sc.id));
            }
            errs.extend(validate_scene(sc).into_iter().map(|e| format!("scene {}: {e}", sc.id)));
        }
        errs
    }

    /// 0.2.0 scene ids the code starts that are absent: `game_invite` and `egg_<name>` for every `EasterEgg`.
    pub fn missing_new(&self) -> Vec<String> {
        std::iter::once(GAME_INVITE_SCENE.to_string()).chain(EasterEgg::ALL.into_iter().map(|e| e.scene_id())).filter(|id| self.get(id).is_none()).collect()
    }

    /// The 0.2.0 scene ids the code starts that are absent: `NEW3_SCENES` (the story chapters of seasons 2 and 3 are checked by `missing_required` through story.toml).
    pub fn missing_new3(&self) -> Vec<String> {
        NEW3_SCENES.iter().filter(|id| self.get(id).is_none()).map(|id| id.to_string()).collect()
    }

    /// Scene ids the code starts that are absent: `REQUIRED_SCENES`, every chapter scene, every anniversary scene.
    pub fn missing_required(&self, story: &Story) -> Vec<String> {
        let wanted = REQUIRED_SCENES.iter().map(|s| s.to_string()).chain(story.chapters.iter().map(|c| c.scene.clone())).chain(ANNIVERSARIES.iter().flat_map(|a| [a.scene.to_string(), a.solo_scene.to_string()]));
        wanted.filter(|id| self.get(id).is_none()).collect()
    }
}

fn validate_scene(sc: &Scene) -> Vec<String> {
    let mut errs = Vec::new();
    if sc.id.is_empty() {
        errs.push("empty id".into());
    }
    if sc.cast.is_empty() || sc.cast.iter().collect::<HashSet<_>>().len() != sc.cast.len() {
        errs.push("cast must be non-empty without duplicates".into());
    }
    if sc.steps.is_empty() {
        errs.push("no steps".into());
    }
    let step_ids: HashSet<&str> = sc.steps.iter().map(|s| s.id.as_str()).collect();
    if step_ids.len() != sc.steps.len() {
        errs.push("duplicate step id".into());
    }
    let resolves = |next: &str| next == END || step_ids.contains(next);
    for (i, st) in sc.steps.iter().enumerate() {
        let mut bad = |e: String| errs.push(format!("step {}: {e}", st.id));
        if st.id.is_empty() || st.id == END {
            bad("id must be non-empty and not \"end\"".into());
        }
        if !sc.cast.contains(&st.speaker) {
            bad(format!("speaker {:?} not in cast", st.speaker));
        }
        if st.text.is_some() && st.ctx.is_some() {
            bad("text and ctx are exclusive".into());
        }
        if let Some(text) = &st.text {
            check_text(text, literal_vars(&sc.id), BUBBLE_MAX_CHARS).into_iter().for_each(&mut bad);
        }
        if let Some(ctx) = st.ctx {
            if !ctx.speakers().contains(&st.speaker) {
                bad(format!("{ctx:?} is not voiced by {:?}", st.speaker));
            }
        }
        if !st.choices.is_empty() && st.text.is_none() && st.ctx.is_none() {
            bad("buttons need text or ctx".into());
        }
        if st.choices.len() > BUBBLE_MAX_CHOICES {
            bad(format!("{} choices > {BUBBLE_MAX_CHOICES}", st.choices.len()));
        }
        if st.next.as_deref().is_some_and(|n| !resolves(n)) {
            bad(format!("next {:?} does not exist", st.next));
        }
        let last = i + 1 == sc.steps.len();
        for c in &st.choices {
            let len = c.label.chars().count();
            if len == 0 || len > BUTTON_LABEL_MAX_CHARS {
                bad(format!("label \"{}\" must be 1..={BUTTON_LABEL_MAX_CHARS} chars", c.label));
            }
            match c.next.as_deref() {
                Some(n) if !resolves(n) => bad(format!("choice \"{}\" -> {n} does not exist", c.label)),
                None if last => bad(format!("choice \"{}\" on the last step needs `next`", c.label)),
                _ => {}
            }
        }
    }
    errs
}

/// Cursor through one scene. Pure; the show executes actions and renders bubbles. Successor rules: `next` (or the
/// pressed choice's `next`) when set, else the following step in file order; `end`, or running past the last step,
/// finishes the run. A scene's completion side effects (`Story::mark_told`, anniversary/level-up bookkeeping) happen
/// only when the run finishes, never when a show is abandoned mid-scene.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneRun {
    pub scene_id: String,
    pub step: usize,
    pub finished: bool,
}

/// Facts the runner needs to evaluate `skip_if`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneEnv {
    pub title_set: bool,
}

impl SceneEnv {
    fn holds(self, cond: StepCond) -> bool {
        match cond {
            StepCond::TitleSet => self.title_set,
        }
    }
}

impl SceneRun {
    /// Starts at the first step not skipped by `skip_if`.
    pub fn start(scene: &Scene, env: SceneEnv) -> SceneRun {
        let mut run = SceneRun { scene_id: scene.id.clone(), step: 0, finished: false };
        run.arrive(scene, (!scene.steps.is_empty()).then_some(0), env);
        run
    }

    pub fn current<'a>(&self, scene: &'a Scene) -> Option<&'a Step> {
        if self.finished {
            None
        } else {
            scene.steps.get(self.step)
        }
    }

    /// Moves past the current step (`choice` = index of the pressed button, if any) and returns that button's effect; without a valid button index the step's own `next` (or the following step) applies.
    pub fn advance(&mut self, scene: &Scene, choice: Option<usize>, env: SceneEnv) -> Option<ChoiceEffect> {
        let step = self.current(scene)?;
        let pressed = choice.and_then(|i| step.choices.get(i));
        let next = match pressed {
            Some(c) => c.next.as_deref(),
            None => step.next.as_deref(),
        };
        let target = successor(scene, self.step, next);
        self.arrive(scene, target, env);
        pressed.and_then(|c| c.effect.clone())
    }

    /// Lands on `target`, following the successors of steps whose `skip_if` holds; `None` finishes the run.
    fn arrive(&mut self, scene: &Scene, mut target: Option<usize>, env: SceneEnv) {
        // Bounded: a cycle of skipped steps in hand-written data would otherwise never end.
        for _ in 0..=scene.steps.len() {
            let Some((i, step)) = target.and_then(|i| scene.steps.get(i).map(|s| (i, s))) else { break };
            if !step.skip_if.is_some_and(|c| env.holds(c)) {
                self.step = i;
                self.finished = false;
                return;
            }
            target = successor(scene, i, step.next.as_deref());
        }
        self.step = scene.steps.len();
        self.finished = true;
    }
}

/// Index named by `next` (`end` or an unknown id finishes), else the following step (none after the last).
fn successor(scene: &Scene, from: usize, next: Option<&str>) -> Option<usize> {
    match next {
        Some(END) => None,
        Some(id) => scene.steps.iter().position(|s| s.id == id),
        None => Some(from + 1).filter(|&i| i < scene.steps.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_samples_are_structurally_valid() {
        let s = Scenes::embedded().expect("scenes.toml parses");
        assert_eq!(s.validate(), Vec::<String>::new());
    }

    #[test]
    fn dangling_next_and_last_choice_without_next_are_errors() {
        let t = r#"
[[scene]]
id = "x"
cast = ["giot"]
[[scene.step]]
id = "a"
speaker = "giot"
text = "Hi"
next = "nowhere"
[[scene.step]]
id = "b"
speaker = "giot"
text = "Bye"
choices = [{ label = "Ok" }]
"#;
        let errs = Scenes::parse(t).unwrap().validate();
        assert_eq!(errs.len(), 2, "{errs:?}");
    }

    const RUNNER: &str = r#"
[[scene]]
id = "runner"
cast = ["giot", "cuc_da"]

[[scene.step]]
id = "ask"
speaker = "giot"
text = "Gọi sao nè?"
skip_if = "title_set"
next = "plant"
choices = [
    { label = "Bạn", effect = { set_title = "bạn" } },
    { label = "Sếp", next = "boss", effect = { set_title = "sếp" } },
]

[[scene.step]]
id = "friend"
speaker = "giot"
text = "Chào bạn nha!"
next = "plant"

[[scene.step]]
id = "boss"
speaker = "giot"
text = "Dạ chào sếp!"

[[scene.step]]
id = "nap"
speaker = "cuc_da"
action = "sleep"
skip_if = "title_set"

[[scene.step]]
id = "plant"
speaker = "giot"
action = "plant_seed"
text = "Mình trồng cây nha!"
choices = [
    { label = "Uống rồi!", effect = "drink", next = "end" },
    { label = "Lát nữa", effect = "later" },
]

[[scene.step]]
id = "bye"
speaker = "giot"
text = "Bye nha"
"#;

    fn runner() -> Scene {
        let scenes = Scenes::parse(RUNNER).expect("runner scene parses");
        assert_eq!(scenes.validate(), Vec::<String>::new());
        scenes.scenes.into_iter().next().expect("one scene")
    }

    const UNSET: SceneEnv = SceneEnv { title_set: false };
    const SET: SceneEnv = SceneEnv { title_set: true };

    fn at(run: &SceneRun, scene: &Scene) -> Option<String> {
        run.current(scene).map(|s| s.id.clone())
    }

    #[test]
    fn choice_without_next_goes_to_the_following_step_and_running_past_the_last_finishes() {
        let sc = runner();
        let mut run = SceneRun::start(&sc, UNSET);
        assert_eq!((run.scene_id.as_str(), at(&run, &sc).as_deref()), ("runner", Some("ask")));
        assert_eq!(run.advance(&sc, Some(0), SET), Some(ChoiceEffect::SetTitle("bạn".into())));
        assert_eq!(at(&run, &sc).as_deref(), Some("friend"));
        assert_eq!(run.advance(&sc, None, SET), None);
        assert_eq!(at(&run, &sc).as_deref(), Some("plant"), "step next jumps");
        assert_eq!(run.advance(&sc, Some(1), SET), Some(ChoiceEffect::Later));
        assert_eq!(at(&run, &sc).as_deref(), Some("bye"));
        assert!(!run.finished);
        assert_eq!(run.advance(&sc, None, SET), None);
        assert!(run.finished, "running past the last step finishes");
        assert_eq!(run.current(&sc), None);
        assert_eq!(run.advance(&sc, Some(0), SET), None, "a finished run stays finished");
        assert!(run.finished);
    }

    #[test]
    fn choice_next_jumps_and_skip_if_is_checked_on_arrival() {
        let sc = runner();
        let mut run = SceneRun::start(&sc, UNSET);
        assert_eq!(run.advance(&sc, Some(1), UNSET), Some(ChoiceEffect::SetTitle("sếp".into())));
        assert_eq!(at(&run, &sc).as_deref(), Some("boss"));
        assert_eq!(run.advance(&sc, None, SET), None);
        assert_eq!(at(&run, &sc).as_deref(), Some("plant"), "nap is skipped once the title is known");

        let mut other = SceneRun::start(&sc, UNSET);
        other.advance(&sc, Some(1), UNSET);
        other.advance(&sc, None, UNSET);
        assert_eq!(at(&other, &sc).as_deref(), Some("nap"), "boss has no next: the following step");
    }

    #[test]
    fn start_skips_to_the_skipped_steps_successor_and_end_finishes() {
        let sc = runner();
        let mut run = SceneRun::start(&sc, SET);
        assert_eq!(at(&run, &sc).as_deref(), Some("plant"), "the title question is skipped via its next");
        assert_eq!(run.advance(&sc, Some(0), SET), Some(ChoiceEffect::Drink));
        assert!(run.finished, "next = end finishes even mid-file");
    }

    #[test]
    fn invalid_button_index_follows_the_step_next() {
        let sc = runner();
        let mut run = SceneRun::start(&sc, UNSET);
        assert_eq!(run.advance(&sc, Some(7), UNSET), None);
        assert_eq!(at(&run, &sc).as_deref(), Some("plant"));
    }

    #[test]
    fn degenerate_scenes_finish_instead_of_hanging() {
        let empty = Scene { id: "empty".into(), cast: vec![CharacterId::Giot], advance: Advance::Timed, steps: Vec::new() };
        assert!(SceneRun::start(&empty, UNSET).finished);

        let looped = Scenes::parse(
            r#"
[[scene]]
id = "loop"
cast = ["giot"]
[[scene.step]]
id = "a"
speaker = "giot"
text = "A"
skip_if = "title_set"
next = "b"
[[scene.step]]
id = "b"
speaker = "giot"
text = "B"
skip_if = "title_set"
next = "a"
"#,
        )
        .expect("loop scene parses");
        let sc = &looped.scenes[0];
        assert!(SceneRun::start(sc, SET).finished);
        let mut run = SceneRun::start(sc, UNSET);
        assert_eq!(at(&run, sc).as_deref(), Some("a"));
        run.advance(sc, None, UNSET);
        run.advance(sc, None, UNSET);
        assert_eq!(at(&run, sc).as_deref(), Some("a"), "an explicit loop is followed while steps are shown");
    }
}
