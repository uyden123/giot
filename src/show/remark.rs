//! What Giọt does while she says a remark (docs/arch/architecture.md § Show/director/scene contract, Remarks): a new look is
//! revealed out of a dressing cloud, a saved outfit gets a selfie, fertilizer is poured over the pot, a sticker pack is torn
//! open, a purchase is carried home in a bag, new furniture in a parcel, a new pot shines, a finished quest gets a cheer,
//! today's quests are read from the notebook and a Pomodoro starts with Giọt bent over her book.

use super::social::act;
use super::talk::{Beat, BeatText};
use crate::character::expression::Expression;
use crate::character::CharacterId;
use crate::dialogue::{split_bubbles, Ctx};
use crate::economy::ItemRef;
use crate::scene::SceneAction;
use crate::tuning::BUBBLE_MAX_CHARS;
use crate::world::Remark;

/// The action of `remark`, and how long it plays before the line starts (0: together with the line).
pub(super) fn action_of(remark: &Remark) -> (SceneAction, u32) {
    match (remark.item, remark.ctx) {
        (_, Ctx::ShopBuy) => (SceneAction::Shop, 0),
        (Some(ItemRef::Skin(_) | ItemRef::Accessory(_)), _) | (None, Ctx::WearChange | Ctx::SkinChange) => (SceneAction::Dress, 1_350),
        (Some(ItemRef::Fertilizer(_)), _) => (SceneAction::Fertilize, 0),
        (Some(ItemRef::StickerPack(_)), _) => (SceneAction::OpenPack, 1_000),
        (Some(ItemRef::Seed(_)), _) => (SceneAction::ShowSeed, 0),
        (Some(ItemRef::Pot(_)), _) => (SceneAction::PotShine, 0),
        (Some(ItemRef::Decor(_)), _) | (None, Ctx::HousePlace | Ctx::HouseNewDecor) => (SceneAction::Carry, 0),
        (_, Ctx::OutfitSaved) => (SceneAction::Selfie, 0),
        (_, Ctx::GiantStage) => (SceneAction::PotShine, 700),
        (_, Ctx::QuestDone | Ctx::QuestAllDone | Ctx::QuestWeekly) => (SceneAction::Cheer, 0),
        (_, Ctx::QuestStep | Ctx::FactAllSeen) => (SceneAction::Clap, 0),
        (_, Ctx::StickerNew | Ctx::UpdateFound) => (SceneAction::Sparkle, 0),
        (_, Ctx::PerformUnlock) => (SceneAction::Spin, 0),
        (_, Ctx::PomoStop) => (SceneAction::Stretch, 0),
        (_, Ctx::PomoStart) => (SceneAction::Focus, 0),
        (_, Ctx::QuestNew) => (SceneAction::ReadNote, 0),
        (_, Ctx::PetModeOff) => (SceneAction::Wave, 0),
        _ => (SceneAction::Jump, 0),
    }
}

/// The steps of a remark show: the action (alone first when it has a lead), then the line.
pub(super) fn beats(remark: &Remark) -> Vec<Beat> {
    let (action, lead) = action_of(remark);
    let text = match &remark.say {
        Some(t) => BeatText::Bubbles(split_bubbles(t, BUBBLE_MAX_CHARS)),
        None => BeatText::Ctx(remark.ctx),
    };
    let expr = match remark.ctx {
        Ctx::PomoStart => Some(Expression::Determined),
        Ctx::GiantStage => Some(Expression::Elated),
        _ => None,
    };
    let after_lead = match remark.ctx {
        Ctx::GiantStage => SceneAction::Cheer,
        _ => SceneAction::None,
    };
    let line = |action: SceneAction| Beat { text: text.clone(), action, expr, ..Beat::line(CharacterId::Giot, remark.ctx) };
    if lead > 0 {
        vec![act(action, lead), line(after_lead)]
    } else {
        vec![line(action)]
    }
}

/// Whether `action` can play on a Giọt already on stage for another show (a remark drained mid-show): not the ones that
/// walk her somewhere or end her appearance.
pub(super) fn plays_mid_show(action: SceneAction) -> bool {
    !matches!(action, SceneAction::Fertilize | SceneAction::RunOff | SceneAction::Jump)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::accessory::AccessoryKind;
    use crate::world::LineExtra;

    fn remark(ctx: Ctx, item: Option<ItemRef>) -> Remark {
        Remark { ctx, extra: LineExtra::default(), item, say: None }
    }

    #[test]
    fn every_item_remark_has_its_own_animation() {
        let hat = ItemRef::Accessory(AccessoryKind::ALL[0]);
        assert_eq!(action_of(&remark(Ctx::WearChange, Some(hat))).0, SceneAction::Dress);
        assert_eq!(action_of(&remark(Ctx::WearChange, None)).0, SceneAction::Dress, "taking off and auto outfits too");
        assert_eq!(action_of(&remark(Ctx::FertilizerUsed, Some(ItemRef::Fertilizer(crate::garden::FertilizerKind::Basic)))).0, SceneAction::Fertilize);
        assert_eq!(action_of(&remark(Ctx::ShopBuy, Some(hat))).0, SceneAction::Shop, "a purchase is carried home, not worn");
        assert_eq!(action_of(&remark(Ctx::OutfitSaved, None)).0, SceneAction::Selfie);
        assert_eq!(action_of(&remark(Ctx::QuestDone, None)).0, SceneAction::Cheer);
        assert_eq!(action_of(&remark(Ctx::QuestNew, None)).0, SceneAction::ReadNote, "today's quests are read from the notebook");
        assert_eq!(action_of(&remark(Ctx::PomoStart, None)).0, SceneAction::Focus);
        assert_eq!(action_of(&remark(Ctx::PetModeOff, None)).0, SceneAction::Wave);
    }

    #[test]
    fn a_lead_action_plays_alone_before_the_line() {
        let b = beats(&remark(Ctx::WearChange, None));
        assert_eq!(b.len(), 2);
        assert_eq!((b[0].action, b[0].text.clone(), b[0].hold_ms), (SceneAction::Dress, BeatText::Silent, Some(1_350)));
        assert_eq!((b[1].action, b[1].text.clone()), (SceneAction::None, BeatText::Ctx(Ctx::WearChange)));
        let shop = beats(&remark(Ctx::ShopBuy, None));
        assert_eq!(shop.len(), 1);
        assert_eq!(shop[0].action, SceneAction::Shop);
        let said = beats(&Remark { say: Some("Chậu mới xinh ghê!".into()), ..remark(Ctx::Summon, Some(ItemRef::Pot(crate::pots::PotId(1)))) });
        assert_eq!((said[0].action, said[0].text.clone()), (SceneAction::PotShine, BeatText::Bubbles(vec!["Chậu mới xinh ghê!".into()])));
    }
}
