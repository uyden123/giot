//! Progress on `Core`: counters feeding quests, dew, stickers, wardrobe, house and shop unlocks, the morning draw (docs/arch/architecture.md § Progress, § Rewards economy). Pure; never runs in a demo.

use super::{Core, LineExtra, Remark};
use crate::achievement::Counter;
use crate::character::CharacterId;
use crate::dialogue::Ctx;
use crate::economy::{self, EarnSource};
use crate::garden::Harvest;
use crate::machine::{MachineEvent, WatchInput};
use crate::performance::TrickKind;
use crate::scheduler::TickInput;
use crate::director::ShowRequest;
use crate::time::LocalDateTime;
use crate::quests::{DrawFacts, QuestMetric, QuestUpdate};
use crate::stickers::StickerId;
use crate::time::Date;
use crate::unlock::UnlockFacts;

/// Lines owed to the player at once; a longer backlog is stale news.
const REMARKS_MAX: usize = 3;
/// Passes of the unlock loop (a sticker can open a decoration that opens a sticker).
const UNLOCK_PASSES: usize = 3;

/// The quest metric a lifetime counter feeds (`QuestsDone` feeds none).
pub(crate) fn metric_of(counter: Counter) -> Option<QuestMetric> {
    Some(match counter {
        Counter::Pokes => QuestMetric::Pokes,
        Counter::Pets => QuestMetric::Pets,
        Counter::WheelNotches => QuestMetric::WheelNotches,
        Counter::Throws => QuestMetric::Throws,
        Counter::DoubleClicks => QuestMetric::DoubleClicks,
        Counter::Tickles => QuestMetric::Tickles,
        Counter::PlantTouches => QuestMetric::PlantTouches,
        Counter::WeedsPulled => QuestMetric::WeedsPulled,
        Counter::PestsFlicked => QuestMetric::PestsFlicked,
        Counter::FriendsMet => QuestMetric::FriendsMet,
        Counter::GamesPlayed => QuestMetric::GamesPlayed,
        Counter::GamesWon => QuestMetric::GamesWon,
        Counter::EventsSeen => QuestMetric::EventsSeen,
        Counter::FactsTold => QuestMetric::FactsTold,
        Counter::FactsLiked => QuestMetric::FactsLiked,
        Counter::Performances => QuestMetric::Performances,
        Counter::Pomodoros => QuestMetric::Pomodoros,
        Counter::FunGestures => QuestMetric::FunGestures,
        Counter::QuestsDone => return None,
    })
}

impl Core {
    pub fn unlock_facts(&self, today: Date) -> UnlockFacts {
        UnlockFacts::from_memory(&self.memory, &self.cfg.schedule, today)
    }

    /// Queues a line for Giọt to say when she is next on stage (a demo has no progress to announce).
    pub fn remark(&mut self, ctx: Ctx, number: Option<u32>, number2: Option<u32>) {
        self.remark_with(ctx, LineExtra { number, number2, ..LineExtra::default() });
    }

    pub fn remark_with(&mut self, ctx: Ctx, extra: LineExtra) {
        self.queue_remark(Remark { ctx, extra, item: None, say: None });
    }

    /// A remark about `item`: the same line, with the item's own animation.
    pub fn remark_about(&mut self, ctx: Ctx, item: crate::economy::ItemRef, number: Option<u32>) {
        self.queue_remark(Remark { ctx, extra: LineExtra { number, ..LineExtra::default() }, item: Some(item), say: None });
    }

    /// A literal remark about `item`, or about what `ctx` stands for (it picks the animation when there is no item).
    pub fn remark_say(&mut self, ctx: Ctx, text: String, item: Option<crate::economy::ItemRef>) {
        self.queue_remark(Remark { ctx, extra: LineExtra::default(), item, say: Some(text) });
    }

    /// One remark per ctx (one per text for literal ones) waits at a time.
    fn queue_remark(&mut self, remark: Remark) {
        let dup = self.remarks.iter().any(|r| r.ctx == remark.ctx && r.say == remark.say);
        if self.demo.is_none() && self.remarks.len() < REMARKS_MAX && !dup {
            self.remarks.push_back(remark);
        }
    }

    /// Pays `source` into the wallet (after the daily cap); returns what was paid.
    pub fn earn(&mut self, source: EarnSource, today: Date) -> u32 {
        if self.demo.is_some() {
            return 0;
        }
        self.memory.wallet.earn(today, economy::earn_amount(source, self.level()))
    }

    /// A lifetime counter and the quest metric it feeds.
    pub fn bump(&mut self, counter: Counter, n: u32, today: Date) {
        if self.demo.is_some() {
            return;
        }
        self.memory.bump(counter, n);
        if let Some(metric) = metric_of(counter) {
            self.quest_event(metric, n, today);
        }
    }

    /// One thing happened that quests count; finished quests pay dew and a sticker, and Giọt owes a line.
    pub fn quest_event(&mut self, metric: QuestMetric, n: u32, today: Date) {
        if self.demo.is_some() || !self.cfg.progress.quests {
            return;
        }
        let updates = self.memory.quests.on_event(&self.catalogs.quests, metric, n);
        self.apply_quest_updates(updates, today);
    }

    /// `quest_event` for a count of distinct things (progress never goes down).
    pub fn quest_set(&mut self, metric: QuestMetric, value: u32, today: Date) {
        if self.demo.is_some() || !self.cfg.progress.quests {
            return;
        }
        let updates = self.memory.quests.set(&self.catalogs.quests, metric, value);
        self.apply_quest_updates(updates, today);
    }

    fn apply_quest_updates(&mut self, updates: Vec<QuestUpdate>, today: Date) {
        for u in updates {
            let progress = Some(u.progress);
            if u.half {
                self.remark(Ctx::QuestStep, progress, Some(u.target));
            }
            if !u.just_done {
                continue;
            }
            self.memory.bump(Counter::QuestsDone, 1);
            self.earn(if u.weekly { EarnSource::WeeklyQuest } else { EarnSource::Quest }, today);
            let group = self.catalogs.quests.get(&u.id).map(|d| d.group);
            if u.weekly {
                self.remark(Ctx::QuestWeekly, None, None);
            } else if u.all_done {
                self.earn(EarnSource::AllQuestsDay, today);
                self.remark(Ctx::QuestAllDone, Some(self.memory.quests.perfect_days), None);
            } else {
                self.remark(Ctx::QuestDone, progress, Some(u.target));
            }
            let prefer = group.map(|g| g.sticker_set());
            if let Some(id) = self.catalogs.stickers.draw_quest_reward(&self.memory.stickers, prefer, &mut self.rng) {
                self.paste_sticker(id, today);
            }
        }
        self.save();
    }

    /// Pastes a sticker: dew, a line, and `newest` marks it in the book.
    pub fn paste_sticker(&mut self, id: StickerId, today: Date) {
        if self.memory.stickers.paste(id) {
            self.earn(EarnSource::Sticker, today);
            let found = u32::try_from(self.memory.stickers.owned.len()).unwrap_or(u32::MAX);
            self.remark(Ctx::StickerNew, Some(found), None);
        }
    }

    /// Wardrobe, house, shop and sticker unlocks whose rules now hold; true when something was granted.
    pub fn after_progress(&mut self, today: Date) -> bool {
        if self.demo.is_some() {
            return false;
        }
        let mut changed = false;
        for _ in 0..UNLOCK_PASSES {
            let facts = self.unlock_facts(today);
            let mut round = false;
            for kind in crate::wardrobe::due_unlocks(&facts, &self.memory.accessories) {
                round |= self.memory.unlock_accessory(kind);
                self.remark(Ctx::WearChange, None, None);
            }
            for id in self.catalogs.house.due(&facts, &self.memory.house) {
                if self.memory.house.unlock(id) {
                    round = true;
                    self.remark(Ctx::HouseNewDecor, None, None);
                }
            }
            for item in self.catalogs.shop.due_rewards(&facts, &self.memory) {
                round |= economy::grant(&mut self.memory, item);
            }
            for id in self.catalogs.stickers.due_by_rule(&facts, &self.memory.stickers) {
                if self.memory.stickers.paste(id) {
                    round = true;
                    self.earn(EarnSource::Sticker, today);
                    let found = u32::try_from(self.memory.stickers.owned.len()).unwrap_or(u32::MAX);
                    self.remark(Ctx::StickerNew, Some(found), None);
                }
            }
            changed |= round;
            if !round {
                break;
            }
        }
        if changed {
            self.save();
        }
        changed
    }

    /// The day's first draw of three quests (and the week's bonus quest); the card and the summon line announce it.
    pub fn morning_draw(&mut self, today: Date) {
        if self.demo.is_some() || !self.cfg.progress.quests || self.memory.quests.date == Some(today) {
            return;
        }
        let facts = DrawFacts { level: self.level(), today, garden: self.cfg.garden.enabled, minigames: self.cfg.behavior.minigames, lan: self.cfg.lan_active() };
        self.catalogs.quests.draw_day(&mut self.memory.quests, &facts, &mut self.rng);
        self.quest_new_pending = true;
        self.save();
    }

    /// A harvest paid: dew, quest progress, and the giant line.
    pub fn harvest_done(&mut self, harvest: &Harvest, today: Date) {
        if self.demo.is_some() {
            return;
        }
        self.earn(if harvest.golden { EarnSource::GoldenHarvest } else { EarnSource::Harvest }, today);
        self.quest_event(QuestMetric::Harvests, harvest.fruits.max(1), today);
        if harvest.giant > 0 {
            self.earn(EarnSource::GiantStage, today);
            self.remark(Ctx::GiantStage, Some(u32::from(harvest.giant)), None);
        }
        self.after_progress(today);
    }

    /// One cup watered the garden: a giant stage reached pays dew and earns a line.
    pub fn watered(&mut self, giant_stage: Option<u8>, today: Date) {
        self.quest_event(QuestMetric::Waterings, 1, today);
        if let Some(stage) = giant_stage {
            self.earn(EarnSource::GiantStage, today);
            self.remark(Ctx::GiantStage, Some(u32::from(stage)), None);
        }
    }

    /// Remembers that a newer cast member's scene started today.
    pub fn note_side_visit(&mut self, who: CharacterId, today: Date) {
        let side = &mut self.memory.cast.side;
        match side.iter_mut().find(|s| s.who == who) {
            Some(seen) => {
                seen.last = today;
                seen.visits = seen.visits.saturating_add(1);
            }
            None => side.push(crate::memory::SideSeen { who, last: today, visits: 1 }),
        }
    }

    /// A Pomodoro focus round is running: reminders wait it out.
    pub fn focusing(&self) -> bool {
        self.pomodoro.as_ref().is_some_and(|p| p.phase == crate::pomodoro::PomoPhase::Focus && !p.waiting_for_next)
    }

    /// The tricks Giọt can do now (`performance::unlocked`).
    pub fn performable(&self, today: Date) -> Vec<TrickKind> {
        crate::performance::unlocked(&self.unlock_facts(today))
    }

    /// Today's quests as (title, progress, target) rows for the tray; empty with `[progress] quests` off.
    pub fn quest_rows(&self) -> Vec<(String, u32, u32)> {
        if !self.cfg.progress.quests || self.demo.is_some() {
            return Vec::new();
        }
        self.memory
            .quests
            .today
            .iter()
            .map(|q| (self.catalogs.quests.get(&q.id).map_or_else(|| q.id.clone(), |d| d.title_for(q.target)), q.progress, q.target))
            .collect()
    }

    /// Compares this Tick's machine snapshot with the last one (every Tick, so the change rules see consecutive snapshots).
    pub fn observe_machine(&mut self, input: &TickInput) -> Option<MachineEvent> {
        self.machine_state = input.machine;
        let today = input.now.date;
        let mut said_today = [false; MachineEvent::ALL.len()];
        if self.memory.today.date == Some(today) {
            for event in &self.memory.today.machine {
                said_today[event.index()] = true;
            }
        }
        let minutes_since_last = self.memory.today.machine_last.filter(|_| self.memory.today.date == Some(today)).map(|at| at.seconds_until(input.now) / 60);
        let watch = WatchInput { now: input.now, shift_end: self.cfg.schedule.end, is_work_day: crate::scheduler::is_work_day(&self.cfg.schedule, today), said_today, minutes_since_last };
        self.machine_watch.observe(input.machine, &watch, &self.cfg.machine)
    }

    /// The show for a machine remark; it counts as said today even when the player never reads it.
    pub fn start_machine(&mut self, event: MachineEvent, now: LocalDateTime) -> ShowRequest {
        self.memory.today.machine.push(event);
        self.memory.today.machine_last = Some(now);
        self.save();
        ShowRequest::Machine(event)
    }
}
