//! Paper cards on `LayerId::Card` (docs/arch/architecture.md § Cards): the quest card, the sticker book, the weekly diary and "Bạn có biết?". The card is a layer; its buttons are a button-only bubble above it.

use super::*;
use crate::achievement::Counter;
use crate::facts::{self, FactTopic};
use crate::quests::QuestMetric;
use crate::render::cards::{self, CardSpec};

/// Gap between the card and the bottom of the work area, logical px.
const BOTTOM_GAP_LOGICAL: f32 = 28.0;
/// Share of the work width kept clear at the side the card is pushed to.
const SIDE_MARGIN_SHARE: f32 = 0.08;

/// The card on the desk: what it shows and where.
pub(super) struct Paper {
    spec: CardSpec,
    kind: CardKind,
    page: usize,
    topic: Option<FactTopic>,
    liked: bool,
    t0: u64,
    /// Measured size at the scale it was measured for; reset when the spec changes.
    size: Option<(f32, f32, f32)>,
    pub rect: RectF,
}

impl Show {
    /// Giọt pops in (silently), then the card and its buttons follow; every card is a show of its own.
    pub(super) fn start_card(&mut self, kind: CardKind, core: &mut Core) {
        let enter = Beat { text: BeatText::Silent, ..Beat::line(CharacterId::Giot, Ctx::Remind) };
        self.push_script(Cursor::beats(vec![enter]), Completion::None, Role::Other);
        self.tasks.extend([Task::Paper(kind), Task::Leave]);
        let _ = core;
    }

    /// The card's intro line, said once when the card appears.
    fn paper_intro(kind: CardKind, core: &mut Core) -> Option<Ctx> {
        match kind {
            CardKind::Quests => std::mem::take(&mut core.quest_new_pending).then_some(Ctx::QuestNew),
            CardKind::StickerBook => Some(Ctx::StickerBookOpen),
            CardKind::Diary(_) => Some(Ctx::DiaryOpen),
            CardKind::Fact => Some(Ctx::FactIntro),
        }
    }

    fn paper_buttons(paper: &Paper) -> Vec<String> {
        let labels: &[&str] = match (paper.kind, paper.liked) {
            (CardKind::Quests, _) => &["Đóng"],
            (CardKind::StickerBook, _) => &["Trước", "Sau", "Đóng"],
            (CardKind::Diary(_), _) => &["Hay quá!", "Đóng"],
            (CardKind::Fact, false) => &["Hay quá!", "Kể nữa", "Đóng"],
            (CardKind::Fact, true) => &["Kể nữa", "Đóng"],
        };
        labels.iter().map(|l| (*l).to_string()).collect()
    }

    /// Builds the card for `kind` (a fact is drawn and marked told now); `None` when there is nothing to show.
    fn build_paper(&mut self, kind: CardKind, core: &mut Core) -> Option<Paper> {
        let today = self.now.date;
        let live = !self.replay;
        let mut topic = None;
        let spec = match kind {
            CardKind::Quests => {
                let row = |q: &crate::quests::ActiveQuest| (core.catalogs.quests.get(&q.id).map_or_else(|| q.id.clone(), |d| d.title_for(q.target)), q.clone());
                CardSpec::Quests { today: core.memory.quests.today.iter().map(row).collect(), weekly: core.memory.quests.weekly.as_ref().map(row), dew: core.memory.wallet.dew }
            }
            CardKind::StickerBook => {
                if live {
                    core.quest_event(QuestMetric::StickerBookOpened, 1, today);
                }
                CardSpec::StickerBook { page: 0, book: core.memory.stickers.clone(), defs: core.catalogs.stickers.clone() }
            }
            CardKind::Diary(week) => {
                let summary = crate::diary::summarize(&core.memory, &core.cfg.schedule, week);
                if live {
                    crate::diary::mark_sent(&mut core.memory, week);
                    core.save();
                }
                let title = core.memory.profile.title.clone();
                CardSpec::Diary(crate::diary::compose(&summary, &core.diary_templates, &title, today, &mut core.rng))
            }
            CardKind::Fact => {
                let (topic_now, text) = self.draw_fact(core)?;
                topic = Some(topic_now);
                CardSpec::Fact { topic: topic_now, text }
            }
        };
        Some(Paper { spec, kind, page: 0, topic, liked: false, t0: self.now_ms, size: None, rect: RectF::default() })
    }

    /// The next unseen fact; counted as told, with the line for the end of a whole round of facts.
    fn draw_fact(&mut self, core: &mut Core) -> Option<(FactTopic, String)> {
        let muted: Vec<FactTopic> = core.cfg.facts.muted_topics.iter().filter_map(|id| FactTopic::parse(id)).collect();
        let cycles = core.memory.facts.cycles;
        let fact = match facts::next_fact(&mut core.memory.facts, &muted, &mut core.rng) {
            Ok(Some(fact)) => fact,
            Ok(None) | Err(_) => return None,
        };
        if !self.replay {
            core.bump(Counter::FactsTold, 1, self.now.date);
            core.memory.today.facts_told = core.memory.today.facts_told.saturating_add(1);
            if core.memory.facts.cycles > cycles {
                core.remark(Ctx::FactAllSeen, None, None);
            }
            core.save();
        }
        Some((fact.topic, fact.text))
    }

    /// One frame of a card task: intro line, the card and its buttons, then what a button does.
    pub(super) fn poll_paper(&mut self, sub: &mut u8, kind: CardKind, core: &mut Core) -> bool {
        let now = self.now_ms;
        match *sub {
            0 => {
                if !self.giot.as_ref().is_some_and(|g| !g.gone() && !g.leaving()) {
                    return true;
                }
                let Some(paper) = self.build_paper(kind, core) else { return true };
                core.sound(crate::frame::SoundId::Pop);
                self.paper = Some(paper);
                if let Some(ctx) = Self::paper_intro(kind, core) {
                    self.say(core, CharacterId::Giot, ctx, BubbleStyle::Speech);
                }
                *sub = 1;
                false
            }
            1 => {
                if self.transient.as_ref().is_some_and(|t| !t.read_over(now)) {
                    return false;
                }
                self.show_paper_buttons();
                *sub = 2;
                false
            }
            _ => {
                let Some(chosen) = self.main.as_ref().and_then(|m| m.chosen.map(|i| m.spec.choices.get(i).cloned())) else { return self.paper.is_none() };
                self.main = None;
                self.paper_button(chosen.as_deref().unwrap_or("Đóng"), core)
            }
        }
    }

    fn show_paper_buttons(&mut self) {
        let Some(paper) = self.paper.as_ref() else { return };
        let choices = Self::paper_buttons(paper);
        self.main = Some(Talk::new(Who::Card, CharacterId::Giot, String::new(), choices, BubbleStyle::Speech, Wait::Choice));
    }

    /// A button was pressed: true when the card is done.
    fn paper_button(&mut self, label: &str, core: &mut Core) -> bool {
        let live = !self.replay;
        let today = self.now.date;
        let Some(paper) = self.paper.as_mut() else { return true };
        match label {
            "Trước" | "Sau" => {
                let pages = cards::sticker_pages();
                paper.page = if label == "Sau" { (paper.page + 1) % pages } else { (paper.page + pages - 1) % pages };
                let page = paper.page;
                paper.spec = CardSpec::StickerBook { page, book: core.memory.stickers.clone(), defs: core.catalogs.stickers.clone() };
                paper.size = None;
                self.show_paper_buttons();
                false
            }
            "Hay quá!" => {
                if let (true, Some(topic)) = (live, paper.topic) {
                    core.memory.facts.like(topic);
                    core.bump(Counter::FactsLiked, 1, today);
                    core.earn(crate::economy::EarnSource::FactLiked, today);
                    core.after_progress(today);
                    core.save();
                }
                paper.liked = true;
                let fact = paper.kind == CardKind::Fact;
                if let Some(g) = self.giot.as_mut() {
                    g.burst(Particle::Heart, self.now_ms);
                }
                if fact {
                    self.say(core, CharacterId::Giot, Ctx::FactLiked, BubbleStyle::Speech);
                    self.show_paper_buttons();
                    false
                } else {
                    true
                }
            }
            "Kể nữa" => {
                let Some((topic, text)) = self.draw_fact(core) else { return true };
                if let Some(paper) = self.paper.as_mut() {
                    paper.spec = CardSpec::Fact { topic, text };
                    paper.topic = Some(topic);
                    paper.liked = false;
                    paper.size = None;
                }
                self.say(core, CharacterId::Giot, Ctx::FactMore, BubbleStyle::Speech);
                self.show_paper_buttons();
                false
            }
            _ => {
                if live && paper.kind == CardKind::StickerBook {
                    core.memory.stickers.newest = None;
                    core.save();
                }
                if matches!(paper.kind, CardKind::Diary(_)) {
                    self.tasks.push_front(Task::Line(Ctx::DiaryClose));
                }
                true
            }
        }
    }

    /// Measures the card with the fonts (once per spec and scale) and sits it in the work area on the side away from Giọt.
    pub(super) fn place_paper(&mut self, fonts: &mut Fonts) {
        let scale = self.scale;
        let work = self.monitor.work;
        let giot_x = self.giot.as_ref().filter(|g| !g.gone()).map(|g| g.dir.feet.x);
        let Some(paper) = self.paper.as_mut() else { return };
        let (w, h) = match paper.size.filter(|(s, ..)| (*s - scale).abs() < f32::EPSILON) {
            Some((_, w, h)) => (w, h),
            None => {
                let (w, h) = cards::size(&paper.spec, scale, fonts);
                paper.size = Some((scale, w.ceil(), h.ceil()));
                (w.ceil(), h.ceil())
            }
        };
        let margin = work.width() * SIDE_MARGIN_SHARE;
        let right_side = giot_x.is_some_and(|x| x < work.center().x);
        let left = if right_side { work.right - margin - w } else { work.left + margin };
        let top = (work.bottom - BOTTOM_GAP_LOGICAL * scale - h).max(work.top);
        paper.rect = RectF::from_xywh(left.max(work.left).round(), top.round(), w, h);
    }

    pub(super) fn draw_paper(&self, pm: &mut PixmapMut<'_>, fonts: &mut Fonts) {
        let Some(paper) = &self.paper else { return };
        let t = self.now_ms.saturating_sub(paper.t0) as f32 / 1000.0;
        cards::draw(pm, &paper.spec, RectF::new(0.0, 0.0, pm.width() as f32, pm.height() as f32), self.scale, t, fonts);
    }
}
