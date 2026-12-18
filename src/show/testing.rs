//! Read-only probes into a running show for the world's flow tests (positions to click, what is on screen).

use super::{Show, Task};
use crate::character::CharacterId;
use crate::geom::PointF;

impl Show {
    /// Text and button labels of the bubble on screen (the transient one wins).
    pub(crate) fn test_bubble(&self) -> Option<(String, Vec<String>)> {
        let t = self.transient.as_ref().filter(|t| t.visible).or_else(|| self.main.as_ref().filter(|m| m.visible))?;
        Some((t.spec.text.clone(), t.spec.choices.clone()))
    }

    /// The question bubble's text and buttons, visible or not.
    pub(crate) fn test_question(&self) -> Option<(String, Vec<String>)> {
        self.main.as_ref().map(|m| (m.spec.text.clone(), m.spec.choices.clone()))
    }

    pub(crate) fn test_button(&self, i: usize) -> Option<PointF> {
        self.main.as_ref().filter(|m| m.visible).and_then(|m| m.button_center(i))
    }

    pub(crate) fn test_bubble_body(&self) -> Option<PointF> {
        self.main.as_ref().filter(|m| m.visible).and_then(|m| m.body_center())
    }

    pub(crate) fn test_game_running(&self) -> bool {
        self.game.is_some()
    }

    pub(crate) fn test_card(&self) -> bool {
        self.card.is_some()
    }

    pub(crate) fn test_pot(&self) -> bool {
        self.pot.is_some()
    }

    pub(crate) fn test_other(&self) -> Option<CharacterId> {
        self.other.as_ref().filter(|o| !o.gone()).map(|o| o.id)
    }

    pub(crate) fn test_giot_on_stage(&self) -> bool {
        self.giot.as_ref().is_some_and(|g| !g.gone())
    }

    /// Cup center of Giọt this frame (for a cup click).
    pub(crate) fn test_cup(&self) -> Option<PointF> {
        self.giot.as_ref().and_then(|g| g.frame.as_ref()).and_then(|f| f.hits.cup).map(|r| r.center())
    }

    /// Center of Giọt's body hit region this frame (for a poke or a grab).
    pub(crate) fn test_body_center(&self) -> Option<PointF> {
        self.giot.as_ref().filter(|g| !g.gone()).and_then(|g| g.frame.as_ref()).and_then(|f| f.hits.body).map(|r| r.center())
    }

    /// Center of the raised hand's hit region this frame (a hide-and-seek hand peek).
    pub(crate) fn test_hand(&self) -> Option<PointF> {
        self.giot.as_ref().filter(|g| !g.gone()).and_then(|g| g.frame.as_ref()).and_then(|f| f.hits.hand).map(|r| r.center())
    }

    /// Props drawn with Giọt this frame (what a staged action throws at her or out of her hands).
    pub(crate) fn test_props(&self) -> Vec<crate::render::props::Prop> {
        self.giot.as_ref().filter(|g| !g.gone()).and_then(|g| g.frame.as_ref()).map(|f| f.props.iter().map(|p| p.prop).collect()).unwrap_or_default()
    }

    /// What Giọt holds this frame, her feet and her dissolve.
    pub(crate) fn test_look(&self) -> Option<(Option<crate::character::HeldProp>, PointF, f32)> {
        self.giot.as_ref().filter(|g| !g.gone()).and_then(|g| g.frame.as_ref()).map(|f| (f.held, f.feet, f.dissolve))
    }

    /// The scene action playing on Giọt (started or about to).
    pub(crate) fn test_overlay(&self) -> Option<crate::scene::SceneAction> {
        self.giot.as_ref().filter(|g| !g.gone()).and_then(|g| g.overlay.map(|o| o.action)).or_else(|| {
            self.giot.as_ref().filter(|g| matches!(&g.driver, super::actor::Driver::Motion(m) if m.style == super::actor::Style::RunOff)).map(|_| crate::scene::SceneAction::RunOff)
        })
    }

    /// The watering spot beside the pot, while it is up.
    pub(crate) fn test_pot_stand(&self) -> Option<PointF> {
        self.garden_spot().map(|s| s.stand)
    }

    /// Pose Giọt was drawn in this frame.
    pub(crate) fn test_pose(&self) -> Option<crate::character::Pose> {
        self.giot.as_ref().and_then(|g| g.frame.as_ref()).map(|f| f.pose)
    }

    /// Giọt's `clip_out` this frame (hiding behind a window).
    pub(crate) fn test_clip_out(&self) -> Option<crate::geom::RectF> {
        self.giot.as_ref().and_then(|g| g.frame.as_ref()).and_then(|f| f.clip_out)
    }

    pub(crate) fn test_in_physics(&self) -> bool {
        self.giot.as_ref().is_some_and(|g| matches!(g.driver, super::actor::Driver::Physics(_)))
    }

    pub(crate) fn test_entrance(&self) -> Option<crate::entrance::EntranceId> {
        self.entrance
    }

    /// The pot's growth position as drawn this frame.
    pub(crate) fn test_pot_growth(&self) -> Option<f32> {
        self.pot_view.map(|v| v.growth)
    }

    pub(crate) fn test_answered(&self) -> bool {
        self.answer.is_some()
    }

    pub(crate) fn test_scene(&self) -> Option<String> {
        match self.run.as_ref().map(|r| &r.task) {
            Some(Task::Script { cursor, .. }) => cursor.scene_id().map(str::to_string),
            _ => None,
        }
    }
}

impl Show {
    /// A paper card (quests, sticker book, diary, fact) is on the desk.
    pub(crate) fn test_paper(&self) -> bool {
        self.paper.is_some()
    }

    /// While Giọt and the other actor run a chase lap: (Giọt's start x, the other's start x, rightward).
    pub(crate) fn test_lap(&self) -> Option<(f32, f32, bool)> {
        use super::actor::{Driver, Style};
        let lap = |d: &Driver| match d {
            Driver::Motion(m) => match m.style {
                Style::Lap { rightward, .. } => Some((m.from.x, rightward)),
                _ => None,
            },
            _ => None,
        };
        let (gx, right) = lap(&self.giot.as_ref()?.driver)?;
        let (ox, _) = lap(&self.other.as_ref()?.driver)?;
        Some((gx, ox, right))
    }
}
