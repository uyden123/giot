//! A running show: actors, bubbles, scene runner, garden pot and postcard frame by frame; every domain change goes through `world::Core` (rules: architecture.md § Show/director/scene contract).

mod actor;
mod companion;
mod flow;
mod fx;
mod home;
mod input;
mod paper;
mod perform;
mod remark;
mod social;
mod talk;

pub(crate) use companion::Companion;

use crate::achievement;
use crate::activity::{self, ActivityKind};
use crate::ambient::AmbientKind;
use crate::bubble::BubbleStyle;
use crate::cast;
use crate::character::accessory::AccessoryKind;
use crate::character::expression::{Expression, Particle};
use crate::character::giot::GiotCharacter;
use crate::character::{visitor_tint, Character, CharacterId, Region};
use crate::config::GardenCorner;
use crate::demo::DemoMode;
use crate::dialogue::{AppCategory, Ctx};
use crate::easter::{Easter, EasterEgg};
use crate::director::{cast_scene, side_index, CardKind, Opening, ReminderPlan, ShowRequest};
use crate::machine::MachineEvent;
use crate::performance::TrickKind;
use crate::emotion::EmotionEvent;
use crate::entrance::{self, Availability, EntranceEvent, EntranceId, GardenSpot, Phase, Reaction};
use crate::events::{self, EventGate, EventKind};
use crate::frame::{self, Edge, FrameInput, FrameOutput, FrameRequest, LayerId, LayerSpec, MonitorInfo, MouseKind, WindowInfo};
use crate::garden;
use crate::garden_play::{GardenEvent, GardenInput, GardenPlay};
use crate::geom::{PointF, RectF};
use crate::hide_seek::{self, HideOutcome, HideSeek, Peek};
use crate::interaction::{Gesture, Interaction};
use crate::minigame::session::GameSession;
use crate::minigame::{Commentary, GameId, GameInput, GameSetup, Placement, PlayArea};
use crate::physics::PhysicsEvent;
use crate::platform;
use crate::relationship::{unlocked, Feature};
use crate::render::garden::{self as pot_art, PotView};
use crate::render::postcard::{self, PostcardLayout, PostcardSpec};
use crate::render::props::{self, Prop, PropSpec};
use crate::render::text::Fonts;
use crate::scene::{Advance, ChoiceEffect, SceneAction, SceneEnv};
use crate::scheduler::{self, RemindInfo};
use crate::seasonal;
use crate::story::DayMode;
use crate::time::LocalDateTime;
use crate::tuning::{ANNIVERSARIES, EVENT_MAX_MS, GARDEN_WATER_SHOW_MS, HIDE_SEEK_TIMEOUT_MS, SUMMON_IDLE_HIDE_MS};
use crate::world::{Core, DrinkResult, LineExtra};
use actor::{Actor, Driver, Env, Motion, Mover, Style};
use std::collections::VecDeque;
use talk::{Beat, BeatText, Completion, Cursor, Talk, Wait, Who};
use tiny_skia::PixmapMut;

#[cfg(test)]
pub(crate) mod testing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Drank,
    Later,
    Ignored,
}

impl Answer {
    fn reaction(self) -> Reaction {
        match self {
            Answer::Drank => Reaction::Drank,
            Answer::Later => Reaction::Later,
            Answer::Ignored => Reaction::Ignored,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Reminder,
    Summon,
    GardenView,
    Ambient,
    Sitting,
    Story,
    Scene,
    Water,
    Celebrate,
    Game,
    Invite,
    Egg,
    Card,
    Perform,
    Remark,
    Machine,
    Social,
    Demo(DemoMode),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// The reminder's opening: an unanswered end gets the fallback question.
    Main,
    /// The fallback [Uống rồi!] [Lát nữa] bubble itself.
    Fallback,
    /// Scenes after the answer (make-up, harvest) and outside reminders.
    Other,
}

enum Task {
    Script { cursor: Cursor, completion: Completion, role: Role },
    React,
    MakeUp,
    HighFive,
    Leave,
    Water { goodbye: bool },
    Harvest,
    Goodbye,
    Ice,
    Activity(ActivityKind),
    HideSeek,
    Event(EventKind),
    Game(GameId),
    /// Giọt says one line (an announcement) and waits until it is read.
    Line(Ctx),
    Idle(Ctx),
    /// A paper card with its buttons (quests, sticker book, diary, a fun fact).
    Paper(CardKind),
    /// One trick from its first beat to the bow.
    Perform(TrickKind),
}

struct Running {
    task: Task,
    started: bool,
    t0: u64,
    sub: u8,
}

struct BeatRun {
    beat: Beat,
    started: bool,
    bubbles: VecDeque<String>,
    hold_until: u64,
    block_until: u64,
    choice: Option<usize>,
}

struct Pot {
    base: PointF,
    t0: u64,
    sparkle_at: Option<u64>,
    /// Growth position before the cup being watered; eases to the live value once the sparkle starts.
    from_growth: Option<f32>,
    rain_at: Option<u64>,
    butterfly: bool,
    /// A harvest that may not touch `GardenState` (demo, replay) still shows a fresh seed afterwards.
    replanted: bool,
    /// The ripe plant and growth stay drawn from the pick until the next `plant_seed`, though the garden was already harvested.
    picked: Option<(garden::PlantKind, f32)>,
}

/// A minigame on `LayerId::Game` while its session runs.
struct GameRun {
    session: GameSession,
    rect: RectF,
    last_line_ms: u64,
    last_burst: Option<Particle>,
}

/// The balloon Giọt becomes under the mouse wheel.
struct Puff {
    amount: f32,
    /// Notches of the current burst, popped at `WHEEL_POP_NOTCHES`.
    burst: i32,
    last_ms: u64,
    said: bool,
}

/// A scene prop on the prop layer: which one and when its step began.
#[derive(Clone, Copy, Debug)]
struct ScenePropRun {
    kind: crate::scene::ScenePropKind,
    since_ms: u64,
}

struct Card {
    spec: PostcardSpec,
    layout: Option<PostcardLayout>,
    rect: RectF,
    t0: u64,
}

pub struct Show {
    kind: Kind,
    replay: bool,
    trip: bool,
    monitor: MonitorInfo,
    scale: f32,
    now: LocalDateTime,
    now_ms: u64,
    cursor_pos: PointF,
    giot: Option<Actor>,
    other: Option<Actor>,
    entrance: Option<EntranceId>,
    platform: Option<WindowInfo>,
    app: Option<AppCategory>,
    extra: LineExtra,
    windows: Vec<WindowInfo>,
    /// The first frame's window list (it asked for one): spot and platform choices made a frame later read it.
    start_windows: Vec<WindowInfo>,
    tasks: VecDeque<Task>,
    run: Option<Running>,
    beat: Option<BeatRun>,
    main: Option<Talk>,
    transient: Option<Talk>,
    pot: Option<Pot>,
    pot_view: Option<PotView>,
    /// `[garden] scale`: the pot and plant are drawn at `scale * garden_mult`.
    garden_mult: f32,
    garden_play: GardenPlay,
    easter: Easter,
    puff: Option<Puff>,
    game: Option<GameRun>,
    /// The game an accepted invitation starts once its last line is read.
    invited_game: Option<GameId>,
    /// The coworker event this show plays (`ShowRequest::Social`), for its buttons.
    social: Option<crate::coworker::SocialShow>,
    play_game: bool,
    /// Lines announced after the running scene (golden fruit, a secret plant), before the show leaves.
    lines_after_scene: Vec<Ctx>,
    stats_dirty: bool,
    announce_pending: bool,
    event_say_rolled: bool,
    event_said: bool,
    /// Bubbles of the stretch line still to show after the current one.
    stretch_rest: VecDeque<String>,
    card: Option<Card>,
    paper: Option<paper::Paper>,
    /// `GardenState::giant_position` as of the last frame: the pot's layer rect and hit tests grow with it.
    giant_pos: f32,
    /// Giọt's house beside the pot, and who is at home.
    home: Option<home::Home>,
    /// The prop a scene step raised (`ScenePropKind`), until the next step starts.
    scene_prop: Option<ScenePropRun>,
    trash: Option<PointF>,
    answer: Option<Answer>,
    result: DrinkResult,
    after: VecDeque<Task>,
    flagged_goodbye: bool,
    made_up_played: bool,
    interaction: Interaction,
    last_touch_ms: u64,
    thrown: bool,
    water_say: Ctx,
    celebrate_line: Ctx,
    reward: Option<AccessoryKind>,
    visitor_accessory: Option<AccessoryKind>,
    nag: bool,
    request: FrameRequest,
    started_ms: u64,
}

/// Used only when the shell reports no monitor at all.
fn fallback_monitor() -> MonitorInfo {
    MonitorInfo::new(RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(0.0, 0.0, 1920.0, 1040.0), 96)
}

fn stage_scale(m: &MonitorInfo, user: f32) -> f32 {
    let s = m.scale(user);
    if s.is_finite() && s > 0.0 {
        s
    } else {
        1.0
    }
}

fn standard_choices(joke: bool) -> Vec<(String, Option<ChoiceEffect>)> {
    let mut c = vec![("Uống rồi!".to_string(), Some(ChoiceEffect::Drink)), ("Lát nữa".to_string(), Some(ChoiceEffect::Later))];
    if joke {
        c.push(("Trà sữa tính hông?".to_string(), Some(ChoiceEffect::TeaChosen)));
    }
    c
}

/// Default hold of a silent step and how long an action blocks a step with text (§ Scene actions).
fn action_ms(action: SceneAction) -> u64 {
    match action {
        SceneAction::None | SceneAction::Enter => 0,
        SceneAction::Exit | SceneAction::Hug => 1_200,
        SceneAction::Jump => 800,
        SceneAction::Cry | SceneAction::Tremble | SceneAction::LookAround | SceneAction::Sleep | SceneAction::PlantSeed => 1_500,
        SceneAction::HighFive | SceneAction::Pant | SceneAction::Wave | SceneAction::Sit | SceneAction::Clap => 1_000,
        SceneAction::Chase => 6_000,
        SceneAction::Melt | SceneAction::Explore => 3_000,
        SceneAction::Rain | SceneAction::Harvest => 2_500,
        SceneAction::ShowGarden | SceneAction::HideGarden | SceneAction::ShowPostcard | SceneAction::HidePostcard => 500,
        SceneAction::Water | SceneAction::Gift | SceneAction::Stretch | SceneAction::Dance => 2_000,
        SceneAction::Spin | SceneAction::Sparkle => 1_000,
        SceneAction::Giggle | SceneAction::Blush => 1_500,
        SceneAction::Bonk
        | SceneAction::Fertilize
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
        | SceneAction::ShowSeed
        | SceneAction::Shop
        | SceneAction::OpenPack
        | SceneAction::Carry
        | SceneAction::PotShine
        | SceneAction::Cheer
        | SceneAction::ShowFruit
        | SceneAction::ReadNote
        | SceneAction::Focus => fx::duration_ms(action),
    }
}

/// What Giọt does while she says a machine line: perks up when the charger goes in, trembles off the charger or at a dying
/// battery, pants at a low one or a machine that has run for hours, cheers a full one, waves good morning, looks around many screens.
fn machine_action(event: MachineEvent) -> SceneAction {
    match event {
        MachineEvent::PluggedIn => SceneAction::Sparkle,
        MachineEvent::Unplugged | MachineEvent::BatteryCritical => SceneAction::Tremble,
        MachineEvent::WorkingLate => SceneAction::Stretch,
        MachineEvent::BatteryLow | MachineEvent::LongUptime => SceneAction::Pant,
        MachineEvent::BatteryFull => SceneAction::Cheer,
        MachineEvent::EarlyStart => SceneAction::Wave,
        MachineEvent::ManyMonitors => SceneAction::LookAround,
    }
}

/// Entrances that end with Giọt standing on the work-area floor, for shows built around her feet (`fx`): remarks and coworker
/// shows (a neighbor's visit has its own scene). Coming home from a visit, she comes running in from the side.
fn staged_entrances(request: &ShowRequest, taskbar: Edge) -> Option<Vec<EntranceId>> {
    use crate::coworker::SocialShow;
    let mut grounded = vec![EntranceId::BounceIn, EntranceId::RollIn, EntranceId::DripDown, EntranceId::Teleport, EntranceId::TumbleIn, EntranceId::CannonPop];
    if taskbar == Edge::Bottom {
        grounded.push(EntranceId::RiseTaskbar);
    }
    match request {
        ShowRequest::Remark => Some(grounded),
        ShowRequest::Social(SocialShow::VisitIn { .. }) => None,
        ShowRequest::Social(SocialShow::VisitHome { .. }) => Some(vec![EntranceId::TumbleIn, EntranceId::RollIn, EntranceId::BounceIn]),
        ShowRequest::Social(_) => Some(grounded),
        _ => None,
    }
}

/// Actions whose motion must finish before the step moves on, even when it has text.
fn blocking(action: SceneAction) -> bool {
    matches!(action, SceneAction::Chase | SceneAction::Explore | SceneAction::Exit | SceneAction::Melt | SceneAction::RunOff | SceneAction::Fertilize)
}

impl Show {
    fn blank(kind: Kind, replay: bool, monitor: MonitorInfo, scale: f32, input: &FrameInput) -> Show {
        Show {
            kind,
            replay,
            trip: false,
            monitor,
            scale,
            now: input.now,
            now_ms: input.mono_ms,
            cursor_pos: input.cursor,
            giot: None,
            other: None,
            entrance: None,
            platform: None,
            app: input.app,
            extra: LineExtra { app: input.app, ..LineExtra::default() },
            windows: input.windows.clone().unwrap_or_default(),
            start_windows: input.windows.clone().unwrap_or_default(),
            tasks: VecDeque::new(),
            run: None,
            beat: None,
            main: None,
            transient: None,
            pot: None,
            pot_view: None,
            garden_mult: 1.0,
            garden_play: GardenPlay::new(u64::from(input.mono_ms as u32) ^ 0x6A09_E667),
            easter: Easter::new(),
            puff: None,
            game: None,
            invited_game: None,
            social: None,
            play_game: false,
            lines_after_scene: Vec::new(),
            stats_dirty: false,
            announce_pending: false,
            event_say_rolled: false,
            event_said: false,
            stretch_rest: VecDeque::new(),
            card: None,
            paper: None,
            giant_pos: 0.0,
            home: None,
            scene_prop: None,
            trash: None,
            answer: None,
            result: DrinkResult::default(),
            after: VecDeque::new(),
            flagged_goodbye: false,
            made_up_played: false,
            interaction: Interaction::new(),
            last_touch_ms: input.mono_ms,
            thrown: false,
            water_say: Ctx::GardenWater,
            celebrate_line: Ctx::Drank,
            reward: None,
            visitor_accessory: None,
            nag: false,
            request: FrameRequest::default(),
            started_ms: input.mono_ms,
        }
    }

    /// Resolves a request on its first frame (draws nothing): stage monitor, entrance, platform, opening, appearance bookkeeping.
    pub(crate) fn start(request: ShowRequest, core: &mut Core, input: &FrameInput) -> Show {
        let now = input.now;
        let today = now.date;
        let monitor = frame::monitor_at(&input.monitors, input.cursor).unwrap_or_else(fallback_monitor);
        let scale = stage_scale(&monitor, core.cfg.character.scale);
        let replay = matches!(request, ShowRequest::Story { replay: true, .. }) || core.demo.is_some();
        let kind = match &request {
            ShowRequest::Reminder(_) => Kind::Reminder,
            ShowRequest::Summon => Kind::Summon,
            ShowRequest::GardenView => Kind::GardenView,
            ShowRequest::Ambient(_) => Kind::Ambient,
            ShowRequest::SittingAlert => Kind::Sitting,
            ShowRequest::Story { .. } => Kind::Story,
            ShowRequest::Scene(_) => Kind::Scene,
            ShowRequest::WaterAfterDrink => Kind::Water,
            ShowRequest::Celebrate { .. } => Kind::Celebrate,
            ShowRequest::Demo(mode) => Kind::Demo(*mode),
            ShowRequest::Minigame(_) => Kind::Game,
            ShowRequest::GameInvite => Kind::Invite,
            ShowRequest::Egg(_) => Kind::Egg,
            ShowRequest::PomodoroBreak { .. } => Kind::Reminder,
            ShowRequest::Card(_) => Kind::Card,
            ShowRequest::Perform(_) => Kind::Perform,
            ShowRequest::Remark => Kind::Remark,
            ShowRequest::Machine(_) => Kind::Machine,
            ShowRequest::Social(_) => Kind::Social,
        };
        let mut show = Show::blank(kind, replay, monitor, scale, input);
        show.garden_mult = core.cfg.garden.scale;
        let (gw, gh) = core.giot.logical_size();
        let actor = (gw * scale, gh * scale);
        show.platform = platform::choose_platform(&show.windows, monitor.work, actor);
        let has_foreground = input.foreground.is_some_and(|w| w.visible && !w.minimized && !w.maximized);
        let av = Availability { level: core.level(), now, has_foreground_window: has_foreground, has_platform: show.platform.is_some() };
        let open = entrance::available(&av, &core.cfg.character.entrances);
        show.entrance = match &request {
            ShowRequest::Demo(DemoMode::Entrance(id)) => Some(*id),
            other => match staged_entrances(other, monitor.taskbar) {
                // A staged show plays around Giọt's feet: she comes in a way that ends standing on the floor, when the config lets her.
                Some(fitting) => {
                    let grounded: Vec<EntranceId> = open.iter().copied().filter(|id| fitting.contains(id)).collect();
                    entrance::pick(if grounded.is_empty() { &open } else { &grounded }, core.last_entrance, &mut core.rng)
                }
                None => entrance::pick(&open, core.last_entrance, &mut core.rng),
            },
        };
        let live = !replay;
        let appears = !matches!(request, ShowRequest::Story { replay: true, .. });
        if live && appears {
            core.memory.touch(today);
            core.memory.emotion.begin_show();
            core.save();
        }
        let sound = core.cfg.behavior.sound && matches!(request, ShowRequest::Reminder(_) | ShowRequest::PomodoroBreak { .. } | ShowRequest::Summon);
        if sound {
            core.effects.push(crate::frame::Effect::PlaySound(crate::frame::SoundId::Bloop));
        }
        match request {
            ShowRequest::Reminder(info) => show.start_reminder(info, core),
            ShowRequest::PomodoroBreak { long_break } => {
                let info = RemindInfo { nag: 0, welcome_back: false, last_of_shift: false };
                let plan = ReminderPlan { opening: Opening::Pomodoro { long_break }, recall: None, team: None, joke_button: false };
                show.begin_reminder(info, plan, core);
            }
            ShowRequest::Summon | ShowRequest::GardenView => {
                let trip = core.is_trip_day(today);
                show.trip = trip;
                show.show_pot(core);
                if trip && kind == Kind::Summon {
                    show.show_card(core);
                }
                let ctx = if trip {
                    Ctx::IceKeeper
                } else if kind == Kind::Summon {
                    Ctx::Summon
                } else if core.cfg.garden.enabled && core.memory.garden.drooping() {
                    Ctx::GardenDroop
                } else {
                    Ctx::GardenView
                };
                show.tasks.push_back(Task::Idle(ctx));
                let tell_fact = live && kind == Kind::Summon && !trip && core.cfg.facts.enabled && u32::from(core.memory.today.facts_told) < core.cfg.facts.per_day && core.director.chance(SUMMON_FACT_CHANCE);
                if tell_fact {
                    show.tasks.push_back(Task::Paper(CardKind::Fact));
                }
                show.tasks.push_back(Task::Leave);
            }
            ShowRequest::SittingAlert => show.tasks.push_back(Task::Activity(ActivityKind::Stretch)),
            ShowRequest::Ambient(kind) => {
                if live {
                    core.memory.today.ambient_done = core.memory.today.ambient_done.saturating_add(1);
                    if kind == AmbientKind::HideSeek {
                        core.memory.today.hide_done = true;
                    }
                }
                let task = match kind {
                    AmbientKind::HideSeek => Task::HideSeek,
                    AmbientKind::Activity(k) => Task::Activity(k),
                    AmbientKind::Event(k) => show.checked_event(k, core),
                };
                show.tasks.push_back(task);
            }
            ShowRequest::Story { chapter, replay } => {
                show.trip = core.story.chapter(chapter).is_some_and(|c| c.day_mode == Some(DayMode::Trip));
                let scene = core.story.chapter(chapter).map_or_else(|| format!("story_{chapter}"), |c| c.scene.clone());
                let completion = if replay { Completion::None } else { Completion::Chapter(chapter) };
                show.reward = core.story.chapter(chapter).and_then(|c| c.rewards.first().copied());
                show.push_scene(&scene, completion, Role::Other, core);
                show.tasks.push_back(Task::Leave);
            }
            ShowRequest::Scene(id) => {
                if id == cast_scene(CharacterId::CucDa, 0) && live {
                    core.memory.cast.cuc_da_last = Some(today);
                    core.memory.today.ambient_done = core.memory.today.ambient_done.saturating_add(1);
                }
                if let Some(who) = CharacterId::NEW_CAST.into_iter().find(|who| crate::cast::rules::scene_ids(*who).is_some_and(|ids| ids.contains(&id.as_str()))) {
                    if live {
                        core.note_side_visit(who, today);
                        core.memory.today.ambient_done = core.memory.today.ambient_done.saturating_add(1);
                    }
                    core.memory.meet(who);
                }
                if id == "visit" {
                    show.pick_visitor(core);
                }
                let completion = scene_completion(&id, core);
                show.push_scene(&id, completion, Role::Other, core);
                show.tasks.push_back(Task::Leave);
            }
            ShowRequest::WaterAfterDrink => show.tasks.push_back(Task::Water { goodbye: false }),
            ShowRequest::Celebrate { goal_reached, made_up } => {
                show.celebrate_line = if goal_reached { Ctx::GoalReached } else { Ctx::Drank };
                show.stats_dirty = true;
                let in_shift = matches!(scheduler::work_phase(&core.cfg.schedule, now), scheduler::WorkPhase::Working | scheduler::WorkPhase::Lunch);
                let goodbye = live && in_shift && scheduler::is_last_of_shift(&core.cfg.schedule, now) && !core.memory.today.end_of_day_done;
                if made_up {
                    show.tasks.push_back(Task::MakeUp);
                }
                show.tasks.push_back(Task::Activity(ActivityKind::Celebrate));
                show.queue_after_drink(core, goodbye, core.cfg.garden.enabled && core.memory.garden.ready_to_harvest());
            }
            ShowRequest::Demo(mode) => show.start_demo(mode, core),
            ShowRequest::Minigame(id) => {
                show.extra.game = Some(id);
                show.tasks.extend([Task::Game(id), Task::Leave]);
            }
            ShowRequest::GameInvite => {
                let level = core.level();
                let playable: Vec<GameId> = GameId::ALL.into_iter().filter(|g| g.min_level() <= level).collect();
                show.invited_game = core.rng.choice(playable);
                show.extra.game = show.invited_game;
                if live {
                    core.memory.today.game_invites = core.memory.today.game_invites.saturating_add(1);
                    core.memory.today.ambient_done = core.memory.today.ambient_done.saturating_add(1);
                    core.save();
                }
                show.push_scene("game_invite", Completion::None, Role::Other, core);
                show.tasks.push_back(Task::Leave);
            }
            ShowRequest::Egg(egg) => {
                show.push_scene(&egg.scene_id(), Completion::Egg(egg), Role::Other, core);
                show.tasks.push_back(Task::Leave);
            }
            ShowRequest::Card(card) => show.start_card(card, core),
            ShowRequest::Perform(trick) => show.start_perform(trick, core),
            ShowRequest::Remark => {
                let first = core.remarks.pop_front();
                show.celebrate_line = first.as_ref().map_or(Ctx::UpdateFound, |r| r.ctx);
                show.extra.number = first.as_ref().and_then(|r| r.extra.number);
                show.extra.number2 = first.as_ref().and_then(|r| r.extra.number2);
                show.stats_dirty = true;
                match first {
                    Some(r) => {
                        show.push_script(Cursor::beats(remark::beats(&r)), Completion::None, Role::Other);
                        show.tasks.push_back(Task::Leave);
                    }
                    None => show.tasks.extend([Task::Activity(ActivityKind::Celebrate), Task::Leave]),
                }
            }
            ShowRequest::Machine(event) => show.start_machine(event, core),
            ShowRequest::Social(event) => show.start_social(event, core, live),
        }
        // A reminder that comes while Giọt is over at a coworker's ends the visit: Giọt runs home first.
        if show.kind == Kind::Reminder && live {
            if let Some((host, _)) = core.cowork.away.take() {
                let line = format!("Giọt vừa chạy từ chỗ {host} về nè, tới giờ uống nước rồi!");
                let back = social::say(&line, SceneAction::Jump, Some(Expression::Happy));
                show.tasks.push_front(Task::Script { cursor: Cursor::beats(vec![back]), completion: Completion::None, role: Role::Other });
            }
        }
        show
    }

    /// A machine remark: Giọt pops in, says one `machine_say` line (the number the line wants in `{ly}`) with a pose that fits it, and leaves.
    fn start_machine(&mut self, event: MachineEvent, core: &mut Core) {
        let (now, machine) = (self.now, core.machine_state);
        self.extra.machine = Some(event);
        self.extra.number = match event {
            MachineEvent::BatteryLow | MachineEvent::BatteryCritical | MachineEvent::BatteryFull => machine.battery.map(|b| u32::from(b.percent)),
            MachineEvent::WorkingLate => Some(u32::from(now.time.minutes().saturating_sub(core.cfg.schedule.end.minutes()))),
            MachineEvent::LongUptime => Some(machine.uptime_hours),
            MachineEvent::ManyMonitors => Some(u32::from(machine.monitors)),
            MachineEvent::PluggedIn | MachineEvent::Unplugged | MachineEvent::EarlyStart => None,
        };
        let beat = Beat { action: machine_action(event), ..Beat::line(CharacterId::Giot, Ctx::MachineSay) };
        self.push_script(Cursor::beats(vec![beat]), Completion::None, Role::Other);
        self.tasks.push_back(Task::Leave);
    }

    /// An ambient event only plays where its table row allows (season, window top, real taskbar); otherwise another allowed one, else a yawn.
    fn checked_event(&mut self, kind: EventKind, core: &mut Core) -> Task {
        let picked = if core.demo.is_some() {
            Some(kind)
        } else {
            let gate = EventGate {
                level: core.level(),
                date: self.now.date,
                season: seasonal::flags(self.now.date),
                has_platform: self.platform.is_some(),
                has_taskbar: !self.monitor.taskbar_autohide,
            };
            if events::available(&gate).contains(&kind) {
                Some(kind)
            } else {
                events::pick(&gate, core.last_event, &mut core.rng)
            }
        };
        let Some(kind) = picked else { return Task::Activity(ActivityKind::Yawn) };
        core.last_event = Some(kind);
        self.extra.event = Some(kind);
        Task::Event(kind)
    }

    fn start_reminder(&mut self, info: RemindInfo, core: &mut Core) {
        let (now, mono) = (self.now, self.now_ms);
        let plan = core.plan_reminder(info, now, mono);
        self.begin_reminder(info, plan, core);
    }

    /// Marks the reminder shown (the scheduler waits for its answer) and opens it with `plan`.
    fn begin_reminder(&mut self, info: RemindInfo, plan: ReminderPlan, core: &mut Core) {
        let today = self.now.date;
        self.flagged_goodbye = info.last_of_shift;
        self.nag = info.nag > 0;
        if !self.replay {
            core.memory.scheduler.on_shown(self.now);
            core.save();
            core.effects.push(crate::frame::Effect::UpdateTray);
        }
        self.open(plan, core, today);
    }

    fn open(&mut self, plan: ReminderPlan, core: &mut Core, today: crate::time::Date) {
        let live = !self.replay;
        let question = |show: &Show, team: Option<Ctx>| show.question_beat(team, plan.joke_button);
        match plan.opening {
            Opening::Postcard => {
                self.trip = true;
                self.show_card(core);
                let strip = Beat { who: Who::Card, text: BeatText::Bubbles(vec![String::new()]), choices: standard_choices(false), ..Beat::line(CharacterId::Giot, Ctx::Remind) };
                self.push_script(Cursor::beats(vec![strip]), Completion::None, Role::Fallback);
            }
            Opening::Chapter(n) => {
                let chapter = core.story.chapter(n).cloned();
                self.trip = chapter.as_ref().is_some_and(|c| c.day_mode == Some(DayMode::Trip));
                self.reward = chapter.as_ref().and_then(|c| c.rewards.first().copied());
                let scene = chapter.map_or_else(|| format!("story_{n}"), |c| c.scene);
                self.push_scene(&scene, Completion::Chapter(n), Role::Main, core);
            }
            Opening::Anniversary(days) => {
                let anniversary = ANNIVERSARIES.iter().find(|a| a.days == days);
                self.reward = anniversary.map(|a| a.gift);
                let scene = anniversary.map_or("anniversary_7_solo", |a| a.scene_for(core.may_me_introduced()));
                self.push_scene(scene, Completion::Anniversary(days), Role::Main, core);
            }
            Opening::LevelUp(level) => {
                if live {
                    core.feel(EmotionEvent::LevelUp, self.now, self.now_ms);
                }
                self.push_scene(&format!("level_up_{level}"), Completion::LevelUp(level), Role::Main, core);
            }
            Opening::Opener(ctx) => {
                if live && matches!(ctx, Ctx::AbsentDays | Ctx::Monday) {
                    core.memory.today.opener_shown = true;
                }
                let mut beats = if ctx == Ctx::AbsentDays {
                    let mut joy = Beat::line(CharacterId::Giot, Ctx::AbsentDays);
                    joy.expr = Some(Expression::Elated);
                    joy.action = SceneAction::Jump;
                    vec![Beat::line(CharacterId::Giot, Ctx::AbsentWorry), joy]
                } else {
                    vec![Beat::line(CharacterId::Giot, ctx)]
                };
                beats.push(question(self, None));
                self.push_script(Cursor::beats(beats), Completion::None, Role::Fallback);
            }
            Opening::MorningAsk => {
                if live {
                    core.memory.today.morning_asked = true;
                }
                self.push_scene("morning_ask", Completion::None, Role::Main, core);
            }
            Opening::Cast(who) => {
                let visits = side_index(who).map_or(0, |i| core.cast_facts(self.now).side_visits[i]);
                if live {
                    match who {
                        CharacterId::CucDa => core.memory.cast.cuc_da_last = Some(today),
                        CharacterId::TraSua => core.memory.cast.tra_sua_last = Some(today),
                        newer => {
                            core.note_side_visit(newer, today);
                            core.memory.meet(newer);
                        }
                    }
                }
                self.push_scene(cast_scene(who, visits), Completion::None, Role::Main, core);
            }
            Opening::Pomodoro { long_break } => {
                self.extra.number = Some(core.memory.pomodoro.rounds_today);
                let mut beats = vec![Beat::line(CharacterId::Giot, Ctx::PomoDone), Beat::line(CharacterId::Giot, Ctx::PomoBreak)];
                if long_break {
                    beats.push(Beat { action: SceneAction::Stretch, ..Beat::line(CharacterId::Giot, Ctx::PomoStretch) });
                }
                beats.push(question(self, None));
                self.push_script(Cursor::beats(beats), Completion::None, Role::Fallback);
            }
            Opening::Visit => {
                if self.pick_visitor(core) {
                    if live {
                        core.memory.today.visits = core.memory.today.visits.saturating_add(1);
                        core.quest_event(crate::quests::QuestMetric::Visits, 1, today);
                    }
                    self.push_scene("visit", Completion::None, Role::Main, core);
                } else {
                    let q = question(self, None);
                    self.push_script(Cursor::beats(vec![q]), Completion::None, Role::Fallback);
                }
            }
            Opening::Quiz => {
                let picked = core.quiz.pick(&core.memory.quiz, core.level(), &mut core.rng).cloned();
                let mut beats = Vec::new();
                if let Some(q) = picked {
                    beats.push(Beat::line(CharacterId::Giot, Ctx::QuizIntro));
                    let text = core.literal(&q.text, today, &self.extra);
                    let choices = q.choices.iter().map(|c| (c.clone(), None)).collect();
                    beats.push(Beat { text: BeatText::Bubbles(text), choices, quiz: Some(q.id.clone()), ..Beat::line(CharacterId::Giot, Ctx::QuizIntro) });
                }
                beats.push(question(self, None));
                self.push_script(Cursor::beats(beats), Completion::None, Role::Fallback);
            }
            Opening::Regular => {
                let mut beats = Vec::new();
                if let Some(recall) = plan.recall {
                    beats.push(Beat::line(CharacterId::Giot, recall));
                }
                beats.push(question(self, plan.team));
                self.push_script(Cursor::beats(beats), Completion::None, Role::Fallback);
            }
        }
    }

    fn start_demo(&mut self, mode: DemoMode, core: &mut Core) {
        match mode {
            DemoMode::Entrance(_) | DemoMode::AllEntrances => {
                let q = self.question_beat(None, false);
                self.push_script(Cursor::beats(vec![q]), Completion::None, Role::Fallback);
            }
            DemoMode::Lan => {
                self.pick_visitor(core);
                self.push_scene("visit", Completion::None, Role::Other, core);
                let q = self.question_beat(Some(Ctx::Team), false);
                self.push_script(Cursor::beats(vec![q]), Completion::None, Role::Fallback);
            }
            DemoMode::Garden => {
                self.show_pot(core);
                self.tasks.extend([Task::Idle(Ctx::GardenView), Task::Harvest]);
            }
            _ => {
                self.show_pot(core);
                self.tasks.extend([Task::Idle(Ctx::Summon), Task::Leave]);
            }
        }
    }

    fn question_beat(&self, team: Option<Ctx>, joke: bool) -> Beat {
        let who = if self.trip { CharacterId::CucDa } else { CharacterId::Giot };
        Beat { who: Who::Actor(who), text: BeatText::Question { team }, choices: standard_choices(joke), ..Beat::line(who, Ctx::Remind) }
    }

    fn push_script(&mut self, cursor: Cursor, completion: Completion, role: Role) {
        self.tasks.push_back(Task::Script { cursor, completion, role });
    }

    fn push_scene(&mut self, id: &str, completion: Completion, role: Role, core: &Core) {
        let env = SceneEnv { title_set: !core.memory.profile.title.is_empty() };
        match core.scenes.get(id) {
            Some(scene) => self.push_script(Cursor::scene(scene, env), completion, role),
            None => {
                let q = self.question_beat(None, false);
                self.push_script(Cursor::beats(vec![q]), Completion::None, Role::Fallback);
            }
        }
    }

    fn pick_visitor(&mut self, core: &mut Core) -> bool {
        let neighbors = if core.neighbors.is_empty() { crate::lan::demo_neighbors(self.now_ms) } else { core.neighbors.clone() };
        let real = !core.neighbors.is_empty() || core.demo.is_some();
        let Some(n) = neighbors.pick_visitor(&mut core.rng).filter(|_| real) else { return false };
        self.extra.nick = Some(n.packet.nick.clone());
        self.extra.visitor = Some((n.packet.cups, n.packet.goal));
        self.visitor_accessory = n.packet.accessory;
        true
    }

    fn show_pot(&mut self, core: &mut Core) {
        if self.pot.is_none() && core.cfg.garden.enabled {
            let base = pot_base(&self.monitor, core.cfg.garden.corner, self.pot_px());
            self.garden_play.reset();
            self.pot = Some(Pot { base, t0: self.now_ms, sparkle_at: None, from_growth: None, rain_at: None, butterfly: core.rng.f32() < 0.3, replanted: false, picked: None });
            self.show_home(core, base);
        }
    }

    fn show_card(&mut self, core: &mut Core) {
        if self.card.is_some() {
            return;
        }
        let mut lines = core.line(CharacterId::Giot, Ctx::Postcard, self.now, &self.extra, self.replay);
        lines.truncate(3);
        let (w, h) = postcard::logical_size();
        let (w, h) = (w * self.scale, h * self.scale);
        let work = self.monitor.work;
        let left = (work.left + (work.width() - w) * 0.5).round();
        let top = (work.bottom - h - 16.0 * self.scale).round().max(work.top);
        self.card = Some(Card { spec: PostcardSpec { lines, seed: core.rng.u32(..) }, layout: None, rect: RectF::from_xywh(left, top, w.ceil(), h.ceil()), t0: self.now_ms });
    }

    fn garden_spot(&self) -> Option<GardenSpot> {
        let pot = self.pot.as_ref()?;
        let left = pot.base.x > self.monitor.work.center().x;
        Some(GardenSpot { pot: self.pot_bounds(pot.base, self.giant_pos), stand: pot_art::watering_spot_on(pot.base, self.pot_px(), left) })
    }

    /// The Garden layer rect: the pot box, taller for a giant plant (capped by the work area's height).
    fn pot_bounds(&self, base: PointF, giant: f32) -> RectF {
        pot_art::bounds_giant(base, self.pot_px(), giant, self.monitor.work.height())
    }

    /// Physical px per logical px of the pot and plant: the stage scale times `[garden] scale`.
    fn pot_px(&self) -> f32 {
        self.scale * self.garden_mult
    }

    /// New appearance of an actor: the gesture recognizers start clean at this stage scale.
    fn reset_interaction(&mut self) {
        self.interaction.reset();
        self.interaction.set_scale(self.scale);
        self.easter.reset();
        self.puff = None;
    }

    fn env<'a>(&'a self, input: &'a FrameInput, level: u8) -> Env<'a> {
        Env {
            monitor: &self.monitor,
            scale: self.scale,
            cursor: input.cursor,
            now: input.now,
            mono_ms: input.mono_ms,
            dt: input.dt,
            level,
            foreground: input.foreground.as_ref(),
            windows: &self.windows,
            tracked: input.tracked.as_ref().map(|t| t.info.as_ref()),
            platform: self.platform.as_ref(),
            garden: self.garden_spot(),
            land_on_windows: unlocked(Feature::WindowPlay, level),
        }
    }

    /// A Giọt actor running an entrance, activity or hide-and-seek; `at` = start from these feet (`create_at`).
    fn new_giot(&self, core: &mut Core, input: &FrameInput, mover: Mover, at: Option<PointF>) -> Actor {
        let level = core.level();
        let mut env = self.env(input, level);
        if env.windows.is_empty() {
            env.windows = &self.start_windows;
        }
        let plump = core.plumpness(self.now);
        let scale = self.scale;
        let art: &dyn Character = &*core.giot;
        let (lw, lh) = art.logical_size();
        let body = |pose, feet| art.anchors(feet, &crate::character::DrawParams::plain(pose, scale, plump));
        let ctx = entrance::EntranceCtx {
            monitor: env.monitor,
            scale,
            actor: (lw * scale, lh * scale),
            cursor: env.cursor,
            now: env.now,
            mono_ms: env.mono_ms,
            level,
            foreground: env.foreground,
            windows: env.windows,
            tracked: env.tracked,
            platform: env.platform,
            garden: env.garden,
            body: &body,
        };
        let rng = &mut core.rng;
        let (e, limit): (Box<dyn entrance::Entrance>, Option<u64>) = match mover {
            Mover::Entrance(id) => (entrance::create(id, &ctx, rng), None),
            Mover::Activity(kind) => {
                let e = match at {
                    Some(feet) => activity::create_at(kind, &ctx, rng, feet),
                    None => activity::create(kind, &ctx, rng),
                };
                (e, Some(activity::max_duration_ms(kind)))
            }
            Mover::Event(kind) => (events::create(kind, &ctx, rng), Some(EVENT_MAX_MS + 2_000)),
            Mover::HideSeek => {
                let spot = hide_seek::choose_spot(env.windows, env.monitor.work, ctx.actor, rng);
                let peek = if rng.bool() { Peek::Eye } else { Peek::Hand };
                (Box::new(HideSeek::new(spot, peek, &ctx)), Some(HIDE_SEEK_TIMEOUT_MS + 15_000))
            }
        };
        let feet = at.unwrap_or(input.cursor);
        let mut a = Actor::new(CharacterId::Giot, None, Driver::Script { e, mover, started_ms: input.mono_ms, limit_ms: limit }, feet, input.mono_ms, &mut core.rng);
        a.accessories = core.worn(self.now.date);
        a.plumpness = plump;
        a.shiny = core.memory.today.shiny;
        a
    }

    fn enter_giot(&mut self, core: &mut Core, input: &FrameInput) {
        let id = self.entrance.unwrap_or(EntranceId::PeekSide);
        core.last_entrance = Some(id);
        self.giot = Some(self.new_giot(core, input, Mover::Entrance(id), None));
        self.reset_interaction();
    }

    fn start_activity(&mut self, kind: ActivityKind, core: &mut Core, input: &FrameInput, at: Option<PointF>) {
        self.giot = Some(self.new_giot(core, input, Mover::Activity(kind), at));
        self.reset_interaction();
    }

    /// Where a cast member stands: beside Giọt toward the screen interior, or Mây Mẹ floating above.
    fn cast_spot(&self, id: CharacterId, size: (f32, f32)) -> PointF {
        let work = self.monitor.work;
        let giot = self.giot.as_ref().filter(|g| !g.gone()).and_then(|g| g.frame.as_ref().map(|f| (f.feet, f.head_top, f.hits.bounds())));
        let (x, head_y) = match giot {
            Some((feet, head, _)) => {
                let side = if feet.x > work.center().x { -1.0 } else { 1.0 };
                let gap = if id == CharacterId::MayMe { 0.0 } else { side * size.0 * 1.3 };
                (feet.x + gap, head.y)
            }
            None => (work.left + work.width() * 0.68, work.bottom - size.1),
        };
        let half = size.0 * 0.5;
        let x = x.clamp(work.left + half, (work.right - half).max(work.left + half));
        let y = if id == CharacterId::MayMe { (head_y - MAY_ME_FLOAT * self.scale).clamp(work.top + size.1, work.bottom) } else { work.bottom };
        PointF::new(x, y)
    }

    /// The cast member or visitor arrives its own way (§ Scene runner).
    fn enter_other(&mut self, id: CharacterId, core: &mut Core) {
        let art: Option<Box<dyn Character>> = match id {
            CharacterId::Visitor => Some(Box::new(GiotCharacter::new())),
            other => cast::create(other),
        };
        let Some(art) = art else { return };
        let (lw, lh) = art.logical_size();
        let size = (lw * self.scale, lh * self.scale);
        let to = self.cast_spot(id, size);
        let work = self.monitor.work;
        let from_left = to.x > work.center().x;
        let offscreen_x = if from_left { work.left - size.0 } else { work.right + size.0 };
        let (from, style, dur) = match id {
            CharacterId::MayMe => (PointF::new(to.x, work.top - size.1), Style::Float, 1_400),
            CharacterId::CucDa => (PointF::new(offscreen_x, to.y), Style::Hop, 1_100),
            _ => (PointF::new(offscreen_x, to.y), Style::Slide, 900),
        };
        let motion = Motion { from, to, start_ms: self.now_ms, dur_ms: dur, style };
        let mut a = Actor::new(id, Some(art), Driver::Motion(motion), from, self.now_ms, &mut core.rng);
        a.expr_default = cast::default_expression(id).or((id == CharacterId::Visitor).then_some(Expression::Happy));
        if id == CharacterId::Visitor {
            a.nick = self.extra.nick.clone();
            a.tint = a.nick.as_deref().map(visitor_tint);
            a.accessories = self.visitor_accessory.into_iter().collect();
        } else if !self.replay && core.memory.meet(id) {
            core.save();
        }
        self.other = Some(a);
    }

    fn exit_other(&mut self) {
        let work = self.monitor.work;
        let now_ms = self.now_ms;
        let Some(o) = self.other.as_mut() else { return };
        if o.gone() || o.leaving() {
            return;
        }
        let feet = o.dir.feet;
        let h = o.frame.as_ref().map_or(140.0, |f| f.hits.bounds().map_or(140.0, |b| b.height()));
        let toward = if feet.x > work.center().x { work.right + h } else { work.left - h };
        o.queued = None;
        o.overlay = None;
        o.driver = Driver::Motion(match o.id {
            CharacterId::CucDa => Motion { from: feet, to: feet, start_ms: now_ms, dur_ms: 1_200, style: Style::Melt },
            CharacterId::MayMe => Motion { from: feet, to: feet.offset(0.0, -2.0 * h), start_ms: now_ms, dur_ms: 1_400, style: Style::DriftUp },
            _ => Motion { from: feet, to: PointF::new(toward, feet.y), start_ms: now_ms, dur_ms: 1_000, style: Style::Fade },
        });
    }

    fn line(&self, core: &mut Core, who: CharacterId, ctx: Ctx) -> Vec<String> {
        core.line(who, ctx, self.now, &self.extra, self.replay)
    }

    /// A transient bubble (no buttons): reactions, entrance `Say` lines; replaces the previous transient.
    fn say(&mut self, core: &mut Core, who: CharacterId, ctx: Ctx, style: BubbleStyle) {
        let lines = self.line(core, who, ctx);
        if let Some(text) = lines.into_iter().next() {
            self.transient = Some(Talk::new(Who::Actor(who), who, text, Vec::new(), style, Wait::Timed));
        }
    }

    /// One frame of the show.
    pub(crate) fn update(&mut self, input: &FrameInput, core: &mut Core, fonts: &mut Fonts) -> FrameOutput {
        self.now = input.now;
        self.now_ms = input.mono_ms;
        self.cursor_pos = input.cursor;
        self.windows = input.windows.clone().unwrap_or_default();
        self.giant_pos = core.memory.garden.giant_position();
        self.follow_monitor(input, core);
        self.drain_remarks(core);
        self.bubble_clicks(input);
        self.giot_input(input, core);
        self.cast_input(input, core);
        self.garden_step(input, core);
        self.drive(input, core);
        self.run_tasks(input, core);
        self.check_ignore(core);
        if std::mem::take(&mut self.stats_dirty) {
            self.check_achievements(core);
        }
        self.compose(input, core, fonts)
    }

    /// When Giọt's feet cross into another monitor, the stage follows (scale included).
    fn follow_monitor(&mut self, input: &FrameInput, core: &Core) {
        let Some(feet) = self.giot.as_ref().filter(|g| !g.gone()).map(|g| g.dir.feet) else { return };
        if self.monitor.rect.contains(feet) {
            return;
        }
        if let Some(m) = input.monitors.iter().find(|m| m.rect.contains(feet)) {
            self.monitor = *m;
            self.scale = stage_scale(m, core.cfg.character.scale);
        }
    }

    /// Expressions, bubbles, pot, card and the layer list of this frame.
    fn compose(&mut self, input: &FrameInput, core: &mut Core, fonts: &mut Fonts) -> FrameOutput {
        let level = core.level();
        let now = self.now_ms;
        let step_expr = |who: Who, beat: &Option<BeatRun>| beat.as_ref().filter(|b| b.started && b.beat.who == who).and_then(|b| b.beat.expr);
        let talking = |who: Who, main: &Option<Talk>, transient: &Option<Talk>| {
            [main, transient].into_iter().flatten().any(|t| t.who == who && t.visible && !t.typed(now))
        };
        let giot_expr = core.expression(self.now, now);
        let mut giot = self.giot.take();
        let mut other = self.other.take();
        {
            let env = self.env(input, level);
            if let Some(g) = giot.as_mut() {
                let w = Who::Actor(CharacterId::Giot);
                g.compose(&*core.giot, &env, giot_expr, step_expr(w, &self.beat), talking(w, &self.main, &self.transient), &mut core.rng, None);
            }
            if let Some(o) = other.as_mut() {
                let w = Who::Actor(o.id);
                let tag = o.nick.as_deref().map(|n| crate::bubble::name_tag_size(fonts, n, self.scale));
                o.compose(&*core.giot, &env, Expression::Happy, step_expr(w, &self.beat), talking(w, &self.main, &self.transient), &mut core.rng, tag);
            }
        }
        self.giot = giot;
        self.other = other;

        let work = self.monitor.work;
        let scale = self.scale;
        if let Some(t) = self.transient.as_mut() {
            t.ensure_layout(fonts, scale);
        }
        let transient_anchor = self.transient.as_ref().and_then(|t| self.anchor(t.who, false).or(t.last_anchor));
        if let Some(t) = self.transient.as_mut() {
            t.place(transient_anchor, work, scale, now);
            let never_shown = t.tw.is_none() && t.first_ms.is_some_and(|first| now.saturating_sub(first) > UNSEEN_LINE_DROP_MS);
            if t.read_over(now) || never_shown {
                self.transient = None;
            }
        }
        let transient_up = self.transient.as_ref().is_some_and(|t| t.visible);
        if let Some(m) = self.main.as_mut() {
            m.ensure_layout(fonts, scale);
        }
        let main_anchor = self.main.as_ref().filter(|_| !transient_up).and_then(|m| self.anchor(m.who, true).or_else(|| if self.speaker_left(m.who) { m.last_anchor } else { None }));
        if let Some(m) = self.main.as_mut() {
            m.place(main_anchor, work, scale, now);
        }

        if let Some(card) = self.card.as_mut() {
            if card.layout.as_ref().is_none_or(|l| (l.scale - scale).abs() > f32::EPSILON) {
                card.layout = Some(postcard::layout(&card.spec, fonts, scale));
            }
        }
        self.pot_view = self.pot.as_ref().map(|pot| self.pot_view_of(pot, core));
        self.place_paper(fonts);

        let mut layers = Vec::new();
        let mut push = |id: LayerId, r: RectF| {
            let rect = r.to_rect_i();
            if rect.width() > 0 && rect.height() > 0 {
                layers.push(LayerSpec { id, rect, visible: true });
            }
        };
        if let Some(pot) = &self.pot {
            push(LayerId::Garden, self.pot_bounds(pot.base, self.giant_pos));
        }
        if let Some(r) = self.house_rect() {
            push(LayerId::House, r);
        }
        if let Some(run) = &self.game {
            push(LayerId::Game, run.rect);
        }
        if let Some(r) = self.stage_props().iter().map(|spec| props::bounds(spec, scale)).reduce(|a, b| a.union(&b)) {
            push(LayerId::Prop, r);
        }
        if let Some(f) = self.other.as_ref().and_then(|o| o.frame.as_ref().map(|f| (o.id, f.rect))) {
            push(if f.0 == CharacterId::Visitor { LayerId::Visitor } else { LayerId::Cast }, f.1);
        }
        if let Some(r) = self.giot.as_ref().and_then(|g| g.frame.as_ref().map(|f| f.rect)) {
            push(LayerId::Giot, r);
        }
        if let Some(card) = &self.card {
            push(LayerId::Postcard, card.rect);
        }
        if let Some(paper) = &self.paper {
            push(LayerId::Card, paper.rect);
        }
        if let Some(r) = self.transient.as_ref().and_then(|t| t.rect()).or_else(|| self.main.as_ref().and_then(|m| m.rect())) {
            push(LayerId::Bubble, r);
        }
        self.request = self.next_request();
        FrameOutput { layers, effects: Vec::new() }
    }

    fn pot_view_of(&self, pot: &Pot, core: &Core) -> PotView {
        let now = self.now_ms;
        let secs = |at: Option<u64>| at.filter(|t| now >= *t).map(|t| (now - t) as f32 / 1000.0);
        let t = now.saturating_sub(pot.t0) as f32 / 1000.0;
        let growth = if pot.replanted {
            0.0
        } else if self.kind == Kind::Demo(DemoMode::Garden) {
            (t / DEMO_GARDEN_S_PER_STAGE).min(garden::growth_position(u32::MAX))
        } else {
            let live = garden::growth_position(core.memory.garden.growth);
            pot.from_growth.map_or(live, |from| garden::eased_growth(from, live, secs(pot.sparkle_at)))
        };
        let (plant, growth) = pot.picked.unwrap_or((core.memory.garden.plant, growth));
        PotView {
            plant,
            growth,
            freshness: core.memory.garden.freshness_level(),
            t,
            sparkle: secs(pot.sparkle_at),
            rain: secs(pot.rain_at),
            apricot_branch: seasonal::flags(self.now.date).tet,
            butterfly: pot.butterfly,
            look: core.memory.garden.look(),
            fx: self.garden_play.fx(),
            pot: core.memory.garden.pot,
            giant: core.memory.garden.giant_position(),
        }
    }

    /// Lines queued in `core.remarks` (a finished quest, a new sticker, a found update) are said one at a time while Giọt stands on stage with nothing else to say.
    fn drain_remarks(&mut self, core: &mut Core) {
        let free = self.giot.as_ref().is_some_and(|g| !g.gone() && !g.leaving() && g.upright());
        if self.replay || self.game.is_some() || self.transient.is_some() || !free {
            return;
        }
        let Some(remark) = core.remarks.pop_front() else { return };
        let text = match &remark.say {
            Some(t) => Some(t.clone()),
            None => core.line(CharacterId::Giot, remark.ctx, self.now, &remark.extra, false).into_iter().next(),
        };
        if let Some(text) = text {
            self.transient = Some(Talk::new(Who::Actor(CharacterId::Giot), CharacterId::Giot, text, Vec::new(), BubbleStyle::Speech, Wait::Timed));
        }
        // Giọt is already out: she plays the remark's own animation where she stands, unless one is playing.
        let (action, _) = remark::action_of(&remark);
        let calm_show = matches!(self.kind, Kind::Reminder | Kind::Summon | Kind::GardenView | Kind::Remark | Kind::Social | Kind::Celebrate | Kind::Machine);
        let talking = self.giot.as_ref().is_some_and(|g| g.overlay.is_none() && matches!(&g.driver, Driver::Script { e, mover: Mover::Entrance(_), .. } if e.phase() == Phase::Talk));
        let idle = talking && self.beat.as_ref().is_none_or(|b| b.beat.action == SceneAction::None);
        if calm_show && idle && remark::plays_mid_show(action) && fx::staged(action) {
            self.start_staged(action, Who::Actor(CharacterId::Giot), core);
        }
    }

    /// What stands on the prop layer: the Thùng Rác and the prop of the running scene step.
    fn stage_props(&self) -> Vec<PropSpec> {
        let mut out: Vec<PropSpec> = self.trash.map(|at| PropSpec { prop: Prop::TrashBin { lid: 0.0 }, at }).into_iter().collect();
        out.extend(self.scene_prop.and_then(|run| self.scene_prop_spec(run)));
        out
    }

    /// The prop of a scene step, next to the subject (or in the middle of the work area when nobody is on stage).
    fn scene_prop_spec(&self, run: ScenePropRun) -> Option<PropSpec> {
        use crate::scene::ScenePropKind as K;
        let work = self.monitor.work;
        let scale = self.scale;
        let t = self.now_ms.saturating_sub(run.since_ms) as f32 / 1000.0;
        let feet = [&self.giot, &self.other].into_iter().flatten().find(|a| !a.gone()).and_then(|a| a.frame.as_ref().map(|f| f.feet)).unwrap_or(PointF::new(work.center().x, work.bottom));
        let side = if feet.x > work.center().x { -1.0 } else { 1.0 };
        let (prop, at) = match run.kind {
            K::Cake => (Prop::Cake { lit: (t / 0.8).min(1.0) }, feet.offset(side * 80.0 * scale, 0.0)),
            K::CloudBeam => (Prop::CloudBeam { t, fade: (t / 0.6).min(1.0) }, feet),
            K::Firework => (Prop::Firework { t: t % (props::FIREWORK_DURATION_S + 0.6), seed: run.since_ms as u32 }, PointF::new(feet.x + side * 140.0 * scale, work.top + work.height() * 0.35)),
            K::Lantern => (Prop::Lantern { t }, feet.offset(side * 70.0 * scale, -150.0 * scale)),
            K::SunGlow => (Prop::Sun { t }, PointF::new(work.right - 130.0 * scale, work.top + 150.0 * scale)),
            K::Puddle => (Prop::Puddle { rise: (t / 0.8).min(1.0) }, feet),
            K::ConfettiRain | K::FishBone => return None,
        };
        Some(PropSpec { prop, at })
    }

    /// Bubble tail target and speaker box; the question shows only in Talk while the entrance gives an anchor.
    fn anchor(&self, who: Who, main: bool) -> Option<(PointF, RectF)> {
        match who {
            Who::Card => self.paper.as_ref().map(|p| p.rect).or_else(|| self.card.as_ref().map(|c| c.rect)).map(|r| (PointF::new(r.center().x, r.top), r)),
            Who::House => self.home_speaker(),
            Who::Actor(CharacterId::Giot) => {
                let g = self.giot.as_ref().filter(|g| !g.gone())?;
                let boxed = g.speaker_box()?;
                if main {
                    match &g.driver {
                        Driver::Script { e, .. } => (e.phase() == Phase::Talk).then_some(())?,
                        Driver::Physics(p) => p.rested.then_some(())?,
                        Driver::Motion(_) | Driver::Perform(_) => {}
                        Driver::Done => return None,
                    }
                    return g.dir.bubble_anchor.or_else(|| g.frame.as_ref().map(|f| f.head_top)).map(|a| (a, boxed));
                }
                g.bubble_anchor().map(|a| (a, boxed))
            }
            Who::Actor(id) => {
                let o = self.other.as_ref().filter(|o| o.id == id && !o.gone())?;
                Some((o.frame.as_ref()?.head_top, o.speaker_box()?))
            }
        }
    }

    /// The speaker went off stage (exit, leave): its bubble stays where it was instead of pausing.
    fn speaker_left(&self, who: Who) -> bool {
        match who {
            Who::Card => self.card.is_none() && self.paper.is_none(),
            Who::House => self.home.is_none(),
            Who::Actor(CharacterId::Giot) => self.giot.as_ref().is_none_or(|g| g.gone() || g.leaving()),
            Who::Actor(id) => self.other.as_ref().is_none_or(|o| o.id != id || o.gone() || o.leaving()),
        }
    }

    fn next_request(&self) -> FrameRequest {
        let mut r = FrameRequest::default();
        for a in [&self.giot, &self.other].into_iter().flatten().filter(|a| !a.gone()) {
            r.windows |= a.dir.request.windows;
            if r.track.is_none() {
                r.track = a.dir.request.track;
            }
        }
        r
    }

    /// What the shell must gather for the next frame.
    pub(crate) fn request(&self) -> FrameRequest {
        self.request
    }

    pub(crate) fn finished(&self) -> bool {
        let idle = self.run.is_none()
            && self.tasks.is_empty()
            && self.beat.is_none()
            && self.main.is_none()
            && self.transient.is_none()
            && self.giot.as_ref().is_none_or(|g| g.gone())
            && self.other.as_ref().is_none_or(|o| o.gone());
        idle || self.now_ms.saturating_sub(self.started_ms) > SHOW_MAX_MS
    }

    pub(crate) fn render(&self, layer: LayerId, pm: &mut PixmapMut<'_>, fonts: &mut Fonts, core: &Core) {
        let giot_art: &dyn Character = &*core.giot;
        match layer {
            LayerId::Game => {
                if let Some(run) = &self.game {
                    run.session.draw(pm, self.scale, fonts);
                }
            }
            LayerId::Giot => {
                if let Some(g) = &self.giot {
                    g.draw(pm, giot_art, fonts);
                }
            }
            LayerId::Cast | LayerId::Visitor => {
                if let Some(o) = &self.other {
                    o.draw(pm, giot_art, fonts);
                }
            }
            LayerId::Bubble => {
                let visible = self.transient.as_ref().filter(|t| t.visible).or_else(|| self.main.as_ref().filter(|m| m.visible));
                if let Some(t) = visible {
                    t.draw(pm, fonts, self.now_ms, self.cursor_pos);
                }
            }
            LayerId::Garden => {
                if let (Some(pot), Some(view)) = (&self.pot, &self.pot_view) {
                    let r = self.pot_bounds(pot.base, self.giant_pos).to_rect_i();
                    pot_art::draw(pm, view, PointF::new(pot.base.x - r.left as f32, pot.base.y - r.top as f32), self.pot_px());
                }
            }
            LayerId::House => self.draw_house(pm, core),
            LayerId::Card => self.draw_paper(pm, fonts),
            LayerId::Postcard => {
                if let Some(card) = &self.card {
                    if let Some(layout) = &card.layout {
                        let t = self.now_ms.saturating_sub(card.t0) as f32 / 1000.0;
                        postcard::draw_with_layout(pm, &card.spec, layout, giot_art, fonts, t);
                    }
                }
            }
            LayerId::Companion | LayerId::Panel => {}
            LayerId::Prop => {
                let specs = self.stage_props();
                if let Some(r) = specs.iter().map(|spec| props::bounds(spec, self.scale)).reduce(|a, b| a.union(&b)) {
                    let r = r.to_rect_i();
                    for spec in &specs {
                        props::draw(pm, spec, PointF::new(r.left as f32, r.top as f32), self.scale);
                    }
                }
            }
        }
    }
}

/// Logical px between Giọt's head and Mây Mẹ floating above it: room for Giọt's two-line bubble with buttons, so it never covers her.
const MAY_ME_FLOAT: f32 = 110.0;

/// `--demo-garden`: seconds per growth stage, seed (0) to fruit.
const DEMO_GARDEN_S_PER_STAGE: f32 = 2.0;

/// A show never outlives this, whatever a hand-written scene or a stuck motion does.
/// Share of summons whose idle wait ends with a fun fact while today's facts budget lasts.
const SUMMON_FACT_CHANCE: f32 = 0.35;

const SHOW_MAX_MS: u64 = 5 * 60 * 1000;
/// The reaction task gives up waiting for a line that never found an anchor.
const REACT_WAIT_MAX_MS: u64 = 8_000;
/// A transient line whose speaker never became visible is dropped after this.
const UNSEEN_LINE_DROP_MS: u64 = 3_000;

fn scene_completion(id: &str, core: &Core) -> Completion {
    if let Some(a) = ANNIVERSARIES.iter().find(|a| a.scene == id || a.solo_scene == id) {
        return Completion::Anniversary(a.days);
    }
    if let Some(level) = id.strip_prefix("level_up_").and_then(|n| n.parse::<u8>().ok()) {
        return Completion::LevelUp(level);
    }
    if let Some(c) = core.story.chapters.iter().find(|c| c.scene == id) {
        return Completion::Chapter(c.id);
    }
    Completion::None
}

/// Bottom-center of the pot on the work-area edge next to the taskbar, at the clock end or the opposite one.
fn pot_base(m: &MonitorInfo, corner: GardenCorner, scale: f32) -> PointF {
    let (bw, bh) = pot_art::logical_size();
    let half = (bw * 0.5 + 30.0) * scale;
    let tall = (bh + 26.0) * scale;
    let w = m.work;
    let near = corner == GardenCorner::NearClock;
    match m.taskbar {
        Edge::Bottom | Edge::Top => {
            let x = if near { w.right - half } else { w.left + half };
            let y = if m.taskbar == Edge::Bottom { w.bottom } else { (w.top + tall).min(w.bottom) };
            PointF::new(x, y)
        }
        Edge::Left | Edge::Right => {
            let x = if m.taskbar == Edge::Left { w.left + half } else { w.right - half };
            let y = if near { w.bottom } else { (w.top + tall).min(w.bottom) };
            PointF::new(x, y)
        }
    }
}
