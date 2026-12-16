//! Giọt's little house beside the pot (docs/arch/architecture.md § House): where it stands, who is at home, and the one line a click on the window can draw.

use super::*;
use crate::house::{self, DecorId, HomeFacts, HouseView, Occupant};
use crate::render::house as house_art;

/// The house of this pot appearance.
pub(super) struct Home {
    base: PointF,
    t0: u64,
    occupant: Occupant,
}

/// Logical px above the house's feet where the window is, for the bubble tail.
const WINDOW_LIFT_LOGICAL: f32 = 120.0;

impl Show {
    /// Stands the house beside the pot, on the side away from the watering spot when it fits the work area; decides once who is at home.
    pub(super) fn show_home(&mut self, core: &mut Core, pot_base: PointF) {
        if !core.cfg.house.enabled || core.catalogs.house.decor.is_empty() {
            return;
        }
        let work = self.monitor.work;
        let watering_on_left = pot_base.x > work.center().x;
        let fits = |base: PointF| {
            let r = house_art::bounds(base, self.scale);
            r.left >= work.left && r.right <= work.right
        };
        let away = house_art::base_beside_pot(pot_base, self.pot_px(), self.scale, !watering_on_left);
        let base = if fits(away) { away } else { house_art::base_beside_pot(pot_base, self.pot_px(), self.scale, watering_on_left) };
        let busy = !matches!(self.kind, Kind::Summon | Kind::GardenView);
        let facts = HomeFacts { now: self.now, lunch_start: core.cfg.schedule.lunch_start, lunch_end: core.cfg.schedule.lunch_end, shown_today: core.memory.today.house_occupant, busy };
        let live = !self.replay;
        let occupant = if core.cfg.house.occupant && live { house::occupant(&facts, &mut core.rng) } else { Occupant::Empty };
        if occupant != Occupant::Empty {
            core.memory.today.house_occupant = core.memory.today.house_occupant.saturating_add(1);
            core.save();
        }
        self.home = Some(Home { base, t0: self.now_ms, occupant });
    }

    pub(super) fn house_rect(&self) -> Option<RectF> {
        self.home.as_ref().filter(|_| self.pot.is_some()).map(|h| house_art::bounds(h.base, self.scale))
    }

    pub(super) fn draw_house(&self, pm: &mut PixmapMut<'_>, core: &Core) {
        let (Some(home), Some(rect)) = (&self.home, self.house_rect()) else { return };
        let state = &core.memory.house;
        let hour = self.now.time.hour();
        let view = HouseView {
            layout: house::layout(&core.catalogs.house, state),
            occupant: home.occupant,
            seed: state.seed,
            night: !(6..18).contains(&hour),
            newest: state.newest.map(DecorId),
        };
        let r = rect.to_rect_i();
        let local = PointF::new(home.base.x - r.left as f32, home.base.y - r.top as f32);
        let t = self.now_ms.saturating_sub(home.t0) as f32 / 1000.0;
        house_art::draw(pm, local, self.scale, &view, t);
    }

    /// Where a line from the window points its tail, and the house as the speaker's box.
    pub(super) fn home_speaker(&self) -> Option<(PointF, RectF)> {
        let rect = self.house_rect()?;
        let home = self.home.as_ref()?;
        Some((home.base.offset(0.0, -WINDOW_LIFT_LOGICAL * self.scale), rect))
    }

    /// A click on the house while someone is at the window or asleep inside: one silent-house exception, the occupant's own line.
    pub(super) fn home_click(&mut self, input: &FrameInput, core: &mut Core) {
        let clicked = input.mouse.iter().any(|e| e.layer == LayerId::House && e.kind == MouseKind::LeftDown);
        let Some(ctx) = clicked.then(|| self.home.as_ref().and_then(|h| match h.occupant {
            Occupant::Waving => Some(Ctx::HouseWave),
            Occupant::Sleeping => Some(Ctx::HouseSleep),
            Occupant::Empty => None,
        })).flatten() else { return };
        if self.transient.is_none() {
            self.touched(input.mono_ms);
            if let Some(text) = self.line(core, CharacterId::Giot, ctx).into_iter().next() {
                self.transient = Some(Talk::new(Who::House, CharacterId::Giot, text, Vec::new(), BubbleStyle::Speech, Wait::Timed));
            }
        }
    }
}
