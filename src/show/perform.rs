//! A trick on stage (docs/arch/architecture.md § Performances): the intro line, the routine played where Giọt stands, the end line, the log and the dew.

use super::*;
use crate::achievement::Counter;
use crate::performance::{self, RoutineRun};
use actor::Perform;

impl Show {
    /// Picks the trick (`None` = an unlocked one that is not the last), then Giọt comes in, introduces it, performs it and leaves.
    pub(super) fn start_perform(&mut self, trick: Option<TrickKind>, core: &mut Core) {
        let unlocked = core.performable(self.now.date);
        let picked = trick.filter(|t| unlocked.contains(t)).or_else(|| performance::pick_ambient(&unlocked, core.memory.perform.last, &mut core.rng)).or_else(|| unlocked.first().copied());
        let Some(kind) = picked else {
            self.tasks.push_back(Task::Leave);
            return;
        };
        self.extra.trick = Some(kind);
        let intro = Beat::line(CharacterId::Giot, Ctx::PerformIntro);
        self.push_script(Cursor::beats(vec![intro]), Completion::None, Role::Other);
        self.tasks.extend([Task::Perform(kind), Task::Leave]);
    }

    /// One frame of the trick task: switch Giọt from her entrance to the routine, wait for the bow, then pay it.
    pub(super) fn poll_perform(&mut self, sub: &mut u8, kind: TrickKind, core: &mut Core) -> bool {
        match *sub {
            0 => {
                let Some(g) = self.giot.as_mut().filter(|g| !g.gone() && !g.leaving()) else { return true };
                let from = g.dir.feet;
                let left = g.dir.flip_x;
                g.react(Reaction::Grabbed);
                g.driver = Driver::Perform(Box::new(Perform { from, left, run: RoutineRun::new(kind), elapsed_s: 0.0, done: false }));
                self.main = None;
                *sub = 1;
                false
            }
            1 => {
                let finished = match self.giot.as_ref().map(|g| &g.driver) {
                    Some(Driver::Perform(p)) => p.done,
                    _ => return true,
                };
                if finished {
                    self.trick_done(kind, core);
                    *sub = 2;
                }
                false
            }
            _ => self.transient.as_ref().is_none_or(|t| t.read_over(self.now_ms)),
        }
    }

    /// The bow: it is logged, counted and paid; a trick it unlocked is announced.
    fn trick_done(&mut self, kind: TrickKind, core: &mut Core) {
        let today = self.now.date;
        if !self.replay {
            let before = core.performable(today);
            core.memory.perform.record(kind);
            core.last_perform = Some(self.now);
            core.bump(Counter::Performances, 1, today);
            core.earn(crate::economy::EarnSource::Performance, today);
            core.after_progress(today);
            if core.performable(today).len() > before.len() {
                core.remark(Ctx::PerformUnlock, None, None);
            }
            core.save();
            self.stats_dirty = true;
        }
        self.say(core, CharacterId::Giot, Ctx::PerformEnd, BubbleStyle::Speech);
    }
}
