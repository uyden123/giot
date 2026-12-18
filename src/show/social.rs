//! Coworker shows (docs/arch/architecture.md § Hàng xóm): a tease and its [Trêu lại!], Giọt leaving for a visit and coming home,
//! a neighbor's Giọt visiting, a shared-tree invitation and plain news lines. Lines are literal: they carry a nickname, which
//! never goes through the dialogue templates.

use super::talk::{Beat, BeatText, Completion, Cursor};
use super::{Role, Show, Task};
use crate::character::expression::{Expression, Particle};
use crate::character::CharacterId;
use crate::coworker::{NewsKind, SocialShow, TeaseKind};
use crate::dialogue::{split_bubbles, Ctx};
use crate::scene::{ChoiceEffect, SceneAction};
use crate::tuning::BUBBLE_MAX_CHARS;
use crate::world::Core;

/// One Giọt line with a pose.
pub(super) fn say(text: &str, action: SceneAction, expr: Option<Expression>) -> Beat {
    Beat { text: BeatText::Bubbles(split_bubbles(text, BUBBLE_MAX_CHARS)), action, expr, ..Beat::line(CharacterId::Giot, Ctx::Summon) }
}

/// A silent step that plays `action` and moves on after `hold_ms` while the action keeps going.
pub(super) fn act(action: SceneAction, hold_ms: u32) -> Beat {
    Beat { text: BeatText::Silent, action, hold_ms: Some(hold_ms), ..Beat::line(CharacterId::Giot, Ctx::Summon) }
}

/// What a tease does to Giọt (the line comes once it has landed, `hold` ms in) and the face she says it with.
fn landing(kind: TeaseKind) -> (SceneAction, u32, Option<Expression>) {
    match kind {
        TeaseKind::Pillow => (SceneAction::Bonk, 750, Some(Expression::Dizzy)),
        TeaseKind::Splash => (SceneAction::Soak, 800, None),
        TeaseKind::Tickle => (SceneAction::Tickle, 700, Some(Expression::Laughing)),
        TeaseKind::Plane => (SceneAction::PlaneHit, 1_200, Some(Expression::Curious)),
    }
}

/// Giọt's own throw of `kind` toward the coworker.
pub(super) fn throw(kind: TeaseKind) -> SceneAction {
    match kind {
        TeaseKind::Pillow => SceneAction::ThrowPillow,
        TeaseKind::Splash => SceneAction::ThrowBalloon,
        TeaseKind::Tickle => SceneAction::ThrowFeather,
        TeaseKind::Plane => SceneAction::ThrowPlane,
    }
}

impl Show {
    pub(super) fn start_social(&mut self, event: crate::coworker::SocialShow, core: &mut Core, live: bool) {
        let today = self.now.date;
        let beats = match &event {
            SocialShow::Teased { from, kind, also } => {
                let (action, hold, expr) = landing(*kind);
                let mut text = kind.received_vi(from);
                match also.len() {
                    0 => {}
                    1 => text.push_str(&format!(" Rồi {} cũng nhào vô!", also[0])),
                    n => text.push_str(&format!(" Rồi {} và {} người nữa cũng nhào vô!", also[0], n - 1)),
                }
                let mut b = say(&text, SceneAction::None, expr);
                b.choices = vec![("Trêu lại!".to_string(), Some(ChoiceEffect::TeaseBack)), ("Hừ, kệ".to_string(), None)];
                vec![act(action, hold), b]
            }
            SocialShow::TeaseSent { to, kind, auto } => {
                let text = if *auto { kind.auto_vi(to) } else { kind.sent_vi(to) };
                vec![say(&text, throw(*kind), Some(Expression::Smug))]
            }
            SocialShow::VisitOut { to } => {
                let wave = say(&format!("Giọt sang chỗ {to} chơi xíu nha, lát về kể cho nghe!"), SceneAction::Wave, Some(Expression::Happy));
                vec![wave, act(SceneAction::RunOff, 0)]
            }
            SocialShow::VisitHome { from } => {
                let back = say(&format!("Giọt về rồi nè! Bên chỗ {from} vui lắm, còn được mời uống nước nữa."), SceneAction::Jump, Some(Expression::Elated));
                vec![act(SceneAction::Pant, 700), back]
            }
            SocialShow::VisitIn { from } => {
                let neighbor = core.neighbors.find(from).cloned();
                self.extra.nick = Some(from.clone());
                self.extra.visitor = neighbor.as_ref().map(|n| (n.packet.cups, n.packet.goal));
                self.visitor_accessory = neighbor.and_then(|n| n.packet.accessory);
                if live {
                    core.memory.today.visits = core.memory.today.visits.saturating_add(1);
                    core.quest_event(crate::quests::QuestMetric::Visits, 1, today);
                }
                self.social = Some(event);
                self.push_scene("visit", Completion::None, Role::Other, core);
                self.tasks.push_back(Task::Leave);
                return;
            }
            SocialShow::TreeInvite { from, tree } => {
                let mut b = say(&format!("{from} rủ Giọt trồng cây {} chung nè! Mỗi ly nước của ai cũng là một lần tưới.", tree.plant_now().name_vi()), SceneAction::ShowSeed, Some(Expression::Curious));
                b.choices = vec![("Trồng chung!".to_string(), Some(ChoiceEffect::TreeJoin)), ("Để sau".to_string(), None)];
                vec![b]
            }
            SocialShow::News { text, kind } => {
                let (action, expr) = match kind {
                    NewsKind::Refused => (SceneAction::LookAround, Expression::Curious),
                    NewsKind::InviteSent => (SceneAction::ThrowPlane, Expression::Happy),
                    NewsKind::Joined => (SceneAction::Clap, Expression::Elated),
                    NewsKind::Busy => (SceneAction::LookAround, Expression::Sad),
                    NewsKind::Left => (SceneAction::Wave, Expression::Sad),
                };
                vec![say(text, action, Some(expr))]
            }
            SocialShow::Tree { text, fruit: None } => vec![say(text, SceneAction::Cheer, Some(Expression::Happy))],
            SocialShow::Tree { text, fruit: Some(_) } => vec![say(text, SceneAction::ShowFruit, Some(Expression::Elated))],
        };
        self.social = Some(event);
        self.push_script(Cursor::beats(beats), Completion::None, Role::Other);
        self.tasks.push_back(Task::Leave);
    }

    /// [Trêu lại!] and [Trồng chung!].
    pub(super) fn social_choice(&mut self, effect: &ChoiceEffect, cursor: &mut Cursor, core: &mut Core) {
        match (effect, self.social.clone()) {
            (ChoiceEffect::TeaseBack, Some(SocialShow::Teased { from, kind, .. })) if !self.replay => {
                let beat = if core.tease(&from, kind, self.now_ms) {
                    say(&kind.sent_vi(&from), throw(kind), Some(Expression::Smug))
                } else {
                    say(&format!("Thôi để lát nữa trả đũa {from} sau!"), SceneAction::Giggle, Some(Expression::Smug))
                };
                cursor.insert_next(vec![beat]);
            }
            (ChoiceEffect::TreeJoin, Some(SocialShow::TreeInvite { from, tree })) if !self.replay => {
                let plant = tree.plant_now().name_vi();
                if !core.join_tree(tree) {
                    let line = if core.memory.coworker.tree.is_some() {
                        format!("Ơ, Giọt đang trồng cây chung rồi mà. Muốn trồng với {from} thì rời cây đang trồng ở tab Hàng xóm trước nha.")
                    } else {
                        "Đặt Nickname trong Cài đặt trước rồi mình trồng chung nha.".to_string()
                    };
                    cursor.insert_next(vec![say(&line, SceneAction::None, Some(Expression::Curious))]);
                    return;
                }
                if let Some(g) = self.giot.as_mut() {
                    g.burst(Particle::Heart, self.now_ms);
                }
                cursor.insert_next(vec![say(&format!("Yay! Từ giờ Giọt với {from} cùng tưới cây {plant} nha. Xem ở sổ tay, tab Hàng xóm."), SceneAction::Clap, Some(Expression::Elated))]);
            }
            _ => {}
        }
    }
}
