//! Flow tests of the pure core through `World`'s shell-facing calls with hand-built snapshots (fonts: the machine's UI font).

use super::*;
use crate::ambient::AmbientKind;
use crate::character::CharacterId;
use crate::config::Config;
use crate::easter::EasterEgg;
use crate::event::MenuCmd;
use crate::minigame::GameId;
use crate::frame::{MonitorInfo, MouseEvent, MouseKind};
use crate::geom::{PointF, RectF};
use crate::lan::Packet;
use crate::render::text::tests::system_fonts;
use crate::time::{Date, TimeOfDay};
use crate::tuning::ANNIVERSARIES;
use std::net::{IpAddr, Ipv4Addr};

const MONDAY: Date = Date { year: 2026, month: 12, day: 14 };
const FRAME_MS: u64 = 33;
/// Far from every L1 entrance spot, so `shy` never retreats and nothing is hovered by accident.
const CURSOR: PointF = PointF::new(960.0, 300.0);

fn at(date: Date, h: u16, m: u16) -> LocalDateTime {
    LocalDateTime::at(date, TimeOfDay::hm(h, m))
}

fn monitor() -> MonitorInfo {
    MonitorInfo::new(RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(0.0, 0.0, 1920.0, 1040.0), 96)
}

/// Met today, chapter 0 told, morning question answered: a reminder opens with the regular line.
fn settled_memory(today: Date) -> Memory {
    let cfg = Config::default();
    let mut m = Memory::fresh();
    m.roll_day(today, &cfg.schedule);
    m.touch(today);
    m.set_title("cậu");
    m.story.told = vec![0];
    m.today.morning_asked = true;
    m
}

struct Harness {
    world: World,
    fonts: Fonts,
    base: LocalDateTime,
    elapsed_ms: u64,
    mono0: u64,
    effects: Vec<Effect>,
    /// What `sysinfo::enum_windows` would return when a frame asks for windows.
    windows: Vec<crate::frame::WindowInfo>,
}

impl Harness {
    fn new(cfg: Config, memory: Memory, now: LocalDateTime, seed: u64) -> Harness {
        let mono0 = 1_000_000;
        let world = World::with_seed(cfg, memory, None, now, mono0, seed);
        Harness { world, fonts: system_fonts(), base: now, elapsed_ms: 0, mono0, effects: Vec::new(), windows: Vec::new() }
    }

    fn now(&self) -> LocalDateTime {
        self.base.add_seconds((self.elapsed_ms / 1000) as i64)
    }

    fn mono(&self) -> u64 {
        self.mono0 + self.elapsed_ms
    }

    fn wait(&mut self, ms: u64) {
        self.elapsed_ms += ms;
    }

    fn clock_jump(&mut self) {
        let e = self.world.on_clock_jump(self.now());
        self.effects.extend(e);
    }

    fn tick(&mut self) {
        let input = TickInput { now: self.now(), idle_seconds: 0, locked: false, busy: false, showing: self.world.wants_frames(), machine: Default::default() };
        let e = self.world.on_tick(&input, self.mono(), &LanInbox::default());
        self.effects.extend(e);
    }

    fn input(&self, mouse: Vec<MouseEvent>) -> FrameInput {
        let req = self.world.frame_request();
        FrameInput {
            now: self.now(),
            mono_ms: self.mono(),
            dt: FRAME_MS as f32 / 1000.0,
            cursor: CURSOR,
            double_click_ms: 500,
            left_down: false,
            mouse,
            monitors: vec![monitor()],
            foreground: None,
            windows: req.windows.then(|| self.windows.clone()),
            tracked: None,
            app: None,
            fullscreen: false,
        }
    }

    fn frame_with(&mut self, mouse: Vec<MouseEvent>) -> FrameOutput {
        self.elapsed_ms += FRAME_MS;
        let input = self.input(mouse);
        let out = self.world.on_frame(&input, &mut self.fonts);
        self.effects.extend(out.effects.clone());
        out
    }

    fn frame(&mut self) -> FrameOutput {
        self.frame_with(Vec::new())
    }

    /// Frames until `pred` holds; false after `max_s` simulated seconds.
    fn until(&mut self, max_s: u64, pred: impl Fn(&World) -> bool) -> bool {
        let frames = max_s * 1000 / FRAME_MS;
        for _ in 0..frames {
            if pred(&self.world) {
                return true;
            }
            self.frame();
        }
        pred(&self.world)
    }

    fn click(&mut self, p: PointF) {
        let ev = MouseEvent { layer: LayerId::Bubble, kind: MouseKind::LeftDown, pos: p, t_ms: self.mono() + FRAME_MS };
        self.frame_with(vec![ev]);
    }

    fn show(&self) -> Option<&Show> {
        self.world.show.as_ref()
    }

    /// Waits for a fully typed question with `n` buttons and presses button `i`.
    fn answer(&mut self, i: usize) {
        assert!(self.until(30, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(_, c)| c.len() >= 2)), "a question bubble appears");
        self.wait(3_000);
        self.frame();
        let p = self.show().and_then(|s| s.test_button(i)).expect("button on screen");
        self.click(p);
    }

    /// Clicks through click-to-advance bubbles and presses the first button of every question until the show ends.
    fn play_through(&mut self, max_s: u64) {
        self.play_observed(max_s, |_| {});
    }

    /// `play_through`, handing every frame's show to `seen` first.
    fn play_observed(&mut self, max_s: u64, mut seen: impl FnMut(&Show)) {
        let frames = max_s * 1000 / FRAME_MS;
        let mut last_click = 0;
        for n in 0..frames {
            if !self.world.wants_frames() {
                return;
            }
            if let Some(show) = self.show() {
                seen(show);
            }
            let probe = self.show().and_then(|s| s.test_bubble().map(|b| (b, s.test_button(0), s.test_bubble_body())));
            if let Some(((_, choices), button, body)) = probe {
                if n - last_click > 40 {
                    let target = if choices.is_empty() { body } else { button };
                    if let Some(p) = target {
                        last_click = n;
                        self.click(p);
                        continue;
                    }
                }
            }
            self.frame();
        }
        panic!("show still running after {max_s} s");
    }

    fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// Ticks once a minute until the scheduler starts a show.
    fn tick_until_show(&mut self, max_min: u64) {
        for _ in 0..max_min {
            self.tick();
            if self.world.wants_frames() {
                return;
            }
            self.wait(60_000);
        }
        panic!("no reminder within {max_min} minutes");
    }
}

#[test]
fn full_reminder_flow_counts_the_cup_and_restarts_the_cycle() {
    let now = at(MONDAY, 9, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 11);
    h.clock_jump();
    assert!(h.take_effects().contains(&Effect::Reschedule));
    h.tick_until_show(5);
    assert!(matches!(h.world.pending, Some(ShowRequest::Reminder(_))));
    let joy_before = h.world.memory().emotion.joy;
    h.frame();
    assert!(h.world.memory().scheduler.last_remind.is_some(), "on_shown runs on the first frame");
    assert_eq!(h.world.memory().scheduler.next_remind, None);
    h.answer(0);
    let m = h.world.memory();
    assert_eq!((m.cups.today, m.cups.total), (1, 1));
    assert!(m.scheduler.next_remind.is_some_and(|t| t > h.now()), "a cup schedules the next cycle");
    assert_eq!(m.scheduler.nags, 0);
    assert!(m.emotion.joy > joy_before);
    assert_eq!(m.garden.growth, 1, "the garden is watered once per cup");
    let effects = h.take_effects();
    assert!(effects.contains(&Effect::SaveMemory) && effects.contains(&Effect::UpdateTray));
    h.play_through(60);
    assert!(!h.world.wants_frames());
    assert!(h.take_effects().contains(&Effect::TrimMemory));
    assert_eq!(h.world.memory().cups.today, 1, "nothing after the answer counts another cup");
}

#[test]
fn later_snoozes_for_nag_retry_without_a_cup() {
    let now = at(MONDAY, 9, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 5);
    h.clock_jump();
    h.tick_until_show(5);
    h.frame();
    h.answer(1);
    let answered = h.now();
    let m = h.world.memory();
    assert_eq!(m.cups.today, 0);
    assert_eq!(m.scheduler.next_remind, Some(answered.add_minutes(10)));
    assert!(!m.emotion.ignored_last_time);
    assert!(h.until(30, |w| !w.wants_frames()), "Giọt leaves after the later line");
}

#[test]
fn ignored_reminders_nag_up_to_the_cap_then_wait_a_cycle() {
    let cfg = Config::default();
    let now = at(MONDAY, 9, 0);
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), now, 3);
    h.clock_jump();
    for nag in 1..=cfg.behavior.max_nags + 1 {
        h.tick_until_show(30);
        assert!(h.until(30, |w| w.show.as_ref().and_then(|s| s.test_question()).is_some_and(|(_, c)| c.len() >= 2)));
        assert!(h.until(40, |w| w.show.as_ref().is_some_and(|s| s.test_answered())), "the ignore timeout answers");
        let m = h.world.memory();
        assert!(m.emotion.ignored_last_time);
        assert_eq!(m.cups.today, 0);
        let next = m.scheduler.next_remind.expect("next reminder");
        if nag <= cfg.behavior.max_nags {
            assert_eq!(u32::from(m.scheduler.nags), nag);
            assert_eq!(next, h.now().add_minutes(i64::from(cfg.behavior.nag_retry_minutes)));
        } else {
            assert_eq!(m.scheduler.nags, 0, "past max_nags the cycle starts over");
            assert!(next >= h.now().add_minutes(i64::from(cfg.schedule.interval_minutes - cfg.schedule.jitter_minutes)));
        }
        assert!(h.until(40, |w| !w.wants_frames()));
    }
}

#[test]
fn trip_day_reminder_is_a_postcard_and_cuc_da_waters_the_pot() {
    let now = at(MONDAY, 10, 0);
    let mut memory = settled_memory(MONDAY);
    memory.story.told = (0..=7).collect();
    memory.story.trip_day = Some(MONDAY);
    let mut h = Harness::new(Config::default(), memory, now, 8);
    h.clock_jump();
    h.tick_until_show(5);
    h.frame();
    assert!(h.show().is_some_and(|s| s.test_card()), "the card replaces Giọt");
    assert!(h.until(10, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, c)| t.is_empty() && c.len() == 2)));
    assert!(!h.show().is_some_and(|s| s.test_giot_on_stage()));
    h.answer(0);
    assert_eq!(h.world.memory().cups.today, 1, "cups count normally on the trip day");
    assert!(h.until(10, |w| w.show.as_ref().is_some_and(|s| s.test_other() == Some(CharacterId::CucDa) && s.test_pot())));
    assert!(!h.show().is_some_and(|s| s.test_card()), "the card hides on the answer");
    assert!(h.until(30, |w| !w.wants_frames()));
}

#[test]
fn trip_day_ignore_hides_the_card_without_an_emotion_event() {
    let now = at(MONDAY, 10, 0);
    let mut memory = settled_memory(MONDAY);
    memory.story.told = (0..=7).collect();
    memory.story.trip_day = Some(MONDAY);
    let mut h = Harness::new(Config::default(), memory, now, 9);
    h.clock_jump();
    h.tick_until_show(5);
    let joy = h.world.memory().emotion.joy;
    assert!(h.until(40, |w| w.show.as_ref().is_some_and(|s| s.test_answered())));
    let m = h.world.memory();
    assert_eq!(m.scheduler.nags, 1);
    assert!(!m.emotion.ignored_last_time);
    assert_eq!(m.emotion.joy, joy);
    assert!(h.until(10, |w| !w.wants_frames()));
}

#[test]
fn chapter_is_told_only_when_its_scene_finishes() {
    let now = at(MONDAY, 9, 0);
    let mut memory = settled_memory(MONDAY);
    memory.cups.total = 10;
    let mut h = Harness::new(Config::default(), memory.clone(), now, 21);
    h.clock_jump();
    assert!(h.world.memory().story.queue.iter().any(|p| p.id == 1), "10 cups at level 1 queue chapter 1");
    h.tick_until_show(5);
    h.frame();
    h.frame();
    assert_eq!(h.show().and_then(|s| s.test_scene()).as_deref(), Some("story_1"));
    assert!(h.until(20, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some()));
    assert!(!h.world.memory().story.told.contains(&1), "not told while the scene runs");
    // Abandoned by the ignore timeout: still queued, told from the start next time.
    assert!(h.until(60, |w| w.show.as_ref().is_some_and(|s| s.test_answered())));
    assert!(!h.world.memory().story.told.contains(&1));
    assert!(h.world.memory().story.queue.iter().any(|p| p.id == 1));
    assert!(h.until(40, |w| !w.wants_frames()));

    let mut h = Harness::new(Config::default(), memory, now, 22);
    h.clock_jump();
    h.tick_until_show(5);
    h.frame();
    h.play_through(240);
    let story = &h.world.memory().story;
    assert!(story.told.contains(&1), "told once the scene ran to its end");
    assert!(story.queue.iter().all(|p| p.id != 1));
}

#[test]
fn replaying_every_chapter_leaves_memory_unchanged() {
    let now = at(MONDAY, 10, 0);
    let mut memory = settled_memory(MONDAY);
    memory.story.told = (0..=8).collect();
    let mut h = Harness::new(Config::default(), memory, now, 31);
    h.clock_jump();
    let before = h.world.memory().clone();
    for chapter in 0..=8 {
        let effects = h.world.on_menu(MenuCmd::Retell(chapter), h.now(), h.mono());
        assert!(!effects.contains(&Effect::SaveMemory));
        assert!(h.world.wants_frames(), "chapter {chapter} replays");
        h.play_through(300);
        assert_eq!(h.world.memory(), &before, "replaying chapter {chapter} changed memory");
    }
}

#[test]
fn same_seed_same_world() {
    let run = || {
        let now = at(MONDAY, 9, 0);
        let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 77);
        h.clock_jump();
        h.tick_until_show(5);
        let mut outs = Vec::new();
        for _ in 0..400 {
            outs.push(h.frame());
        }
        (outs, h.world.memory().clone(), h.take_effects())
    };
    assert_eq!(run(), run());
}

#[test]
fn midnight_rolls_the_day_on_the_next_tick() {
    let cfg = Config::default();
    let late = LocalDateTime::at(MONDAY, TimeOfDay::hm(23, 59));
    let mut memory = settled_memory(MONDAY);
    for _ in 0..5 {
        memory.record_drink(at(MONDAY, 10, 0), cfg.schedule.daily_goal_cups);
    }
    let mut h = Harness::new(cfg, memory, late, 4);
    h.clock_jump();
    assert_eq!(h.world.memory().cups.today, 5);
    h.take_effects();
    h.wait(90_000);
    h.tick();
    let tuesday = MONDAY.add_days(1);
    let m = h.world.memory();
    assert_eq!(m.cups.date, Some(tuesday));
    assert_eq!(m.cups.today, 0);
    assert_eq!(m.today.date, Some(tuesday));
    assert!(!m.today.morning_asked, "day flags reset");
    assert!(m.cups.history.iter().any(|r| r.date == MONDAY && r.cups == 5));
    assert!(h.take_effects().contains(&Effect::SaveMemory));
}

fn lan_config() -> Config {
    let mut cfg = Config::default();
    cfg.lan.enabled = true;
    cfg.lan.nickname = "Lan".into();
    cfg
}

#[test]
fn lan_neighbor_brings_a_visit_into_the_next_reminder() {
    let cfg = lan_config();
    let now = at(MONDAY, 9, 0);
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), now, 13);
    h.clock_jump();
    assert!(h.take_effects().contains(&Effect::LanOpen { port: cfg.lan.port }));
    let packet = Packet {
        room: cfg.lan.room.clone(),
        nick: "Minh".into(),
        level: 2,
        cups: 4,
        goal: 8,
        mood: Mood::Happy,
        accessory: None,
        plant: crate::garden::PlantKind::Orange,
        stage: crate::garden::GardenStage::Sprout,
    };
    let inbox = LanInbox { datagrams: vec![(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)), lan::encode(&packet).into_bytes())], own_ips: Vec::new(), nets: Vec::new() };
    let input = TickInput { now: h.now(), idle_seconds: 0, locked: false, busy: false, showing: false, machine: Default::default() };
    let effects = h.world.on_tick(&input, h.mono(), &inbox);
    assert!(effects.iter().any(|e| matches!(e, Effect::LanSend(line) if line.starts_with("GIOT|1|"))));
    assert_eq!(h.world.menu_state(false).room, Some(vec![("Minh".to_string(), 4)]));
    h.wait(60_000);
    h.tick_until_show(5);
    h.frame();
    h.frame();
    assert_eq!(h.show().and_then(|s| s.test_scene()).as_deref(), Some("visit"));
    assert_eq!(h.world.memory().today.visits, 1);
    assert!(h.until(20, |w| w.show.as_ref().is_some_and(|s| s.test_other() == Some(CharacterId::Visitor))));
}

#[test]
fn lan_closes_outside_the_shift_and_never_runs_in_demo() {
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 17, 0), 2);
    h.clock_jump();
    assert!(h.take_effects().contains(&Effect::LanOpen { port: cfg.lan.port }));
    h.wait(40 * 60_000);
    h.tick();
    assert!(h.take_effects().contains(&Effect::LanClose));
    let world = World::with_seed(cfg, Memory::fresh(), Some(DemoMode::Lan), at(MONDAY, 9, 0), 0, 1);
    assert!(world.menu_state(false).room.is_some_and(|r| !r.is_empty()), "--demo-lan shows simulated neighbors");
}

#[test]
fn menu_commands_map_to_effects_and_shows() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 17);
    h.clock_jump();
    h.take_effects();
    let mono = h.mono();
    let w = &mut h.world;
    let state = w.menu_state(false);
    assert_eq!(state.chapters.len(), 1);
    assert!(w.on_menu(MenuCmd::ToggleAutostart, now, mono).contains(&Effect::SetAutostart(true)));
    assert!(w.on_menu(MenuCmd::OpenConfig, now, mono).contains(&Effect::OpenConfigFile));
    assert!(w.on_menu(MenuCmd::ReloadConfig, now, mono).contains(&Effect::ReloadConfig));
    assert!(w.on_tray(TrayEvent::RightClick { x: 5, y: -7 }, now, mono).contains(&Effect::ShowTrayMenu { x: 5, y: -7 }));
    let paused = w.on_menu(MenuCmd::Pause1h, now, mono);
    assert!(paused.contains(&Effect::Reschedule) && paused.contains(&Effect::SaveMemory));
    assert!(w.memory().scheduler.is_paused(now.add_minutes(59)));
    w.on_menu(MenuCmd::PauseToday, now, mono);
    assert!(w.memory().scheduler.is_paused(at(MONDAY, 23, 59)));
    let drink = w.on_menu(MenuCmd::Drink, now, mono);
    assert_eq!(w.memory().cups.today, 1);
    assert!(drink.contains(&Effect::SaveMemory) && drink.contains(&Effect::UpdateTray));
    assert!(matches!(w.pending, Some(ShowRequest::Celebrate { .. })));
    h.play_through(60);
    let w = &mut h.world;
    w.on_menu(MenuCmd::Garden, now, mono);
    assert_eq!(w.pending, Some(ShowRequest::GardenView));
    w.pending = None;
    w.on_menu(MenuCmd::Retell(5), now, mono);
    assert_eq!(w.pending, None, "only told chapters replay");
    w.on_menu(MenuCmd::Retell(0), now, mono);
    assert_eq!(w.pending, Some(ShowRequest::Story { chapter: 0, replay: true }));
    let quit = w.on_menu(MenuCmd::Quit, now, mono);
    assert_eq!(quit.last(), Some(&Effect::Quit));
    assert!(quit.contains(&Effect::SaveMemory));
    assert!(!w.wants_frames(), "quitting drops the pending show");
}

#[test]
fn a_left_click_on_the_tray_opens_the_panel_and_a_second_closes_it() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 23);
    h.clock_jump();
    h.take_effects();
    let open = h.world.on_tray(TrayEvent::LeftClick, now, h.mono());
    assert!(h.world.panel_open() && open.contains(&Effect::PanelFocus(true)));
    assert_eq!(h.world.pending, None, "no summon any more");
    let closed = h.world.on_tray(TrayEvent::LeftClick, now, h.mono());
    assert!(!h.world.panel_open() && closed.contains(&Effect::PanelFocus(false)));
    h.world.on_menu(MenuCmd::Summon, now, h.mono());
    assert_eq!(h.world.pending, Some(ShowRequest::Summon), "the menu still calls Giọt out");
}

#[test]
fn a_tray_click_on_the_open_notebook_closes_it_even_after_the_press_took_the_focus() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 23);
    h.clock_jump();
    h.world.on_tray(TrayEvent::LeftClick, now, h.mono());
    h.frame();
    // The press on the icon takes the foreground: the notebook closes on its next frame, then the click arrives.
    h.world.on_panel_focus_lost();
    h.frame();
    assert!(!h.world.panel_open());
    h.wait(150);
    h.world.on_tray(TrayEvent::LeftClick, now, h.mono());
    assert!(!h.world.panel_open(), "that click meant close; it does not reopen");
    h.wait(1000);
    h.world.on_tray(TrayEvent::LeftClick, now, h.mono());
    assert!(h.world.panel_open(), "a later click opens it again");
}

#[test]
fn the_handle_toggle_writes_ui_handle() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 23);
    h.clock_jump();
    assert!(h.world.menu_state(false).handle);
    let fx = h.world.on_menu(MenuCmd::ToggleHandle, now, h.mono());
    let index = crate::settings::FIELDS.iter().position(|f| f.section == "ui" && f.key == "handle").unwrap();
    assert!(fx.contains(&Effect::SaveSettings(vec![(index, crate::settings::SettingValue::Bool(false))])));
}

#[test]
fn summon_shows_the_pot_and_hides_after_the_idle_time() {
    let now = at(MONDAY, 10, 0);
    let mut cfg = Config::default();
    cfg.facts.enabled = false;
    let mut h = Harness::new(cfg, settled_memory(MONDAY), now, 23);
    h.clock_jump();
    let e = h.world.on_summon(now, h.mono());
    assert!(!e.contains(&Effect::SaveMemory) || h.world.wants_frames());
    assert_eq!(h.world.pending, Some(ShowRequest::Summon));
    h.frame();
    assert!(h.show().is_some_and(|s| s.test_pot()));
    assert!(h.until(10, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some()), "Gọi tui hả? + progress");
    assert!(h.until(40, |w| !w.wants_frames()), "hides after SUMMON_IDLE_HIDE_MS");
}

#[test]
fn with_the_garden_off_summon_and_the_menu_show_no_pot() {
    let now = at(MONDAY, 10, 0);
    let mut cfg = Config::default();
    cfg.garden.enabled = false;
    cfg.facts.enabled = false;
    let mut h = Harness::new(cfg, settled_memory(MONDAY), now, 23);
    h.clock_jump();
    assert!(!h.world.menu_state(false).garden);
    h.world.on_summon(now, h.mono());
    h.frame();
    assert!(h.show().is_some(), "the summon still happens");
    assert!(h.show().is_some_and(|s| !s.test_pot()));
    assert!(h.until(40, |w| !w.wants_frames()));
    h.world.on_menu(MenuCmd::Garden, now, h.mono());
    assert_eq!(h.world.pending, None, "the garden menu command is ignored");
}

#[test]
fn a_menu_drink_during_a_summon_counts_and_giot_cheers_in_place() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 31);
    h.clock_jump();
    h.world.on_summon(now, h.mono());
    assert!(h.until(10, |w| w.show.as_ref().is_some_and(|s| s.test_giot_on_stage())));
    let summon_line = h.until(10, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some());
    assert!(summon_line);
    let effects = h.world.on_menu(MenuCmd::Drink, h.now(), h.mono());
    assert!(effects.contains(&Effect::SaveMemory) && effects.contains(&Effect::UpdateTray));
    assert_eq!(h.world.memory().cups.today, 1);
    assert_eq!(h.world.pending, None, "one show at a time: no Celebrate queued behind the summon");
    h.frame();
    assert!(h.show().and_then(|s| s.test_bubble()).is_some_and(|(text, choices)| !text.is_empty() && choices.is_empty()), "the drank line");
    assert!(h.until(60, |w| !w.wants_frames()));
    assert_eq!(h.world.memory().cups.today, 1);
}

#[test]
fn reminder_answered_from_the_menu_counts_once() {
    let now = at(MONDAY, 9, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 29);
    h.clock_jump();
    h.tick_until_show(5);
    h.frame();
    let effects = h.world.on_menu(MenuCmd::Drink, h.now(), h.mono());
    assert!(effects.contains(&Effect::SaveMemory));
    assert_eq!(h.world.memory().cups.today, 1);
    assert!(h.show().is_some_and(|s| s.test_answered()));
    h.play_through(60);
    assert_eq!(h.world.memory().cups.today, 1);
}

#[test]
fn end_session_saves_and_closes_lan() {
    let cfg = lan_config();
    let mut h = Harness::new(cfg, settled_memory(MONDAY), at(MONDAY, 9, 0), 1);
    h.clock_jump();
    let e = h.world.on_end_session(h.now());
    assert_eq!(e, vec![Effect::SaveMemory, Effect::LanClose]);
    let demo = World::with_seed(Config::default(), Memory::fresh(), Some(DemoMode::Garden), at(MONDAY, 9, 0), 0, 1);
    let mut demo = demo;
    assert!(demo.on_end_session(at(MONDAY, 9, 0)).is_empty(), "demo never saves");
}

#[test]
fn clicking_the_cup_answers_the_question() {
    let now = at(MONDAY, 9, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 41);
    h.clock_jump();
    h.tick_until_show(5);
    assert!(h.until(30, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(_, c)| c.len() >= 2)));
    let cup = h.show().and_then(|s| s.test_cup()).expect("Giọt holds the cup while asking");
    let t = h.mono() + FRAME_MS;
    let press = |kind| MouseEvent { layer: LayerId::Giot, kind, pos: cup, t_ms: t };
    h.frame_with(vec![press(MouseKind::LeftDown), press(MouseKind::LeftUp)]);
    assert!(h.until(2, |w| w.memory().cups.today == 1), "the cup counts like [Uống rồi!]");
    h.play_through(60);
    assert_eq!(h.world.memory().cups.today, 1);
}

#[test]
fn sitting_alert_stretches_with_its_line_and_leaves() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 43);
    h.clock_jump();
    h.world.pending = Some(ShowRequest::SittingAlert);
    assert!(h.until(10, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, c)| !t.is_empty() && c.is_empty())), "the stretch line shows");
    assert!(h.until(30, |w| !w.wants_frames()));
    assert_eq!(h.world.memory().cups.today, 0);
}

#[test]
fn a_stretch_line_split_by_a_long_title_shows_every_bubble() {
    let title = "Anh Hai Lúa Miền Tây";
    let toml = include_str!("../../assets/dialogue.toml");
    let mut lines = Vec::new();
    let mut in_stretch = false;
    for l in toml.lines() {
        if l.starts_with("ctx = ") {
            in_stretch = l == "ctx = \"stretch\"";
        } else if let (true, Some(t)) = (in_stretch, l.strip_prefix("text = \"")) {
            lines.push(t.trim_end_matches('"').replace("{ten}", title));
        }
    }
    let mut split_seen = false;
    for seed in 0..30 {
        let now = at(MONDAY, 10, 0);
        let mut memory = settled_memory(MONDAY);
        memory.set_title(title);
        let mut h = Harness::new(Config::default(), memory, now, seed);
        h.clock_jump();
        h.world.pending = Some(ShowRequest::SittingAlert);
        let mut shown: Vec<String> = Vec::new();
        for _ in 0..(30_000 / FRAME_MS) {
            if let Some((t, _)) = h.show().and_then(|s| s.test_bubble()) {
                if !t.is_empty() && shown.last() != Some(&t) {
                    shown.push(t);
                }
            }
            if !h.world.wants_frames() {
                break;
            }
            h.frame();
        }
        let joined = shown.join(" ");
        assert!(lines.contains(&joined), "seed {seed}: {joined:?} is no whole stretch line");
        split_seen |= shown.len() > 1;
    }
    assert!(split_seen, "some seed picks a line that the long title splits");
}

#[test]
fn hide_and_seek_timeout_is_giots_win() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 47);
    h.clock_jump();
    h.world.pending = Some(ShowRequest::Ambient(AmbientKind::HideSeek));
    h.frame();
    let today = &h.world.memory().today;
    assert!(today.hide_done && today.ambient_done == 1, "the moment counts when it shows");
    assert!(h.until(60, |w| !w.wants_frames()));
    let hide = h.world.memory().hide;
    assert_eq!((hide.user_wins, hide.giot_wins), (0, 1));
}

#[test]
fn demo_runs_never_write_memory() {
    let now = at(MONDAY, 10, 0);
    let memory = settled_memory(MONDAY);
    let mut h = Harness::new(Config::default(), memory.clone(), now, 53);
    h.world = World::with_seed(Config::default(), memory, Some(DemoMode::Entrance(EntranceId::HangRope)), now, h.mono(), 53);
    h.clock_jump();
    assert!(h.world.wants_frames(), "the demo starts without a tick");
    let before = h.world.memory().clone();
    h.answer(0);
    assert!(h.until(60, |w| !w.wants_frames()));
    assert_eq!(h.world.memory().cups, before.cups);
    assert_eq!(h.world.memory().scheduler, before.scheduler);
    assert!(!h.take_effects().contains(&Effect::SaveMemory));
}

fn demo_harness(mode: DemoMode, seed: u64) -> Harness {
    let now = at(MONDAY, 10, 0);
    let memory = settled_memory(MONDAY);
    let mut h = Harness::new(Config::default(), memory.clone(), now, seed);
    h.world = World::with_seed(Config::default(), memory, Some(mode), now, h.mono(), seed);
    h
}

#[test]
fn bare_demo_plays_every_entrance_in_order() {
    let mut h = demo_harness(DemoMode::AllEntrances, 61);
    for id in EntranceId::ALL {
        assert!(h.until(10, |w| w.show.is_some()), "{id:?} starts within the demo gap");
        assert_eq!(h.show().and_then(|s| s.test_entrance()), Some(id));
        h.world.show = None;
    }
    assert!(h.until(10, |w| !w.wants_frames()), "the demo ends after the last entrance");
}

#[test]
fn demo_garden_grows_seed_to_fruit_then_harvests_without_touching_the_garden() {
    let mut h = demo_harness(DemoMode::Garden, 67);
    assert!(h.until(2, |w| w.show.as_ref().is_some_and(|s| s.test_pot())));
    let garden = h.world.memory().garden.clone();
    h.frame();
    assert!(h.show().and_then(|s| s.test_pot_growth()).is_some_and(|g| g < 0.5), "it starts from a seed");
    assert!(h.until(14, |w| w.show.as_ref().and_then(|s| s.test_pot_growth()).is_some_and(|g| g >= crate::garden::growth_position(u32::MAX))), "fruit within 14 s");
    assert!(h.until(60, |w| w.show.as_ref().and_then(|s| s.test_scene()).as_deref() == Some("harvest")), "the harvest scene follows");
    h.play_through(120);
    assert_eq!(h.world.memory().garden, garden, "a preview never harvests for real");
}

#[test]
fn the_harvest_keeps_the_ripe_plant_drawn_until_the_new_seed_is_sown() {
    let mut h = demo_harness(DemoMode::Garden, 67);
    assert!(h.until(60, |w| w.show.as_ref().and_then(|s| s.test_scene()).as_deref() == Some("harvest")));
    let ripe = crate::garden::growth_position(u32::MAX);
    let (mut ripe_while_picking, mut seed_while_sowing) = (false, false);
    for _ in 0..(120 * 1000 / FRAME_MS) {
        h.frame();
        let (Some(growth), Some((text, _))) = (h.show().and_then(|s| s.test_pot_growth()), h.show().and_then(|s| s.test_bubble())) else { continue };
        if text.starts_with("Gieo hạt") {
            seed_while_sowing |= growth < 0.5;
        } else {
            ripe_while_picking |= growth >= ripe;
        }
    }
    assert!(ripe_while_picking && seed_while_sowing);
}

#[test]
fn demo_lan_brings_a_visitor_then_asks_with_a_team_line() {
    let mut h = demo_harness(DemoMode::Lan, 71);
    assert!(h.until(2, |w| w.show.is_some()));
    let before = h.world.memory().clone();
    assert!(h.until(20, |w| w.show.as_ref().and_then(|s| s.test_other()) == Some(CharacterId::Visitor)), "a simulated neighbor visits");
    h.answer(1);
    assert!(h.until(60, |w| !w.wants_frames()));
    assert_eq!(h.world.memory(), &before);
    assert!(h.take_effects().iter().all(|e| !matches!(e, Effect::SaveMemory | Effect::LanOpen { .. } | Effect::LanSend(_))));
}

/// Renders every layer of `out` the way the shell does; returns (layer, opaque pixel count).
fn render_all(h: &mut Harness, out: &FrameOutput) -> Vec<(LayerId, usize)> {
    let mut drawn = Vec::new();
    for spec in out.layers.iter().filter(|s| s.visible) {
        let (w, hgt) = (spec.rect.width() as u32, spec.rect.height() as u32);
        let mut pm = tiny_skia::Pixmap::new(w, hgt).expect("layer size is positive");
        h.world.render(spec.id, &mut pm.as_mut(), &mut h.fonts);
        drawn.push((spec.id, pm.data().chunks_exact(4).filter(|p| p[3] > 0).count()));
    }
    drawn
}

#[test]
fn every_layer_of_a_trip_day_and_a_reminder_draws_pixels() {
    let mut seen: Vec<LayerId> = Vec::new();
    for trip in [false, true] {
        let now = at(MONDAY, 10, 0);
        let mut memory = settled_memory(MONDAY);
        if trip {
            memory.story.told = (0..=7).collect();
            memory.story.trip_day = Some(MONDAY);
        }
        let mut h = Harness::new(Config::default(), memory, now, 61);
        h.clock_jump();
        h.tick_until_show(5);
        let mut answered = false;
        for n in 0..2_000 {
            if !h.world.wants_frames() {
                break;
            }
            if !answered && h.show().and_then(|s| s.test_bubble()).is_some_and(|(_, c)| c.len() >= 2) && n % 120 == 119 {
                if let Some(p) = h.show().and_then(|s| s.test_button(0)) {
                    h.click(p);
                    answered = true;
                    continue;
                }
            }
            let out = h.frame();
            if n % 15 == 0 {
                for (id, opaque) in render_all(&mut h, &out) {
                    if opaque > 0 && !seen.contains(&id) {
                        seen.push(id);
                    }
                }
            }
        }
        assert!(answered);
    }
    for id in [LayerId::Giot, LayerId::Bubble, LayerId::Garden, LayerId::Postcard, LayerId::Cast] {
        assert!(seen.contains(&id), "{id:?} never shown");
    }
}

/// Whole-screen composites for a person to look at: `GIOT_SHEET_DIR=<dir> cargo test --lib screen_review -- --ignored`.
#[test]
#[ignore]
fn screen_review() {
    for (name, trip) in [("reminder", false), ("trip", true)] {
        let mut memory = settled_memory(MONDAY);
        if trip {
            memory.story.told = (0..=7).collect();
            memory.story.trip_day = Some(MONDAY);
            memory.profile.affection = 700;
        }
        let mut h = Harness::new(Config::default(), memory, at(MONDAY, 10, 0), 61);
        h.clock_jump();
        h.tick_until_show(5);
        for n in 0..1_500 {
            if !h.world.wants_frames() {
                break;
            }
            if n == 200 {
                if let Some(p) = h.show().and_then(|s| s.test_button(0)) {
                    h.click(p);
                    continue;
                }
            }
            let out = h.frame();
            if n % 75 == 0 {
                let mut screen = tiny_skia::Pixmap::new(1920, 1080).expect("screen size");
                screen.fill(tiny_skia::Color::from_rgba8(60, 70, 90, 255));
                for spec in &out.layers {
                    let mut pm = tiny_skia::Pixmap::new(spec.rect.width() as u32, spec.rect.height() as u32).expect("layer size");
                    h.world.render(spec.id, &mut pm.as_mut(), &mut h.fonts);
                    screen.draw_pixmap(spec.rect.left, spec.rect.top, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                }
                crate::render::save_png_sheet(&screen, &format!("screen_{name}_{n:04}")).expect("sheet written");
            }
        }
    }
}

/// The garden view at four times of day, each world layer graded the way `World::render` grades it at that hour:
/// `GIOT_SHEET_DIR=<dir> cargo test --lib daylight_review -- --ignored`.
#[test]
#[ignore]
fn daylight_review() {
    let mut memory = settled_memory(MONDAY);
    memory.profile.affection = 700;
    let mut h = Harness::new(Config::default(), memory, at(MONDAY, 12, 0), 61);
    h.clock_jump();
    h.world.pending = Some(ShowRequest::GardenView);
    let mut shot = None;
    for n in 0..1_500 {
        if !h.world.wants_frames() {
            break;
        }
        let out = h.frame();
        if n > 90 && [LayerId::Garden, LayerId::Giot].iter().all(|id| out.layers.iter().any(|l| l.id == *id)) {
            shot = Some(out);
            break;
        }
    }
    let out = shot.expect("garden and Giọt on screen together");
    for (name, minute) in [("0700", 420), ("1200", 720), ("1730", 1050), ("2100", 1260)] {
        for (bg, backdrop) in [("dark", (60, 70, 90)), ("light", (226, 232, 240))] {
            let mut screen = tiny_skia::Pixmap::new(1920, 1080).expect("screen size");
            screen.fill(tiny_skia::Color::from_rgba8(backdrop.0, backdrop.1, backdrop.2, 255));
            for spec in &out.layers {
                let mut pm = tiny_skia::Pixmap::new(spec.rect.width() as u32, spec.rect.height() as u32).expect("layer size");
                h.world.render(spec.id, &mut pm.as_mut(), &mut h.fonts);
                if takes_daylight(spec.id) {
                    crate::render::kit::Grade::at(minute).apply(&mut pm.as_mut());
                }
                screen.draw_pixmap(spec.rect.left, spec.rect.top, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            }
            crate::render::save_png_sheet(&screen, &format!("daylight_{name}_{bg}")).expect("sheet written");
        }
    }
}

/// Whole-screen composites of preview shows (visitor and name tag, a cast scene, a face with a particle); writes into `$GIOT_SHEET_DIR`.
#[test]
#[ignore]
fn demo_screen_review() {
    let tra_sua = DemoMode::Cast(crate::demo::CastDemo::TraSua);
    let modes = [("lan", DemoMode::Lan, 120), ("chase", tra_sua, 20), ("sleepy", DemoMode::Mood(Mood::Sleepy), 120), ("may_me", DemoMode::Cast(crate::demo::CastDemo::MayMe), 120)];
    for (name, mode, every) in modes {
        let mut h = demo_harness(mode, 83);
        let mut chased = false;
        for n in 0..2_400 {
            if !h.world.wants_frames() {
                break;
            }
            if name == "chase" && !chased && n > 150 {
                if let Some(p) = h.show().filter(|s| s.test_bubble().is_some_and(|(_, c)| c.len() == 2)).and_then(|s| s.test_button(1)) {
                    chased = true;
                    h.click(p);
                    continue;
                }
            }
            let out = h.frame();
            let wanted = if name == "chase" { chased && n % every == 0 } else { n % every == every / 2 };
            if wanted && !out.layers.is_empty() {
                let mut screen = tiny_skia::Pixmap::new(1920, 1080).expect("screen size");
                screen.fill(tiny_skia::Color::from_rgba8(60, 70, 90, 255));
                for spec in &out.layers {
                    let mut pm = tiny_skia::Pixmap::new(spec.rect.width() as u32, spec.rect.height() as u32).expect("layer size");
                    h.world.render(spec.id, &mut pm.as_mut(), &mut h.fonts);
                    screen.draw_pixmap(spec.rect.left, spec.rect.top, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                }
                crate::render::save_png_sheet(&screen, &format!("demo_{name}_{n:04}")).expect("sheet written");
            }
        }
    }
}

#[test]
fn every_show_ends_on_its_own() {
    use crate::activity::ActivityKind;
    let mut requests = vec![
        ShowRequest::Summon,
        ShowRequest::GardenView,
        ShowRequest::SittingAlert,
        ShowRequest::WaterAfterDrink,
        ShowRequest::Celebrate { goal_reached: true, made_up: true },
        ShowRequest::Ambient(AmbientKind::HideSeek),
        ShowRequest::Reminder(crate::scheduler::RemindInfo { nag: 1, welcome_back: false, last_of_shift: true }),
    ];
    requests.extend(ActivityKind::AMBIENT.into_iter().map(|k| ShowRequest::Ambient(AmbientKind::Activity(k))));
    requests.extend((0..=8).map(|chapter| ShowRequest::Story { chapter, replay: true }));
    let scenes = Scenes::embedded().expect("scenes parse");
    requests.extend(scenes.scenes.iter().filter(|s| !s.id.starts_with("story_")).map(|s| ShowRequest::Scene(s.id.clone())));
    for (i, request) in requests.into_iter().enumerate() {
        let mut memory = settled_memory(MONDAY);
        memory.profile.affection = 700;
        memory.story.told = (0..=8).collect();
        let mut h = Harness::new(Config::default(), memory, at(MONDAY, 10, 0), 100 + i as u64);
        h.clock_jump();
        h.world.pending = Some(request.clone());
        let mut n = 0;
        while h.world.wants_frames() {
            n += 1;
            assert!(n < 120_000 / FRAME_MS, "{request:?} still running after 120 s");
            let out = h.frame();
            if n % 90 == 0 {
                render_all(&mut h, &out);
            }
        }
    }
}

#[test]
fn giot_thrown_out_of_an_ambient_moment_lands_and_leaves() {
    use crate::activity::ActivityKind;
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 10, 0), 71);
    h.clock_jump();
    h.world.pending = Some(ShowRequest::Ambient(AmbientKind::Activity(ActivityKind::Exercise)));
    assert!(h.until(5, |w| w.show.as_ref().is_some_and(|s| s.test_body_center().is_some())));
    let grab = h.show().and_then(|s| s.test_body_center()).expect("body on screen");
    let ev = |kind, pos: PointF, t| MouseEvent { layer: LayerId::Giot, kind, pos, t_ms: t };
    let t = h.mono();
    h.elapsed_ms += FRAME_MS;
    let mut input = h.input(vec![ev(MouseKind::LeftDown, grab, t + 1), ev(MouseKind::Move, grab.offset(0.0, -40.0), t + 20)]);
    input.left_down = true;
    h.world.on_frame(&input, &mut h.fonts);
    h.elapsed_ms += FRAME_MS;
    let mut input = h.input(vec![ev(MouseKind::Move, grab.offset(0.0, -300.0), t + 50)]);
    input.left_down = true;
    h.world.on_frame(&input, &mut h.fonts);
    assert!(h.show().is_some_and(|s| s.test_in_physics()), "the grab hands Giọt to physics");
    h.frame_with(vec![ev(MouseKind::LeftUp, grab.offset(0.0, -300.0), t + 80)]);
    assert!(h.until(30, |w| !w.wants_frames()), "falls, rests, then walks off");
}

#[test]
fn hide_and_seek_uses_the_windows_of_its_first_frame() {
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 10, 0), 83);
    let frame = RectF::new(500.0, 300.0, 1300.0, 900.0);
    h.windows = vec![crate::frame::WindowInfo {
        key: crate::frame::WindowKey(42),
        frame,
        visible: true,
        minimized: false,
        maximized: false,
        cloaked: false,
        foreground: true,
        z: 0,
    }];
    h.clock_jump();
    h.world.pending = Some(ShowRequest::Ambient(AmbientKind::HideSeek));
    assert!(h.world.frame_request().windows, "the first frame asks for windows");
    assert!(h.until(5, |w| w.show.as_ref().is_some_and(|s| s.test_clip_out() == Some(frame))), "Giọt hides behind the window");
}

#[test]
fn a_window_ride_reminder_held_in_talk_walks_the_window_top_and_keeps_its_bubble() {
    let mut memory = settled_memory(MONDAY);
    memory.profile.affection = 700;
    let mut cfg = Config::default();
    cfg.character.entrances = crate::config::EntranceSel::List(vec![EntranceId::WindowRide]);
    let mut h = Harness::new(cfg, memory, at(MONDAY, 10, 0), 91);
    let frame = RectF::new(300.0, 400.0, 1500.0, 900.0);
    h.windows = vec![crate::frame::WindowInfo {
        key: crate::frame::WindowKey(42),
        frame,
        visible: true,
        minimized: false,
        maximized: false,
        cloaked: false,
        foreground: true,
        z: 0,
    }];
    h.clock_jump();
    h.tick_until_show(5);
    assert!(h.until(30, |w| w.show.as_ref().is_some_and(|s| s.test_entrance() == Some(EntranceId::WindowRide) && s.test_bubble().is_some_and(|(_, c)| c.len() >= 2))), "the ride question is up");
    let mut xs = Vec::new();
    for _ in 0..(10_000 / FRAME_MS) {
        h.frame();
        let s = h.show().expect("the show stays up while the question is unanswered");
        assert!(s.test_bubble().is_some_and(|(_, c)| c.len() >= 2), "the bubble stays up while she walks");
        xs.push(s.test_body_center().expect("body on screen").x);
    }
    let spread = xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min);
    assert!(spread > 20.0, "walks along the window top while the question waits: {spread}");
    assert!(xs.iter().all(|x| (frame.left..=frame.right).contains(x)), "stays on the window");
}

#[test]
fn a_day_off_expects_no_drinking_pace_so_giot_is_not_withered() {
    let saturday = Date { year: 2026, month: 12, day: 19 };
    let mut skipped = Config::default();
    skipped.schedule.skip_dates = vec![MONDAY];
    for (cfg, date) in [(Config::default(), saturday), (skipped, MONDAY)] {
        let h = Harness::new(cfg, settled_memory(date), at(date, 16, 0), 5);
        assert_eq!(h.world.core.plumpness(at(date, 16, 0)), 1.0);
    }
    let h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 16, 0), 5);
    assert!(h.world.core.plumpness(at(MONDAY, 16, 0)) < crate::tuning::PLUMPNESS_DRY, "a workday afternoon without cups still reads as dry");
}

fn giot_clicks(h: &mut Harness, at: PointF, count: u64, gap_ms: u64) {
    let t = h.mono();
    let events = (0..count)
        .flat_map(|k| [MouseKind::LeftDown, MouseKind::LeftUp].map(|kind| MouseEvent { layer: LayerId::Giot, kind, pos: at, t_ms: t + k * gap_ms }))
        .collect();
    h.frame_with(events);
}

#[test]
fn ten_fast_pokes_play_the_split_from_apart_to_merged() {
    use crate::character::Pose;
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 10, 0), 61);
    h.clock_jump();
    h.world.on_summon(h.now(), h.mono());
    assert!(h.until(10, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some()), "Giọt has arrived and spoken");
    let body = h.show().and_then(|s| s.test_body_center()).expect("body on screen");
    giot_clicks(&mut h, body, 10, 200);
    h.wait(1_000);
    h.frame();
    let phase = match h.show().and_then(|s| s.test_pose()) {
        Some(Pose::Split { phase }) => phase,
        other => panic!("expected the split pose, got {other:?}"),
    };
    assert!((0.4..0.6).contains(&phase), "halfway through the play: {phase}");
    h.wait(1_500);
    h.frame();
    assert!(!matches!(h.show().and_then(|s| s.test_pose()), Some(Pose::Split { .. })), "the drops have merged back");
}

#[test]
fn clicking_the_visible_hand_finds_giot_in_hide_and_seek() {
    for seed in 0..40 {
        let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 10, 0), seed);
        h.clock_jump();
        h.world.pending = Some(ShowRequest::Ambient(AmbientKind::HideSeek));
        if !h.until(20, |w| w.show.as_ref().is_some_and(|s| s.test_hand().is_some())) {
            continue;
        }
        h.wait(3_000);
        h.frame();
        let hand = h.show().and_then(|s| s.test_hand()).expect("the hand still shows");
        let affection = h.world.memory().profile.affection;
        giot_clicks(&mut h, hand, 1, 0);
        assert!(h.until(60, |w| !w.wants_frames()));
        let m = h.world.memory();
        assert_eq!((m.hide.user_wins, m.hide.giot_wins), (1, 0), "seed {seed}");
        assert!(m.profile.affection > affection);
        return;
    }
    panic!("no seed hid with a hand");
}

#[test]
fn drinking_while_sulking_plays_the_make_up_on_every_drink_path() {
    let sulking = || {
        let mut memory = settled_memory(MONDAY);
        memory.profile.affection = crate::tuning::LEVEL_THRESHOLDS[1];
        let mut h = Harness::new(Config::default(), memory, at(MONDAY, 10, 0), 19);
        h.world.core.memory.emotion.sulk_until = Some(h.now().add_minutes(30));
        h.clock_jump();
        h
    };
    let mut h = sulking();
    h.world.on_menu(MenuCmd::Drink, h.now(), h.mono());
    assert!(matches!(h.world.pending, Some(ShowRequest::Celebrate { made_up: true, .. })), "{:?}", h.world.pending);
    assert!(h.until(30, |w| w.show.as_ref().and_then(|s| s.test_scene()).as_deref() == Some("make_up")), "the make-up scene plays before the celebration");

    let mut h = sulking();
    h.world.on_summon(h.now(), h.mono());
    assert!(h.until(10, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some()));
    h.world.on_menu(MenuCmd::Drink, h.now(), h.mono());
    h.frame();
    let (text, _) = h.show().and_then(|s| s.test_bubble()).expect("a line");
    assert!(["giận", "làm lành", "dỗi", "Huề", "dỗ"].iter().any(|f| text.contains(f)), "{text}");
}

#[test]
fn the_absence_opener_worries_first_then_reunites() {
    let mut memory = settled_memory(MONDAY);
    memory.today.absent_workdays = crate::tuning::ABSENT_WORKDAYS_MIN;
    let mut h = Harness::new(Config::default(), memory, at(MONDAY, 9, 0), 37);
    h.clock_jump();
    h.tick_until_show(5);
    assert!(h.until(10, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some()));
    let (first, _) = h.show().and_then(|s| s.test_bubble()).expect("first line");
    assert_eq!(first, "Cậu đi đâu mấy bữa nay? Tui tưởng cậu quên tui rồi...");
    assert!(h.until(20, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, _)| t != first)), "the reunion line follows");
}

/// Plays the reminder that opens with the anniversary of `days` and returns the scene it ran, who else was on stage, and the memory after.
fn anniversary_run(days: u32, told: Vec<u8>, seed: u64) -> (Option<String>, Vec<CharacterId>, Memory) {
    let mut memory = settled_memory(MONDAY);
    memory.profile.first_met = Some(MONDAY.add_days(-i64::from(days)));
    memory.anniversaries = ANNIVERSARIES.iter().map(|a| a.days).filter(|d| *d < days).collect();
    memory.story.told = told;
    let mut h = Harness::new(Config::default(), memory, at(MONDAY, 9, 0), seed);
    h.clock_jump();
    h.tick_until_show(5);
    let (mut scene, mut others) = (None, Vec::new());
    h.play_observed(300, |show| {
        scene = scene.take().or_else(|| show.test_scene());
        others.extend(show.test_other().filter(|o| !others.contains(o)));
    });
    (scene, others, h.world.memory().clone())
}

#[test]
fn an_anniversary_before_chapter_3_is_celebrated_by_giot_alone() {
    for a in ANNIVERSARIES {
        let (scene, others, memory) = anniversary_run(a.days, vec![0, 1, 2], 5 + u64::from(a.days));
        assert_eq!(scene.as_deref(), Some(a.solo_scene));
        assert!(others.is_empty(), "{}: {others:?} on stage", a.solo_scene);
        assert!(memory.anniversaries.contains(&a.days), "the milestone is celebrated");
        assert!(memory.accessories.contains(&a.gift), "the gift is unlocked");
    }
}

#[test]
fn an_anniversary_after_chapter_3_brings_may_me() {
    for a in ANNIVERSARIES {
        let (scene, others, memory) = anniversary_run(a.days, vec![0, 1, 2, 3], 9 + u64::from(a.days));
        assert_eq!(scene.as_deref(), Some(a.scene));
        assert!(others.contains(&CharacterId::MayMe), "{}: {others:?} on stage", a.scene);
        assert!(memory.anniversaries.contains(&a.days) && memory.accessories.contains(&a.gift));
    }
}

#[test]
fn may_me_never_shows_before_chapter_3_in_normal_play() {
    use crate::activity::ActivityKind;
    let mut requests = vec![ShowRequest::Summon, ShowRequest::GardenView, ShowRequest::SittingAlert, ShowRequest::WaterAfterDrink, ShowRequest::Ambient(AmbientKind::HideSeek)];
    requests.extend(ActivityKind::AMBIENT.into_iter().map(|k| ShowRequest::Ambient(AmbientKind::Activity(k))));
    requests.extend(["tra_sua_visit", "cuc_da_visit", "make_up", "morning_ask", "harvest", "visit", "level_up_2", "level_up_3", "level_up_4"].map(|id| ShowRequest::Scene(id.to_string())));
    requests.extend((0..=2).map(|chapter| ShowRequest::Story { chapter, replay: false }));
    for (i, request) in requests.into_iter().enumerate() {
        let mut memory = settled_memory(MONDAY);
        memory.profile.affection = 700;
        memory.story.told = vec![0, 1, 2];
        let mut h = Harness::new(Config::default(), memory, at(MONDAY, 10, 0), 300 + i as u64);
        h.clock_jump();
        h.world.pending = Some(request.clone());
        let mut others = Vec::new();
        h.play_observed(300, |show| others.extend(show.test_other().filter(|o| !others.contains(o))));
        assert!(!others.contains(&CharacterId::MayMe), "{request:?} brought her out before chapter 3");
    }
}

#[test]
fn a_game_blocks_a_due_reminder_which_then_appears_when_the_game_ends() {
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 9, 0), 21);
    h.clock_jump();
    let fx = h.world.on_menu(MenuCmd::Play(GameId::CatchDrops), h.now(), h.mono());
    h.effects.extend(fx);
    h.frame();
    h.frame();
    assert!(h.show().is_some_and(|s| s.test_game_running()), "the game is on screen");
    let layers = h.frame().layers;
    assert!(layers.iter().any(|l| l.id == LayerId::Game && l.visible), "the game layer is up");
    h.wait(3 * 60_000);
    h.tick();
    assert!(h.world.pending.is_none() && h.world.memory().scheduler.last_remind.is_none(), "the due reminder waits while the game runs");
    let quit = MouseEvent { layer: LayerId::Game, kind: MouseKind::RightDown, pos: PointF::new(0.0, 0.0), t_ms: h.mono() + FRAME_MS };
    h.frame_with(vec![quit]);
    assert!(h.until(60, |w| !w.wants_frames()), "the quit ends the show");
    let m = h.world.memory();
    assert_eq!((m.games.played(GameId::CatchDrops), m.games.best(GameId::CatchDrops), m.collection.counters.games_won), (1, 0, 0), "a quit counts as played only");
    h.tick();
    assert!(matches!(h.world.pending, Some(ShowRequest::Reminder(_))), "the reminder shows up right after the game");
}

#[test]
fn a_calendar_egg_plays_its_scene_once_a_day_and_is_recorded() {
    let noel = Date { year: 2026, month: 12, day: 24 };
    let mut h = Harness::new(Config::default(), settled_memory(noel), at(noel, 9, 0), 8);
    h.clock_jump();
    h.world.core.memory.scheduler.next_remind = Some(at(noel, 15, 0));
    h.tick();
    assert_eq!(h.world.pending, Some(ShowRequest::Egg(EasterEgg::Noel)));
    h.play_through(120);
    let m = h.world.memory();
    assert!(m.collection.eggs.contains(&EasterEgg::Noel) && m.today.eggs.contains(&EasterEgg::Noel));
    h.wait(60_000);
    h.tick();
    assert!(h.world.pending.is_none() && !h.world.wants_frames(), "the same egg never plays twice in a day");
}

#[test]
fn the_tray_menu_offers_both_new_submenus() {
    let h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 9, 0), 1);
    let model = tray::build_menu(&h.world.menu_state(false));
    let submenu = |label: &str| model.items.iter().any(|i| matches!(i, tray::MenuItem::Submenu { label: l, .. } if l == label));
    assert!(submenu("Chơi với Giọt") && submenu("Bộ sưu tập"));
}

// Round 2: progress, cards, performances, Pomodoro, pet mode, the panel, machine remarks, updates.

use crate::director::CardKind;
use crate::economy::{EarnSource, ItemRef};
use crate::machine::{Battery, MachineState};
use crate::panel::PanelAction;
use crate::quests::{ActiveQuest, QuestMetric};

fn first_quest(h: &Harness, metric: QuestMetric) -> String {
    h.world.core.catalogs.quests.quests.iter().find(|q| q.metric == metric && !q.weekly).expect("a quest of this metric").id.clone()
}

fn layers_of(out: &FrameOutput) -> Vec<LayerId> {
    out.layers.iter().map(|l| l.id).collect()
}

#[test]
fn a_cup_finishes_a_quest_pays_dew_pastes_a_sticker_and_giot_says_so() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 41);
    h.clock_jump();
    let id = first_quest(&h, QuestMetric::Cups);
    h.world.core.memory.quests.today = vec![ActiveQuest { id, target: 1, progress: 0, done: false }];
    h.world.core.memory.quests.date = Some(MONDAY);
    let dew = h.world.memory().wallet.dew;
    h.world.on_menu(MenuCmd::Drink, now, h.mono());
    let m = h.world.memory();
    assert!(m.quests.today[0].done, "the cup counted for the quest");
    assert!(m.wallet.dew >= dew + economy::earn_amount(EarnSource::Cup, 1) + economy::earn_amount(EarnSource::Quest, 1), "the cup and the quest paid");
    assert_eq!(m.quests.perfect_days, 1, "the only quest of the day was the last one");
    assert!(!m.stickers.owned.is_empty(), "a finished quest pastes a sticker");
    assert!(h.world.core.remarks.iter().any(|r| r.ctx == Ctx::QuestAllDone));
    h.play_through(90);
    assert!(h.world.core.remarks.is_empty(), "Giọt said what she owed or the show dropped it");
}

#[test]
fn the_morning_draw_gives_three_quests_once_a_day() {
    let now = at(MONDAY, 9, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 3);
    h.clock_jump();
    assert_eq!(h.world.memory().quests.today.len(), crate::tuning::QUESTS_PER_DAY);
    assert!(h.world.core.quest_new_pending);
    let drawn = h.world.memory().quests.today.clone();
    h.tick();
    assert_eq!(h.world.memory().quests.today, drawn, "the same day keeps its quests");
    assert_eq!(h.world.menu_state(false).quests.len(), crate::tuning::QUESTS_PER_DAY);
    let mut off = Config::default();
    off.progress.quests = false;
    let mut h = Harness::new(off, settled_memory(MONDAY), now, 3);
    h.clock_jump();
    assert!(h.world.memory().quests.today.is_empty() && h.world.menu_state(false).quests.is_empty());
}

#[test]
fn the_quest_card_and_the_fact_card_are_shows_with_buttons() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 17);
    h.clock_jump();
    h.world.on_menu(MenuCmd::QuestCard, now, h.mono());
    assert_eq!(h.world.pending, Some(ShowRequest::Card(CardKind::Quests)));
    assert!(h.until(30, |w| w.show.as_ref().is_some_and(|s| s.test_paper() && s.test_button(0).is_some())), "the card and its [Đóng] button come up");
    let out = h.frame();
    assert!(layers_of(&out).contains(&LayerId::Card));
    h.wait(3_000);
    h.frame();
    let p = h.show().and_then(|s| s.test_button(0)).expect("the button");
    h.click(p);
    assert!(h.until(30, |w| !w.wants_frames()), "closing the card ends the show");

    h.world.on_menu(MenuCmd::Fact, h.now(), h.mono());
    assert!(h.until(30, |w| w.show.as_ref().is_some_and(|s| s.test_paper() && s.test_button(0).is_some())));
    h.wait(3_000);
    h.frame();
    let p = h.show().and_then(|s| s.test_button(0)).expect("[Hay quá!]");
    h.click(p);
    let m = h.world.memory();
    assert_eq!(m.collection.counters.facts_told, 1);
    assert_eq!(m.collection.counters.facts_liked, 1, "[Hay quá!] is counted and teaches the topic");
    assert!(m.facts.seen_count() == 1 && m.today.facts_told == 1);
}

#[test]
fn a_performance_plays_to_the_bow_then_is_logged_counted_and_paid() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 29);
    h.clock_jump();
    let dew = h.world.memory().wallet.dew;
    h.world.on_menu(MenuCmd::PerformRandom, now, h.mono());
    assert_eq!(h.world.pending, Some(ShowRequest::Perform(None)));
    let mut performed = false;
    h.play_observed(120, |s| performed |= matches!(s.test_pose(), Some(crate::character::Pose::Bow { .. } | crate::character::Pose::Moonwalk { .. } | crate::character::Pose::Magic { .. } | crate::character::Pose::Juggle { .. } | crate::character::Pose::Beatbox { .. } | crate::character::Pose::Puppet { .. })));
    assert!(performed, "a routine pose was on screen");
    let m = h.world.memory();
    assert_eq!(m.perform.counts.iter().sum::<u32>(), 1);
    assert_eq!(m.collection.counters.performances, 1);
    assert_eq!(m.wallet.dew, dew + economy::earn_amount(EarnSource::Performance, 1));
    assert!(!h.world.menu_state(false).tricks.is_empty(), "the tray lists the unlocked tricks");
}

#[test]
fn a_pomodoro_shows_the_companion_holds_reminders_and_asks_for_water_at_the_break() {
    let now = at(MONDAY, 9, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 53);
    h.clock_jump();
    h.world.on_menu(MenuCmd::PomodoroToggle, now, h.mono());
    assert!(h.world.core.pomodoro.is_some() && h.world.wants_frames(), "the focus Giọt keeps frames running");
    assert!(h.until(60, |w| w.show.is_none() && w.pending.is_none() && w.core.remarks.is_empty()), "her start line ends");
    let out = h.frame();
    assert!(layers_of(&out).contains(&LayerId::Companion), "after her start line she sits on the companion layer");
    assert!(h.world.anim_fps() <= 30, "at its own low frame rate");
    for _ in 0..30 {
        h.wait(60_000);
        h.tick();
        assert!(!matches!(h.world.pending, Some(ShowRequest::Reminder(_))), "a reminder waits out the focus round");
        if h.world.core.pomo_break.is_some() {
            break;
        }
    }
    assert_eq!(h.world.memory().pomodoro.rounds_today, 1);
    assert_eq!(h.world.memory().collection.counters.pomodoros, 1);
    h.frame();
    assert!(h.show().is_some(), "the break prompt starts as soon as the stage is free");
    h.world.on_menu(MenuCmd::PomodoroToggle, h.now(), h.mono());
    assert!(h.world.core.pomodoro.is_none(), "the toggle stops a running session");
}

#[test]
fn pet_mode_keeps_a_small_layer_alive_and_hides_while_an_app_is_fullscreen() {
    let now = at(MONDAY, 9, 0);
    let mut cfg = Config::default();
    cfg.pet.enabled = true;
    let mut h = Harness::new(cfg, settled_memory(MONDAY), now, 61);
    h.clock_jump();
    assert!(h.world.wants_frames(), "pet mode is the one thing that keeps the timer running with nothing else shown");
    assert_eq!(h.world.anim_fps(), 15);
    let out = h.frame();
    assert_eq!(layers_of(&out), vec![LayerId::Companion]);
    let mut input = h.input(Vec::new());
    input.fullscreen = true;
    let out = h.world.on_frame(&input, &mut h.fonts);
    assert!(out.layers.is_empty(), "hidden while an app is fullscreen");
    assert_eq!(h.world.anim_fps(), 2, "and only polling for the end of it");
    let mut off = Config::default();
    off.pet.enabled = false;
    let h = Harness::new(off, settled_memory(MONDAY), now, 61);
    assert!(!h.world.wants_frames(), "everything released as before");
}

#[test]
fn the_panel_opens_takes_purchases_and_closes_on_esc_focus_loss_or_the_close_action() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 71);
    h.clock_jump();
    h.take_effects();
    let open = h.world.on_menu(MenuCmd::OpenPanel(4), now, h.mono());
    assert!(open.contains(&Effect::PanelFocus(true)) && h.world.panel_open());
    let out = h.frame();
    assert_eq!(layers_of(&out), vec![LayerId::Panel]);
    assert!(h.world.anim_fps() <= crate::panel::PANEL_FPS, "the panel alone runs at its own rate");
    let rect = out.layers[0].rect;
    let mut sheet = tiny_skia::Pixmap::new(rect.width() as u32, rect.height() as u32).expect("pixmap");
    h.world.render(LayerId::Panel, &mut sheet.as_mut(), &mut h.fonts);
    assert!(sheet.data().iter().any(|b| *b != 0), "the shop tab draws its paper");

    let item = h.world.core.catalogs.shop.entries.iter().find(|e| e.stock == crate::shop::Stock::Basic && e.unlock.is_none()).expect("a basic entry").item;
    h.world.core.memory.wallet.dew = 5_000;
    h.world.apply_panel_action(PanelAction::Buy(item), MONDAY);
    assert!(economy::has(h.world.memory(), item) && h.world.memory().wallet.dew < 5_000, "bought and paid");
    assert!(h.world.core.remarks.iter().any(|r| r.ctx == Ctx::ShopBuy));

    h.world.on_key(crate::panel::PanelKey::Esc);
    h.frame();
    assert!(!h.world.panel_open(), "Esc closes it");
    assert!(h.take_effects().contains(&Effect::PanelFocus(false)));
    h.world.on_menu(MenuCmd::OpenPanel(0), h.now(), h.mono());
    h.world.on_panel_focus_lost();
    h.frame();
    assert!(!h.world.panel_open(), "losing the foreground closes it");
}

#[test]
fn a_giant_fertilizer_works_on_a_fruiting_plant_and_a_decoration_grant_unlocks_it() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 5);
    h.clock_jump();
    let c = &mut h.world.core;
    c.memory.garden.growth = *crate::tuning::STAGE_THRESHOLDS.last().expect("stages");
    economy::grant(&mut c.memory, ItemRef::Fertilizer(crate::garden::FertilizerKind::Giant));
    let stage_before = c.memory.garden.giant;
    c.apply_item_action(PanelAction::Use(ItemRef::Fertilizer(crate::garden::FertilizerKind::Giant)), MONDAY);
    assert!(c.memory.garden.giant > stage_before, "the giant fertilizer jumps stages at once");
    assert!(c.remarks.iter().any(|r| r.ctx == Ctx::FertilizerUsed) && c.remarks.iter().any(|r| r.ctx == Ctx::GiantStage));
    assert!(economy::grant(&mut c.memory, ItemRef::Decor(crate::house::DecorId(3))));
    assert!(c.memory.house.unlocked.contains(&3));
}

#[test]
fn a_machine_remark_plays_one_line_with_its_number_and_counts_as_said_today() {
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 83);
    h.clock_jump();
    h.world.core.memory.scheduler.next_remind = Some(now.add_seconds(3 * 3600));
    h.world.core.memory.scheduler.last_remind = None;
    let battery = MachineState { battery: Some(Battery { percent: 15, charging: false, on_ac: false }), uptime_hours: 1, monitors: 1 };
    let input = TickInput { now, idle_seconds: 0, locked: false, busy: false, showing: false, machine: battery };
    h.world.on_tick(&input, h.mono(), &LanInbox::default());
    assert_eq!(h.world.pending, Some(ShowRequest::Machine(crate::machine::MachineEvent::BatteryLow)));
    assert!(h.world.memory().today.machine.contains(&crate::machine::MachineEvent::BatteryLow));
    h.play_through(60);
    h.world.on_tick(&input, h.mono(), &LanInbox::default());
    assert_eq!(h.world.pending, None, "once a day");
}

#[test]
fn a_found_update_is_announced_once_and_the_status_reaches_the_panel() {
    use crate::update::{UpdateStatus, Version};
    let now = at(MONDAY, 10, 0);
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), now, 97);
    h.clock_jump();
    let newer = Version { major: 9, minor: 0, patch: 0 };
    h.world.on_update_step(UpdateStatus::Available { version: newer }, now);
    assert_eq!(h.world.update_status(), &UpdateStatus::Available { version: newer });
    assert_eq!(h.world.pending, Some(ShowRequest::Remark), "Giọt says update_found");
    assert_eq!(h.world.menu_state(false).update.as_deref(), Some("Cập nhật lên 9.0.0"));
    h.world.pending = None;
    h.world.on_update_step(UpdateStatus::ReadyToInstall { version: newer }, now);
    assert_eq!(h.world.pending, None, "the same version is announced once");
    let check = h.world.on_menu(MenuCmd::CheckUpdate, now, h.mono());
    assert!(h.world.panel_open() && !check.contains(&Effect::UpdateCheck), "with an update ready the menu row opens the About tab");
}

/// Two coworkers on one simulated LAN: each harness hands the other the datagrams it sent.
fn neighbor_inbox(from: &str, cfg: &Config, extra: Vec<String>) -> LanInbox {
    let packet = Packet {
        room: cfg.lan.room.clone(),
        nick: from.into(),
        level: 2,
        cups: 3,
        goal: 8,
        mood: Mood::Happy,
        accessory: None,
        plant: crate::garden::PlantKind::Orange,
        stage: crate::garden::GardenStage::Sprout,
    };
    let src = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20));
    let mut datagrams = vec![(src, lan::encode(&packet).into_bytes())];
    datagrams.extend(extra.into_iter().map(|l| (src, l.into_bytes())));
    LanInbox { datagrams, own_ips: Vec::new(), nets: Vec::new() }
}

/// Frames with a Tick every 30 s (a reminder that got the stage first ends by itself) until `pred` holds.
fn until_ticking(h: &mut Harness, max_s: u64, pred: impl Fn(&World) -> bool) -> bool {
    for _ in 0..max_s / 30 {
        if h.until(30, &pred) {
            return true;
        }
        h.tick();
    }
    pred(&h.world)
}

fn lan_tick(h: &mut Harness, inbox: &LanInbox) -> Vec<Effect> {
    let input = TickInput { now: h.now(), idle_seconds: 0, locked: false, busy: false, showing: h.world.wants_frames(), machine: Default::default() };
    h.world.on_tick(&input, h.mono(), inbox)
}

fn social_sent(effects: &[Effect]) -> Vec<crate::coworker::SocialMsg> {
    effects.iter().filter_map(|e| if let Effect::LanSend(l) = e { crate::coworker::decode_social(l.as_bytes(), "").ok().or_else(|| crate::coworker::decode_social(l.as_bytes(), &Config::default().lan.room).ok()) } else { None }).collect()
}

#[test]
fn a_tease_reaches_the_neighbor_who_can_tease_back() {
    use crate::coworker::{CoworkerAct, SocialBody, SocialMsg, TeaseKind};
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    assert!(h.world.menu_state(false).coworkers, "socket open and nickname set");
    let fx = h.world.coworker(CoworkerAct::Tease { to: "Minh".into(), kind: TeaseKind::Pillow }, h.now(), h.mono());
    assert_eq!(social_sent(&fx), vec![SocialMsg { from: "Lan".into(), to: "Minh".into(), body: SocialBody::Tease(TeaseKind::Pillow) }]);
    let again = h.world.coworker(CoworkerAct::Tease { to: "Minh".into(), kind: TeaseKind::Splash }, h.now(), h.mono());
    assert!(social_sent(&again).is_empty(), "cooldown");
    assert!(h.until(30, |w| w.show.is_none() && w.pending.is_none()));

    // Minh teases us: Giọt reacts with [Trêu lại!], and the answer goes back to Minh.
    h.wait(TEASE_WAIT_MS);
    let tease = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh".into(), to: "Lan".into(), body: SocialBody::Tease(TeaseKind::Tickle) });
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, vec![tease]));
    assert_eq!(h.world.memory().coworker.teases_got, 1);
    assert!(until_ticking(&mut h, 900, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, c)| t.contains("Minh") && c.len() == 2)));
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    h.effects.clear();
    h.answer(0);
    assert!(social_sent(&h.effects).iter().any(|m| m.to == "Minh" && m.body == SocialBody::Tease(TeaseKind::Tickle)), "teased back");
}

const TEASE_WAIT_MS: u64 = crate::coworker::TEASE_COOLDOWN_MS + 1000;

#[test]
fn a_stranger_or_a_message_for_someone_else_does_nothing() {
    use crate::coworker::{SocialBody, SocialMsg, TeaseKind};
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    let to_other = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh".into(), to: "Hoa".into(), body: SocialBody::Tease(TeaseKind::Pillow) });
    let stranger = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Ai đó".into(), to: "Lan".into(), body: SocialBody::Tease(TeaseKind::Pillow) });
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, vec![to_other, stranger]));
    assert_eq!(h.world.memory().coworker.teases_got, 0);
    assert_eq!(h.world.lan_snapshot().1.rejects[lan::Reject::Stranger.index()], 1);
}

#[test]
fn an_accepted_invitation_makes_one_tree_both_cups_water() {
    use crate::coworker::{CoworkerAct, SocialBody, SocialMsg};
    let cfg = lan_config();
    let mut minh_cfg = lan_config();
    minh_cfg.lan.nickname = "Minh".into();
    let mut lan_h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    let mut minh = Harness::new(minh_cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 6);
    lan_h.clock_jump();
    minh.clock_jump();
    lan_tick(&mut lan_h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    lan_tick(&mut minh, &neighbor_inbox("Lan", &cfg, Vec::new()));

    let fx = lan_h.world.coworker(CoworkerAct::InviteTree { to: "Minh".into() }, lan_h.now(), lan_h.mono());
    let invite: Vec<String> = fx.iter().filter_map(|e| if let Effect::LanSend(l) = e { l.starts_with("GIOT|2|").then(|| l.clone()) } else { None }).collect();
    assert_eq!(invite.len(), 1);
    let tree = lan_h.world.memory().coworker.tree.clone().expect("our tree");
    assert_eq!(lan_h.world.memory().coworker.invited, vec!["Minh".to_string()]);

    lan_tick(&mut minh, &neighbor_inbox("Lan", &cfg, invite));
    assert!(until_ticking(&mut minh, 900, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, c)| t.contains("tưới") && c.len() == 2)));
    minh.effects.clear();
    minh.answer(0);
    assert!(minh.world.memory().coworker.tree.as_ref().is_some_and(|t| t.same(&tree.owner, tree.seed) && t.has("Minh")));
    let state: Vec<String> = minh.effects.iter().filter_map(|e| if let Effect::LanSend(l) = e { l.contains("|tree|").then(|| l.clone()) } else { None }).collect();
    assert!(!state.is_empty(), "Minh tells the room");

    // Minh drinks; his tree state reaches us and we count it.
    minh.world.on_menu(MenuCmd::Drink, minh.now(), minh.mono());
    let minh_tree = minh.world.memory().coworker.tree.clone().expect("minh's copy");
    assert_eq!(minh_tree.total(), 1);
    let gossip = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh".into(), to: crate::coworker::EVERYONE.into(), body: SocialBody::Tree(minh_tree) });
    lan_h.wait(60_000);
    lan_tick(&mut lan_h, &neighbor_inbox("Minh", &cfg, vec![gossip]));
    lan_h.world.on_menu(MenuCmd::Drink, lan_h.now(), lan_h.mono());
    let ours = lan_h.world.memory().coworker.tree.clone().expect("our copy");
    assert_eq!(ours.total(), 2, "{ours:?}");
    assert!(lan_h.world.memory().coworker.invited.is_empty(), "Minh joined");
}

#[test]
fn a_visit_sends_giot_away_and_brings_it_home() {
    use crate::coworker::CoworkerAct;
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    let fx = h.world.coworker(CoworkerAct::Visit { to: "Minh".into() }, h.now(), h.mono());
    assert!(fx.iter().any(|e| matches!(e, Effect::LanSend(l) if l.ends_with("|Lan|Minh|visit"))));
    assert_eq!(h.world.memory().coworker.visits_out, 1);
    assert!(until_ticking(&mut h, 900, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, _)| t.contains("Minh"))));
    assert!(h.until(40, |w| w.show.is_none()));
    h.wait(crate::coworker::VISIT_AWAY_MS);
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    h.frame();
    assert!(until_ticking(&mut h, 900, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, _)| t.contains("về rồi"))));
}

#[test]
fn a_neighbor_visit_plays_the_visit_scene_with_that_neighbor() {
    use crate::coworker::{SocialBody, SocialMsg};
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    let visit = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh".into(), to: "Lan".into(), body: SocialBody::Visit });
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, vec![visit]));
    assert!(until_ticking(&mut h, 900, |w| w.show.as_ref().and_then(|s| s.test_scene()).as_deref() == Some("visit")), "after the reminder, at least five minutes from it");
    assert!(h.until(20, |w| w.show.as_ref().is_some_and(|s| s.test_other() == Some(CharacterId::Visitor))));
}

#[test]
fn the_shared_tree_ripens_pays_everyone_and_sows_the_next_season() {
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    let mut tree = crate::coworker::SharedTree::new("Lan", 9, crate::garden::PlantKind::Orange);
    tree.members.push(crate::coworker::TreeMember { nick: "Minh".into(), waterings: crate::coworker::TREE_CYCLE - 1 });
    h.world.core.memory.coworker.tree = Some(tree);
    let dew = h.world.memory().wallet.dew;
    h.world.on_menu(MenuCmd::Drink, h.now(), h.mono());
    let c = &h.world.memory().coworker;
    assert_eq!((c.tree_harvested, c.tree_harvests), (1, 1));
    assert!(h.world.memory().garden.basket.iter().any(|e| e.plant == crate::garden::PlantKind::Orange && e.count >= 1));
    assert!(h.world.memory().wallet.dew > dew, "paid for the harvest");
    let t = c.tree.clone().expect("tree");
    assert_eq!((t.stage(), t.seasons()), (crate::garden::GardenStage::Seed, 1));
    let ripe = |s: &crate::coworker::SocialShow| matches!(s, crate::coworker::SocialShow::Tree { text, fruit: Some(crate::garden::PlantKind::Orange) } if text.contains("chín"));
    assert!(h.world.core.cowork.queue.iter().any(ripe), "Giọt shows the fruit put in the basket");
    assert!(crate::achievement::earned(h.world.memory(), &cfg.schedule).contains(&crate::achievement::Achievement::SharedHarvest));
    h.world.on_menu(MenuCmd::Drink, h.now(), h.mono());
    assert_eq!(h.world.memory().coworker.tree_harvests, 1, "one season pays once");
}

#[test]
fn teases_that_pile_up_play_as_one_appearance() {
    use crate::coworker::{SocialShow, TeaseKind};
    let mut h = Harness::new(lan_config(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    for from in ["Minh", "Hoa", "Minh", "Tú"] {
        h.world.core.queue_social(SocialShow::Teased { from: from.into(), kind: TeaseKind::Pillow, also: Vec::new() });
    }
    let q: Vec<_> = h.world.core.cowork.queue.iter().cloned().collect();
    assert_eq!(q, vec![SocialShow::Teased { from: "Minh".into(), kind: TeaseKind::Pillow, also: vec!["Hoa".into(), "Tú".into()] }]);
}

#[test]
fn a_reminder_during_a_visit_brings_giot_home_first() {
    use crate::coworker::CoworkerAct;
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    h.world.coworker(CoworkerAct::Visit { to: "Minh".into() }, h.now(), h.mono());
    assert!(h.until(60, |w| w.show.is_none() && w.pending.is_none()));
    h.world.core.cowork.queue.clear();
    h.world.pending = Some(ShowRequest::Reminder(crate::scheduler::RemindInfo { nag: 0, welcome_back: false, last_of_shift: false }));
    assert!(h.until(30, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, _)| t.contains("chạy từ chỗ Minh về"))));
    assert!(h.world.core.cowork.away.is_none(), "home again; no separate homecoming later");
}

#[test]
fn a_coworker_who_renamed_keeps_watering_the_tree_under_the_new_name() {
    use crate::coworker::{SharedTree, SocialBody, SocialMsg, TreeMember};
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    let mut mine = SharedTree::new("Lan", 4, crate::garden::PlantKind::Apple);
    mine.members.push(TreeMember { nick: "Minh".into(), waterings: 7 });
    h.world.core.memory.coworker.tree = Some(mine.clone());
    let mut theirs = mine.clone();
    theirs.members.push(TreeMember { nick: "Minh Anh".into(), waterings: 2 });
    let gossip = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh Anh".into(), to: crate::coworker::EVERYONE.into(), body: SocialBody::Tree(theirs) });
    let stranger = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh Anh".into(), to: crate::coworker::EVERYONE.into(), body: SocialBody::Tree({
        let mut t = mine.clone();
        t.members.push(TreeMember { nick: "Kẻ lạ".into(), waterings: 50 });
        t
    }) });
    lan_tick(&mut h, &neighbor_inbox("Minh Anh", &cfg, vec![gossip]));
    let t = h.world.memory().coworker.tree.clone().expect("tree");
    assert!(t.has("Minh Anh") && t.has("Minh"), "{t:?}");
    assert_eq!(t.total(), 9, "the old name keeps its count, nothing counted twice");
    h.wait(60_000);
    lan_tick(&mut h, &neighbor_inbox("Minh Anh", &cfg, vec![stranger]));
    assert!(!h.world.memory().coworker.tree.as_ref().is_some_and(|t| t.has("Kẻ lạ")), "only the sender itself may join this way");
}

#[test]
fn a_tease_shows_even_while_the_receiver_has_the_notebook_open() {
    use crate::coworker::{SocialBody, SocialMsg, TeaseKind};
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 20), 5);
    h.clock_jump();
    h.world.on_menu(MenuCmd::OpenPanel(9), h.now(), h.mono());
    h.frame();
    assert!(h.world.panel_open());
    let tease = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh".into(), to: "Lan".into(), body: SocialBody::Tease(TeaseKind::Pillow) });
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, vec![tease]));
    assert!(until_ticking(&mut h, 300, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, _)| t.contains("Minh"))), "the tease plays while the notebook is open");
    assert!(h.world.core.coworker_view().recent.iter().any(|l| l.contains("Minh") && l.contains("Ném gối")), "and is listed in the tab");
}


/// A tree we share with Minh (and Minh online on our side).
fn tree_with_minh(h: &mut Harness, cfg: &Config, minh_waterings: u32) -> crate::coworker::SharedTree {
    h.clock_jump();
    lan_tick(h, &neighbor_inbox("Minh", cfg, Vec::new()));
    let mut tree = crate::coworker::SharedTree::new("Lan", 9, crate::garden::PlantKind::Orange);
    tree.members.push(crate::coworker::TreeMember { nick: "Minh".into(), waterings: minh_waterings });
    h.world.core.memory.coworker.tree = Some(tree.clone());
    tree
}

fn gossip_from(from: &str, cfg: &Config, tree: crate::coworker::SharedTree) -> String {
    use crate::coworker::{SocialBody, SocialMsg, EVERYONE};
    crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: from.into(), to: EVERYONE.into(), body: SocialBody::Tree(tree) })
}

#[test]
fn a_tree_members_gossip_does_not_use_up_the_gate_for_their_teases() {
    use crate::coworker::{SocialBody, SocialMsg, TeaseKind};
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    let tree = tree_with_minh(&mut h, &cfg, 3);
    // Ten minutes of Minh's copy, once a minute, as every member sends it.
    for _ in 0..10 {
        h.wait(60_000);
        lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, vec![gossip_from("Minh", &cfg, tree.clone())]));
    }
    let tease = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh".into(), to: "Lan".into(), body: SocialBody::Tease(TeaseKind::Splash) });
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, vec![tease]));
    assert_eq!(h.world.memory().coworker.teases_got, 1, "the tease got through");
    assert_eq!(h.world.lan_snapshot().1.rejects[lan::Reject::Stranger.index()], 0);
}

#[test]
fn leaving_the_tree_takes_two_clicks_and_the_rooms_gossip_does_not_bring_it_back() {
    use crate::coworker::CoworkerAct;
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    let tree = tree_with_minh(&mut h, &cfg, 3);
    h.world.coworker(CoworkerAct::LeaveTree, h.now(), h.mono());
    assert!(h.world.memory().coworker.tree.is_some() && h.world.core.coworker_view().leave_armed, "the first click only asks");
    h.world.coworker(CoworkerAct::LeaveTree, h.now(), h.mono());
    assert!(h.world.memory().coworker.tree.is_none(), "the second leaves");
    h.wait(60_000);
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, vec![gossip_from("Minh", &cfg, tree.clone())]));
    assert!(h.world.memory().coworker.tree.is_none(), "Minh's copy still lists us, and that does not count as coming back");
    // Another act in between disarms the button.
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    tree_with_minh(&mut h, &cfg, 3);
    h.world.coworker(CoworkerAct::LeaveTree, h.now(), h.mono());
    h.world.coworker(CoworkerAct::Visit { to: "Minh".into() }, h.now(), h.mono());
    h.world.coworker(CoworkerAct::LeaveTree, h.now(), h.mono());
    assert!(h.world.memory().coworker.tree.is_some());
}

#[test]
fn joining_a_tree_of_many_seasons_pays_none_of_the_seasons_before_us() {
    use crate::coworker::{SharedTree, TreeMember, TREE_CYCLE};
    let mut cfg = lan_config();
    cfg.lan.nickname = "Hoa".into();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    let invitation = SharedTree::new("Minh", 31, crate::garden::PlantKind::Apple);
    assert!(h.world.core.join_tree(invitation.clone()));
    assert!(h.world.memory().coworker.tree.as_ref().is_some_and(|t| t.has("Hoa")));
    h.world.on_menu(MenuCmd::Drink, h.now(), h.mono());
    assert!(!h.world.core.join_tree(invitation), "an invitation answered twice does not reset our copy");
    assert_eq!(h.world.memory().coworker.tree.as_ref().map(|t| t.total()), Some(1));

    let (dew, basket) = (h.world.memory().wallet.dew, h.world.memory().garden.basket.clone());
    let mut room = SharedTree::new("Minh", 31, crate::garden::PlantKind::Apple);
    room.members[0].waterings = 2 * TREE_CYCLE + 40;
    room.members.push(TreeMember { nick: "Hoa".into(), waterings: 0 });
    h.wait(60_000);
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, vec![gossip_from("Minh", &cfg, room)]));
    let c = &h.world.memory().coworker;
    assert_eq!((c.tree_harvested, c.tree_harvests, c.tree_unsynced), (2, 0, false), "two seasons picked before we came");
    assert_eq!((h.world.memory().wallet.dew, &h.world.memory().garden.basket), (dew, &basket));
    assert_eq!(c.tree.as_ref().map(|t| t.total()), Some(2 * TREE_CYCLE + 41));
    // The next season ripening is ours too.
    let mut ripe = c.tree.clone().expect("tree");
    ripe.members[0].waterings += TREE_CYCLE;
    h.wait(60_000);
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, vec![gossip_from("Minh", &cfg, ripe)]));
    assert_eq!(h.world.memory().coworker.tree_harvests, 1);
}

#[test]
fn the_same_invitation_twice_waits_once() {
    use crate::coworker::{SharedTree, SocialShow};
    let mut h = Harness::new(lan_config(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    let invite = SocialShow::TreeInvite { from: "Minh".into(), tree: SharedTree::new("Minh", 3, crate::garden::PlantKind::Mango) };
    h.world.core.queue_social(invite.clone());
    h.world.core.queue_social(invite);
    assert_eq!(h.world.core.cowork.queue.len(), 1);
}

/// Who is ahead on a chase lap: true when Giọt runs in front (is the one chased).
fn giot_ahead(lap: (f32, f32, bool)) -> bool {
    let (giot, other, rightward) = lap;
    if rightward { giot >= other } else { giot <= other }
}

#[test]
fn mèo_mướp_chases_giot_and_giot_chases_trà_sữa() {
    for (scene, giot_chased) in [("cat_visit_1", true), ("tra_sua_visit", false)] {
        let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
        h.clock_jump();
        h.world.pending = Some(ShowRequest::Scene(scene.into()));
        let mut lap = None;
        for _ in 0..1500 {
            h.frame();
            h.wait(40);
            if let Some(l) = h.world.show.as_ref().and_then(|s| s.test_lap()) {
                lap = Some(l);
                break;
            }
            // The tea scene chases only after [Đuổi đi].
            if h.world.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(_, c)| c.iter().any(|l| l == "Đuổi đi")) {
                h.answer(1);
            }
        }
        let lap = lap.unwrap_or_else(|| panic!("{scene}: no chase"));
        assert_eq!(giot_ahead(lap), giot_chased, "{scene}: {lap:?}");
    }
}

#[test]
fn a_tease_arriving_between_ticks_shows_within_the_lan_poll() {
    use crate::coworker::{SocialBody, SocialMsg, TeaseKind};
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 20), 5);
    h.clock_jump();
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    assert!(h.until(120, |w| w.show.is_none() && w.pending.is_none()), "the stage is free");
    h.wait(5_000);
    let tease = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh".into(), to: "Lan".into(), body: SocialBody::Tease(TeaseKind::Pillow) });
    let fx = h.world.on_lan(&neighbor_inbox("Minh", &cfg, vec![tease]), h.now(), h.mono());
    h.effects.extend(fx);
    assert!(h.world.pending.is_some() || h.world.show.is_some(), "no Tick needed");
    assert!(h.until(20, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, _)| t.contains("Minh"))));
}

#[test]
fn a_tease_sent_while_giot_is_busy_plays_right_after_without_waiting_for_a_tick() {
    use crate::coworker::{CoworkerAct, TeaseKind};
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 20), 5);
    h.clock_jump();
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    assert!(h.until(120, |w| w.show.is_none() && w.pending.is_none()));
    h.world.on_menu(MenuCmd::Summon, h.now(), h.mono());
    assert!(h.until(10, |w| w.show.is_some()));
    h.world.coworker(CoworkerAct::Tease { to: "Minh".into(), kind: TeaseKind::Pillow }, h.now(), h.mono());
    assert_eq!(h.world.core.cowork.mine.len(), 1, "waits for the summon");
    assert!(h.until(120, |w| w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, _)| t.contains("ném gối sang chỗ Minh"))), "plays as soon as the stage is free");
}

#[test]
fn a_coworker_show_waits_only_in_the_minute_before_a_reminder() {
    use crate::coworker::{SocialShow, TeaseKind};
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 20), 5);
    h.clock_jump();
    assert!(h.until(120, |w| w.show.is_none() && w.pending.is_none()));
    let input = |h: &Harness| TickInput { now: h.now(), idle_seconds: 0, locked: false, busy: false, showing: false, machine: Default::default() };
    let teased = SocialShow::Teased { from: "Minh".into(), kind: TeaseKind::Tickle, also: Vec::new() };
    // A reminder in 30 s: wait.
    h.world.core.memory.scheduler.next_remind = Some(h.now().add_seconds(30));
    h.world.core.queue_social(teased.clone());
    h.world.social_ready(Some(&input(&h)));
    assert!(h.world.pending.is_none());
    // One just shown (and gone) or one in three minutes: go.
    h.world.core.memory.scheduler.last_remind = Some(h.now());
    h.world.core.memory.scheduler.next_remind = Some(h.now().add_seconds(180));
    h.world.social_ready(Some(&input(&h)));
    assert_eq!(h.world.pending, Some(ShowRequest::Social(teased)));
}

fn props_now(w: &World) -> Vec<crate::render::props::Prop> {
    w.show.as_ref().map(|s| s.test_props()).unwrap_or_default()
}

fn has_prop(w: &World, f: impl Fn(&crate::render::props::Prop) -> bool) -> bool {
    props_now(w).iter().any(f)
}

fn bubble_has(w: &World, text: &str) -> bool {
    w.show.as_ref().and_then(|s| s.test_bubble()).is_some_and(|(t, _)| t.contains(text))
}

/// A room with Minh in it and a free stage at 10:20 on Monday.
fn room_with_minh() -> (Harness, Config) {
    let cfg = lan_config();
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 20), 5);
    h.clock_jump();
    lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    assert!(h.until(120, |w| w.show.is_none() && w.pending.is_none()), "the stage is free");
    h.world.core.memory.scheduler.next_remind = Some(h.now().add_seconds(3 * 3600));
    (h, cfg)
}

fn teased_by_minh(h: &mut Harness, cfg: &Config, kind: crate::coworker::TeaseKind) {
    use crate::coworker::{SocialBody, SocialMsg};
    h.wait(5_000);
    let tease = crate::coworker::encode_social(&cfg.lan.room, &SocialMsg { from: "Minh".into(), to: "Lan".into(), body: SocialBody::Tease(kind) });
    let fx = h.world.on_lan(&neighbor_inbox("Minh", cfg, vec![tease]), h.now(), h.mono());
    h.effects.extend(fx);
}

#[test]
fn a_pillow_from_a_coworker_flies_in_and_bonks_giot_before_she_says_who_threw_it() {
    use crate::render::props::Prop;
    let (mut h, cfg) = room_with_minh();
    teased_by_minh(&mut h, &cfg, crate::coworker::TeaseKind::Pillow);
    assert!(h.until(20, |w| has_prop(w, |p| matches!(p, Prop::Pillow { .. }))), "a pillow is on its way");
    assert!(!bubble_has(&h.world, "Minh"), "the line waits for the hit");
    assert!(h.until(10, |w| bubble_has(w, "Minh")));
    assert!(matches!(h.show().and_then(|s| s.test_pose()), Some(crate::character::Pose::Dizzy { .. }) | Some(crate::character::Pose::Stand)), "dizzy after the bonk");
    let (_, buttons) = h.show().and_then(|s| s.test_bubble()).expect("bubble");
    assert_eq!(buttons, vec!["Trêu lại!".to_string(), "Hừ, kệ".to_string()]);
}

#[test]
fn a_splash_tease_bursts_a_water_balloon_on_giot_and_rains_on_her() {
    use crate::render::props::Prop;
    let (mut h, cfg) = room_with_minh();
    teased_by_minh(&mut h, &cfg, crate::coworker::TeaseKind::Splash);
    assert!(h.until(20, |w| has_prop(w, |p| matches!(p, Prop::WaterBalloon { .. }))));
    assert!(h.until(3, |w| has_prop(w, |p| matches!(p, Prop::Splash { .. })) && has_prop(w, |p| matches!(p, Prop::Rain { .. }))));
}

#[test]
fn a_tease_sent_throws_the_pillow_toward_the_screen_edge() {
    use crate::coworker::{CoworkerAct, TeaseKind};
    use crate::render::props::Prop;
    let (mut h, _) = room_with_minh();
    h.world.coworker(CoworkerAct::Tease { to: "Minh".into(), kind: TeaseKind::Pillow }, h.now(), h.mono());
    assert!(h.until(20, |w| bubble_has(w, "ném gối sang chỗ Minh") && has_prop(w, |p| matches!(p, Prop::Pillow { .. }))));
    assert!(matches!(h.show().and_then(|s| s.test_pose()), Some(crate::character::Pose::Toss { .. })), "winding up the throw");
}

#[test]
fn going_over_to_a_coworker_giot_runs_off_the_side_of_the_screen() {
    use crate::coworker::CoworkerAct;
    let (mut h, _) = room_with_minh();
    h.world.coworker(CoworkerAct::Visit { to: "Minh".into() }, h.now(), h.mono());
    assert!(h.until(20, |w| bubble_has(w, "sang chỗ Minh")));
    assert!(h.until(20, |w| matches!(w.show.as_ref().and_then(|s| s.test_pose()), Some(crate::character::Pose::Run { .. }))), "she runs");
    let work = monitor().work;
    let mut out_past_the_edge = false;
    for _ in 0..200 {
        match h.show().and_then(|s| s.test_look()) {
            Some((_, feet, _)) => out_past_the_edge |= feet.x < work.left || feet.x > work.right,
            None => break,
        }
        h.frame();
    }
    assert!(out_past_the_edge, "she runs out past the edge");
    assert!(h.until(10, |w| w.show.is_none()), "and the show ends with her gone");
}

#[test]
fn putting_on_an_accessory_hides_giot_in_a_dressing_cloud_and_shows_the_new_look() {
    use crate::render::props::Prop;
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    assert!(h.until(120, |w| w.show.is_none() && w.pending.is_none()));
    h.world.core.memory.scheduler.next_remind = Some(h.now().add_seconds(3 * 3600));
    let hat = crate::character::accessory::AccessoryKind::Cap;
    h.world.core.memory.unlock_accessory(hat);
    h.world.apply_panel_action(PanelAction::Equip(ItemRef::Accessory(hat)), MONDAY);
    h.world.flush_remarks();
    assert!(h.until(20, |w| has_prop(w, |p| matches!(p, Prop::DressCloud { .. }))), "the cloud");
    assert!(h.until(3, |w| w.show.as_ref().and_then(|s| s.test_look()).is_some_and(|(_, _, dissolve)| dissolve > 0.9)), "Giọt hidden inside it");
    assert!(h.until(5, |w| w.show.as_ref().and_then(|s| s.test_look()).is_some_and(|(_, _, dissolve)| dissolve == 0.0) && !has_prop(w, |p| matches!(p, Prop::DressCloud { .. }))), "and out again");
}

#[test]
fn fertilizing_walks_giot_to_the_pot_and_pours_the_sack_over_it() {
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    assert!(h.until(120, |w| w.show.is_none() && w.pending.is_none()));
    h.world.core.memory.scheduler.next_remind = Some(h.now().add_seconds(3 * 3600));
    let sack = ItemRef::Fertilizer(crate::garden::FertilizerKind::Basic);
    economy::grant(&mut h.world.core.memory, sack);
    h.world.apply_panel_action(PanelAction::Use(sack), MONDAY);
    h.world.flush_remarks();
    let pouring = |w: &World| w.show.as_ref().and_then(|s| s.test_look()).is_some_and(|(held, _, _)| held == Some(crate::character::HeldProp::FertilizerBag));
    assert!(h.until(20, pouring), "the sack in hand");
    let show = h.show().expect("show");
    assert!(show.test_pot() && matches!(show.test_pose(), Some(crate::character::Pose::Water { .. })));
    let (stand, feet) = (show.test_pot_stand().expect("pot"), show.test_look().expect("giot").1);
    assert!(feet.dist(stand) < 4.0, "at the pot: {feet:?} vs {stand:?}");
}

#[test]
fn a_seed_and_a_new_pot_each_get_a_line_and_their_own_moment() {
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    assert!(h.until(120, |w| w.show.is_none() && w.pending.is_none()));
    h.world.core.memory.scheduler.next_remind = Some(h.now().add_seconds(3 * 3600));
    let seed = ItemRef::Seed(crate::garden::PlantKind::Sunflower);
    economy::grant(&mut h.world.core.memory, seed);
    h.world.apply_panel_action(PanelAction::Use(seed), MONDAY);
    h.world.flush_remarks();
    assert!(h.until(20, |w| bubble_has(w, "hạt Hướng dương") || bubble_has(w, "hạt")), "says which seed comes next");
    assert_eq!(h.show().and_then(|s| s.test_look()).and_then(|l| l.0), Some(crate::character::HeldProp::Seed));
    assert!(h.until(60, |w| w.show.is_none()));
    let pot = h.world.core.catalogs.shop.entries.iter().find_map(|e| matches!(e.item, ItemRef::Pot(_)).then_some(e.item)).expect("a pot in the shop");
    economy::grant(&mut h.world.core.memory, pot);
    h.world.apply_panel_action(PanelAction::Equip(pot), MONDAY);
    h.world.flush_remarks();
    assert!(h.until(20, |w| bubble_has(w, "Chậu mới") && w.show.as_ref().is_some_and(|s| s.test_pot())), "the new pot shown");
}

fn overlay_is(w: &World, action: crate::scene::SceneAction) -> bool {
    w.show.as_ref().and_then(|s| s.test_overlay()) == Some(action)
}

#[test]
fn a_tree_invitation_flies_off_as_a_paper_plane_and_leaving_the_tree_waves_it_goodbye() {
    use crate::coworker::CoworkerAct;
    use crate::render::props::Prop;
    use crate::scene::SceneAction;
    let (mut h, _) = room_with_minh();
    h.world.coworker(CoworkerAct::InviteTree { to: "Minh".into() }, h.now(), h.mono());
    assert!(h.until(20, |w| bubble_has(w, "rủ Minh trồng cây") && has_prop(w, |p| matches!(p, Prop::PaperPlane { .. }))), "the invitation is thrown");
    assert!(h.until(60, |w| w.show.is_none()));
    assert!(h.world.core.memory.coworker.tree.is_some());
    h.world.coworker(CoworkerAct::LeaveTree, h.now(), h.mono());
    h.world.coworker(CoworkerAct::LeaveTree, h.now(), h.mono());
    assert!(h.world.core.memory.coworker.tree.is_none());
    assert!(h.until(20, |w| bubble_has(w, "rời cây") && overlay_is(w, SceneAction::Wave)), "she waves the tree goodbye");
}

#[test]
fn an_act_that_cannot_be_done_has_giot_look_around_for_the_coworker() {
    use crate::coworker::CoworkerAct;
    let (mut h, _) = room_with_minh();
    h.world.coworker(CoworkerAct::Visit { to: "Hoa".into() }, h.now(), h.mono());
    assert!(h.until(20, |w| bubble_has(w, "Hoa vừa offline") && overlay_is(w, crate::scene::SceneAction::LookAround)));
}

#[test]
fn letting_giot_arrange_the_house_has_her_carry_a_parcel() {
    let mut h = Harness::new(Config::default(), settled_memory(MONDAY), at(MONDAY, 10, 0), 5);
    h.clock_jump();
    assert!(h.until(120, |w| w.show.is_none() && w.pending.is_none()));
    h.world.core.memory.scheduler.next_remind = Some(h.now().add_seconds(3 * 3600));
    h.world.apply_panel_action(PanelAction::AutoHouse, MONDAY);
    h.world.flush_remarks();
    assert!(h.until(20, |w| bubble_has(w, "tự sắp xếp")));
    assert!(h.until(10, |w| w.show.as_ref().and_then(|s| s.test_look()).and_then(|l| l.0) == Some(crate::character::HeldProp::Parcel)));
}

/// Draws every layer of this frame (but the panel) into `canvas` at `region`'s offset, scaled by `k`, with its cell origin at `cell`.
fn paint_frame(h: &mut Harness, out: &FrameOutput, canvas: &mut tiny_skia::Pixmap, region: RectF, cell: (f32, f32), k: f32) {
    for spec in out.layers.iter().filter(|l| l.visible && l.id != LayerId::Panel) {
        let r = spec.rect;
        let r = RectF::new(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
        let Some(mut pm) = tiny_skia::Pixmap::new(r.width().max(1.0) as u32, r.height().max(1.0) as u32) else { continue };
        h.world.render(spec.id, &mut pm.as_mut(), &mut h.fonts);
        let ts = tiny_skia::Transform::from_row(k, 0.0, 0.0, k, cell.0 + (r.left - region.left) * k, cell.1 + (r.top - region.top) * k);
        canvas.draw_pixmap(0, 0, pm.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, ts, None);
    }
}

/// Runs the show `start` asks for and saves `cells` frames `every_ms` apart, side by side in rows of four, as `GIOT_SHEET_DIR/<name>.png`.
fn filmstrip(name: &str, cfg: Config, start: impl FnOnce(&mut Harness), cells: u32, every_ms: u64) {
    let mut h = Harness::new(cfg.clone(), settled_memory(MONDAY), at(MONDAY, 10, 20), 5);
    h.clock_jump();
    if cfg.lan.enabled {
        lan_tick(&mut h, &neighbor_inbox("Minh", &cfg, Vec::new()));
    }
    assert!(h.until(120, |w| w.show.is_none() && w.pending.is_none()));
    h.world.core.memory.scheduler.next_remind = Some(h.now().add_seconds(3 * 3600));
    start(&mut h);
    h.world.flush_remarks();
    assert!(h.until(20, |w| w.show.as_ref().is_some_and(|s| s.test_giot_on_stage())), "{name}: Giọt comes out");
    assert!(h.until(30, |w| w.show.as_ref().is_some_and(|s| s.test_overlay().is_some())), "{name}: the action starts");
    let feet = h.show().and_then(|s| s.test_look()).map_or(PointF::new(960.0, 1040.0), |l| l.1);
    let region = RectF::new(feet.x - 520.0, 1040.0 - 440.0, feet.x + 520.0, 1050.0);
    let k = 0.75;
    let (cw, ch) = (region.width() * k, region.height() * k);
    let cols = 3;
    let rows = cells.div_ceil(cols);
    let mut canvas = tiny_skia::Pixmap::new((cw * cols as f32) as u32, (ch * rows as f32) as u32).expect("canvas");
    canvas.fill(tiny_skia::Color::from_rgba8(236, 240, 244, 255));
    for i in 0..cells {
        let cell = ((i % cols) as f32 * cw, (i / cols) as f32 * ch);
        let mut out = h.frame();
        for _ in 1..(every_ms / FRAME_MS).max(1) {
            out = h.frame();
        }
        paint_frame(&mut h, &out, &mut canvas, region, cell, k);
        if let Some(frame) = crate::render::rounded_rect(&RectF::from_xywh(cell.0, cell.1, cw, ch), 0.0) {
            crate::render::stroke(&mut canvas.as_mut(), &frame, crate::render::rgba(200, 120, 120, 160), 1.0, tiny_skia::Transform::identity());
        }
    }
    if let Ok(Some(path)) = crate::render::save_png_sheet(&canvas, name) {
        println!("{}", path.display());
    }
}

#[test]
#[ignore]
fn staged_filmstrips() {
    use crate::coworker::{CoworkerAct, TeaseKind};
    let lan = lan_config();
    for kind in TeaseKind::ALL {
        let name = format!("fx_teased_{kind:?}").to_lowercase();
        filmstrip(&name, lan.clone(), |h| teased_by_minh(h, &lan, kind), 12, 250);
        let name = format!("fx_sent_{kind:?}").to_lowercase();
        filmstrip(&name, lan.clone(), |h| { h.world.coworker(CoworkerAct::Tease { to: "Minh".into(), kind }, h.now(), h.mono()); }, 8, 200);
    }
    filmstrip("fx_visit_out", lan.clone(), |h| { h.world.coworker(CoworkerAct::Visit { to: "Minh".into() }, h.now(), h.mono()); }, 15, 600);
    let hat = crate::character::accessory::AccessoryKind::Cap;
    filmstrip("fx_dress", Config::default(), |h| {
        h.world.core.memory.unlock_accessory(hat);
        h.world.apply_panel_action(PanelAction::Equip(ItemRef::Accessory(hat)), MONDAY);
    }, 12, 220);
    filmstrip("fx_fertilize", Config::default(), |h| {
        let sack = ItemRef::Fertilizer(crate::garden::FertilizerKind::Basic);
        economy::grant(&mut h.world.core.memory, sack);
        h.world.apply_panel_action(PanelAction::Use(sack), MONDAY);
    }, 12, 300);
    filmstrip("fx_pack", Config::default(), |h| {
        let pack = ItemRef::StickerPack(crate::stickers::StickerSet::ALL[0]);
        economy::grant(&mut h.world.core.memory, pack);
        h.world.apply_panel_action(PanelAction::Use(pack), MONDAY);
    }, 12, 200);
    filmstrip("fx_shop", Config::default(), |h| {
        let item = h.world.core.catalogs.shop.entries.iter().find(|e| e.stock == crate::shop::Stock::Basic && e.unlock.is_none()).expect("a basic entry").item;
        h.world.core.memory.wallet.dew = 5_000;
        h.world.apply_panel_action(PanelAction::Buy(item), MONDAY);
    }, 8, 250);
    filmstrip("fx_invite", lan.clone(), |h| { h.world.coworker(CoworkerAct::InviteTree { to: "Minh".into() }, h.now(), h.mono()); }, 8, 220);
    filmstrip("fx_quest_new", Config::default(), |h| h.world.core.remark(crate::dialogue::Ctx::QuestNew, None, None), 9, 220);
    filmstrip("fx_pomo_start", Config::default(), |h| h.world.core.remark(crate::dialogue::Ctx::PomoStart, None, None), 9, 220);
    filmstrip("fx_auto_house", Config::default(), |h| h.world.apply_panel_action(PanelAction::AutoHouse, MONDAY), 8, 250);
    filmstrip("fx_selfie", Config::default(), |h| {
        let m = &mut h.world.core.memory;
        m.unlock_accessory(hat);
        let owned = m.accessories.clone();
        m.wardrobe.wear(hat, &owned);
        h.world.apply_panel_action(PanelAction::SaveOutfit, MONDAY);
    }, 8, 220);
}
