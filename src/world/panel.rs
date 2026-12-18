//! The world's side of the corner panel (docs/arch/architecture.md § Panel): opening and closing, the frame that feeds `Panel::update`, and every `PanelAction` it answers with.

use super::{Core, World};
use crate::character::giot::GiotCharacter;
use crate::dialogue::Ctx;
use crate::economy::{self, ItemRef, UseOutcome};
use crate::frame::{Effect, FrameInput, FrameOutput, LayerId, LayerSpec, MonitorInfo, MouseKind};
use crate::panel::{self, Panel, PanelAction, PanelEvent, PanelKey, PanelView, Tab};
use crate::quests::QuestMetric;
use crate::render::text::Fonts;
use crate::time::Date;
use tiny_skia::PixmapMut;

/// The open panel and what it is fed between frames.
pub(super) struct PanelRun {
    panel: Panel,
    keys: Vec<PanelKey>,
    focus_lost: bool,
    /// The monitor it opened on (the cursor's at that moment); it stays there.
    monitor: Option<MonitorInfo>,
}

impl World {
    /// Opens the panel on tab `tab_index` (`Tab::ALL` order), or switches the open one; the shell hands it the focus because the user asked for it.
    pub(super) fn open_panel(&mut self, tab_index: usize, mono_ms: u64) {
        let Some(tab) = Tab::ALL.get(tab_index).copied() else { return };
        match self.panel.as_mut() {
            Some(run) => run.panel.tab = tab,
            None => {
                let mut panel = Panel::new(mono_ms);
                panel.tab = tab;
                self.panel = Some(PanelRun { panel, keys: Vec::new(), focus_lost: false, monitor: self.last_monitor });
                self.core.effects.push(Effect::PanelFocus(true));
            }
        }
    }

    /// A key typed into the open panel's window.
    pub fn on_key(&mut self, key: PanelKey) {
        if let Some(run) = self.panel.as_mut() {
            run.keys.push(key);
        }
    }

    /// The panel's window lost the foreground: it closes on its next frame.
    pub fn on_panel_focus_lost(&mut self) {
        if let Some(run) = self.panel.as_mut() {
            run.focus_lost = true;
        }
    }

    /// Feeds the panel this frame's mouse and keys, applies what it asks for and places its layer.
    pub(super) fn panel_frame(&mut self, input: &FrameInput, out: &mut FrameOutput) {
        let Some(run) = self.panel.as_mut() else { return };
        let monitor = *run.monitor.get_or_insert_with(|| crate::frame::monitor_at(&input.monitors, input.cursor).unwrap_or(input.monitors.first().copied().unwrap_or_else(fallback_monitor)));
        let scale = monitor.scale(1.0);
        let rect = panel::panel_rect(monitor.work, monitor.taskbar, scale);
        let mut events: Vec<PanelEvent> = input.mouse.iter().filter(|m| m.layer == LayerId::Panel && m.kind != MouseKind::CaptureLost).map(|m| PanelEvent::Mouse(*m)).collect();
        events.extend(run.keys.drain(..).map(PanelEvent::Key));
        if std::mem::take(&mut run.focus_lost) {
            events.push(PanelEvent::FocusLost);
            self.panel_blurred_ms = Some(input.mono_ms);
        }
        let c = &self.core;
        let facts = c.unlock_facts(input.now.date);
        let view = PanelView { memory: &c.memory, cfg: &c.cfg, catalogs: &c.catalogs, facts, now: input.now, update: &c.update, version: env!("CARGO_PKG_VERSION"), coworkers: c.coworker_view() };
        let actions = run.panel.update(&events, &view, rect, scale, input.mono_ms);
        for action in actions {
            self.apply_panel_action(action, input.now.date);
        }
        if self.panel.is_some() {
            out.layers.push(LayerSpec { id: LayerId::Panel, rect, visible: true });
        }
        self.flush_remarks();
    }

    pub(super) fn render_panel(&self, pm: &mut PixmapMut<'_>, fonts: &mut Fonts) {
        let (Some(run), c) = (self.panel.as_ref(), &self.core) else { return };
        let scale = run.monitor.map_or(1.0, |m| m.scale(1.0));
        let view = PanelView {
            memory: &c.memory,
            cfg: &c.cfg,
            catalogs: &c.catalogs,
            facts: c.unlock_facts(self.last_now.date),
            now: self.last_now,
            update: &c.update,
            version: env!("CARGO_PKG_VERSION"),
            coworkers: c.coworker_view(),
        };
        run.panel.draw(pm, &view, scale, self.last_mono_ms, fonts);
    }

    pub(super) fn close_panel(&mut self) {
        self.core.cowork.leave_armed = false;
        if self.panel.take().is_some() {
            self.core.effects.push(Effect::PanelFocus(false));
        }
    }

    pub(super) fn apply_panel_action(&mut self, action: PanelAction, today: Date) {
        let demo = self.core.demo.is_some();
        match action {
            PanelAction::Close => self.close_panel(),
            PanelAction::SaveSettings(edits) => self.core.effects.push(Effect::SaveSettings(edits)),
            PanelAction::OpenConfigFile => self.core.effects.push(Effect::OpenConfigFile),
            PanelAction::CheckUpdate => self.check_update(),
            PanelAction::InstallUpdate => {
                if matches!(self.core.update, crate::update::UpdateStatus::ReadyToInstall { .. }) {
                    self.core.effects.push(Effect::UpdateInstall);
                }
            }
            PanelAction::Coworker(act) => {
                if let Some(why) = self.core.coworker_act(act, self.last_mono_ms) {
                    self.core.queue_own(crate::coworker::SocialShow::news(why, crate::coworker::NewsKind::Refused));
                }
                self.social_ready(None);
            }
            PanelAction::OpenStickerBook => {
                if self.show.is_none() && self.pending.is_none() {
                    self.pending = Some(crate::director::ShowRequest::Card(crate::director::CardKind::StickerBook));
                }
            }
            _ if demo => {}
            other => self.core.apply_item_action(other, today),
        }
    }
}

impl Core {
    /// Panel actions that change what the player owns, wears or has placed; each saves and may owe a line.
    pub(super) fn apply_item_action(&mut self, action: PanelAction, today: Date) {
        match action {
            PanelAction::Use(item) => self.use_item(item, today),
            PanelAction::Equip(item) => self.equip_item(item, today),
            PanelAction::Buy(item) => self.buy_item(item, today),
            PanelAction::TakeOff(slot) => {
                self.memory.wardrobe.take_off(slot);
                self.worn_changed(today);
            }
            PanelAction::SetAutoOutfit => {
                self.memory.wardrobe.set_auto();
                self.worn_changed(today);
            }
            PanelAction::SaveOutfit => {
                if self.memory.wardrobe.save_outfit() {
                    self.remark(Ctx::OutfitSaved, None, None);
                    self.quest_event(QuestMetric::OutfitChanges, 1, today);
                }
            }
            PanelAction::WearOutfit(index) => {
                if self.memory.wardrobe.apply_outfit(index, &self.memory.accessories) {
                    self.worn_changed(today);
                }
            }
            PanelAction::DeleteOutfit(index) => self.memory.wardrobe.delete_outfit(index),
            PanelAction::PlaceDecor(id) => {
                if self.memory.house.toggle(&self.catalogs.house, id) {
                    self.remark_about(Ctx::HousePlace, ItemRef::Decor(id), None);
                    self.quest_event(QuestMetric::DecorPlaced, 1, today);
                }
            }
            PanelAction::AutoHouse => {
                self.memory.house.set_auto();
                self.remark_say(Ctx::HousePlace, "Để Giọt tự sắp xếp nhà cho, xinh liền nè!".to_string(), None);
            }
            PanelAction::Close | PanelAction::SaveSettings(_) | PanelAction::OpenConfigFile | PanelAction::CheckUpdate | PanelAction::InstallUpdate | PanelAction::OpenStickerBook | PanelAction::Coworker(_) => {}
        }
        self.after_progress(today);
        self.save();
        self.effects.push(Effect::UpdateTray);
    }

    fn worn_changed(&mut self, today: Date) {
        self.remark(Ctx::WearChange, None, None);
        self.quest_event(QuestMetric::OutfitChanges, 1, today);
    }

    fn worn_changed_to(&mut self, item: ItemRef, today: Date) {
        self.remark_about(Ctx::WearChange, item, None);
        self.quest_event(QuestMetric::OutfitChanges, 1, today);
    }

    fn use_item(&mut self, item: ItemRef, today: Date) {
        let giant_before = self.memory.garden.giant;
        match economy::use_item(&mut self.memory, item, &mut self.rng) {
            UseOutcome::Used => {
                if let ItemRef::Seed(plant) = item {
                    self.remark_say(Ctx::Summon, format!("Mùa tới Giọt gieo hạt {} nha, chờ cây này chín đã!", plant.name_vi()), Some(item));
                }
                if matches!(item, ItemRef::Fertilizer(_)) {
                    self.remark_about(Ctx::FertilizerUsed, item, None);
                    let giant = self.memory.garden.giant;
                    if giant > giant_before {
                        self.earn(economy::EarnSource::GiantStage, today);
                        self.remark(Ctx::GiantStage, Some(u32::from(giant)), None);
                    }
                }
            }
            UseOutcome::Opened(stickers) => {
                for _ in &stickers {
                    self.earn(economy::EarnSource::Sticker, today);
                }
                let found = u32::try_from(self.memory.stickers.owned.len()).unwrap_or(u32::MAX);
                self.remark_about(Ctx::StickerNew, item, Some(found));
            }
            UseOutcome::NotOwned | UseOutcome::CannotNow => {}
        }
    }

    fn equip_item(&mut self, item: ItemRef, today: Date) {
        if !economy::equip(&mut self.memory, item) {
            return;
        }
        match item {
            ItemRef::Skin(_) => {
                self.remark_about(Ctx::SkinChange, item, None);
                self.refresh_skin();
            }
            ItemRef::Accessory(_) => self.worn_changed_to(item, today),
            ItemRef::Pot(_) => self.remark_say(Ctx::Summon, "Chậu mới xinh ghê, cây chắc thích lắm!".to_string(), Some(item)),
            _ => {}
        }
    }

    /// A shop skin is drawn by the code-drawn Giọt; a PNG skin folder in `[character] skin` wins over it.
    pub fn refresh_skin(&mut self) {
        let name = self.cfg.character.skin.trim();
        if name.is_empty() || name.eq_ignore_ascii_case(crate::character::CODE_DRAWN_SKIN) {
            self.giot = Box::new(GiotCharacter::with_skin(self.memory.inventory.skin));
        }
    }

    fn buy_item(&mut self, item: ItemRef, today: Date) {
        let facts = self.unlock_facts(today);
        if self.catalogs.shop.buy(&mut self.memory, &facts, today, item).is_ok() {
            self.remark_about(Ctx::ShopBuy, item, None);
        }
    }
}

fn fallback_monitor() -> MonitorInfo {
    MonitorInfo::new(crate::geom::RectF::new(0.0, 0.0, 1920.0, 1080.0), crate::geom::RectF::new(0.0, 0.0, 1920.0, 1040.0), 96)
}
