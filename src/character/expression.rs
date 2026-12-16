//! Expressions as pure parameter sets (no sprites). Shared by Giọt, the cast, the visitor and skins.
//! Every `Expression` maps to an `ExpressionParams`; the render sheet shows them all.
//! `as_str`/`parse` are the names used by `--demo-mood` and logs.

use serde::{Deserialize, Serialize};

/// Minimum set (vui, hớn hở, ngại ngùng, tò mò, năn nỉ, dỗi, ghen tỵ, buồn, hoảng, chóng mặt, buồn ngủ, khô héo,
/// xúc động) plus neutral, sleeping, laughing, blissful (petted), startled, determined, smug, yawning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Expression {
    Neutral,
    Happy,
    Elated,
    Blissful,
    Laughing,
    Shy,
    Curious,
    Pleading,
    Sulky,
    Jealous,
    Sad,
    Panicked,
    Startled,
    Dizzy,
    Sleepy,
    Sleeping,
    Withered,
    Moved,
    Determined,
    Smug,
    /// Sleepy eyes + `Mouth::Yawn` (the `Yawn` ambient moment).
    Yawning,
}

impl Expression {
    pub const ALL: [Expression; 21] = [
        Expression::Neutral,
        Expression::Happy,
        Expression::Elated,
        Expression::Blissful,
        Expression::Laughing,
        Expression::Shy,
        Expression::Curious,
        Expression::Pleading,
        Expression::Sulky,
        Expression::Jealous,
        Expression::Sad,
        Expression::Panicked,
        Expression::Startled,
        Expression::Dizzy,
        Expression::Sleepy,
        Expression::Sleeping,
        Expression::Withered,
        Expression::Moved,
        Expression::Determined,
        Expression::Smug,
        Expression::Yawning,
    ];

    /// The snake_case name used in scenes.toml and `--demo-mood`.
    pub fn as_str(self) -> &'static str {
        match self {
            Expression::Neutral => "neutral",
            Expression::Happy => "happy",
            Expression::Elated => "elated",
            Expression::Blissful => "blissful",
            Expression::Laughing => "laughing",
            Expression::Shy => "shy",
            Expression::Curious => "curious",
            Expression::Pleading => "pleading",
            Expression::Sulky => "sulky",
            Expression::Jealous => "jealous",
            Expression::Sad => "sad",
            Expression::Panicked => "panicked",
            Expression::Startled => "startled",
            Expression::Dizzy => "dizzy",
            Expression::Sleepy => "sleepy",
            Expression::Sleeping => "sleeping",
            Expression::Withered => "withered",
            Expression::Moved => "moved",
            Expression::Determined => "determined",
            Expression::Smug => "smug",
            Expression::Yawning => "yawning",
        }
    }

    pub fn parse(s: &str) -> Option<Expression> {
        Expression::ALL.into_iter().find(|e| e.as_str() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Eyes {
    Round,
    /// ^^
    Happy,
    /// -- (closed line)
    Closed,
    /// @_@
    Swirl,
    Star,
    /// Brimming with tears.
    Teary,
    /// Half-lidded, droopy.
    Sleepy,
    /// Wide, tiny pupils.
    Wide,
    /// Side-eye (direction from `flip_x`).
    Glance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mouth {
    Smile,
    Grin,
    Flat,
    /// Bĩu môi.
    Pout,
    /// Small "o".
    Open,
    Wobbly,
    Frown,
    Yawn,
    /// ":3".
    Cat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Brows {
    Hidden,
    Relaxed,
    Raised,
    Worried,
    Angry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hands {
    /// Pose decides (holds the cup when idle).
    Auto,
    CoverFace,
    Clasped,
    Raised,
    OnCheeks,
}

/// Effect particles around the head (drawn by `render::particles`). Scene-scale effects (rain, vapor, splash) are
/// `render::props::Prop`s, and Mây Mẹ's rain over the pot is `render::garden::PotView::rain`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Particle {
    Heart,
    Sweat,
    Zzz,
    /// "#" anger mark.
    Anger,
    Sparkle,
    Tear,
    /// Dizzy stars.
    Stars,
    /// Music note (`dance_notes`, humming).
    Note,
    /// Soap bubble.
    Bubble,
    Leaf,
    /// Flower petal.
    Petal,
    Snow,
    Confetti,
    /// "!" mark.
    Exclaim,
    /// "?" mark.
    Question,
    /// Water droplet spray (sneeze, splash).
    Droplet,
    /// Dust puff (landing, skid, skate).
    Dust,
    /// Gold coin (lì xì).
    Coin,
}

impl Particle {
    /// The particles that exist since 0.2.0; art for them is separate from the original seven.
    pub const NEW: [Particle; 11] = [
        Particle::Note,
        Particle::Bubble,
        Particle::Leaf,
        Particle::Petal,
        Particle::Snow,
        Particle::Confetti,
        Particle::Exclaim,
        Particle::Question,
        Particle::Droplet,
        Particle::Dust,
        Particle::Coin,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpressionParams {
    pub eyes: Eyes,
    pub mouth: Mouth,
    pub brows: Brows,
    /// Cheek blush 0..=1.
    pub blush: f32,
    pub puff_cheeks: bool,
    /// Vertical body scale; 1 neutral, < 1 deflated (sad), > 1 perky.
    pub squash: f32,
    /// Head/body tilt, radians.
    pub tilt: f32,
    /// 0 facing .. 0.5 half turned away (sulking).
    pub turn: f32,
    /// Highlight strength 0..=1.
    pub gloss: f32,
    /// Body color saturation 0..=1 (withered is pale).
    pub saturation: f32,
    /// Shiver amplitude in logical px (panicked).
    pub tremble: f32,
    pub hands: Hands,
    pub particle: Option<Particle>,
}

/// Calm, facing, cheeks lightly pink: the base every expression edits.
const BASE: ExpressionParams = ExpressionParams {
    eyes: Eyes::Round,
    mouth: Mouth::Smile,
    brows: Brows::Hidden,
    blush: 0.35,
    puff_cheeks: false,
    squash: 1.0,
    tilt: 0.0,
    turn: 0.0,
    gloss: 0.9,
    saturation: 1.0,
    tremble: 0.0,
    hands: Hands::Auto,
    particle: None,
};

pub fn params(e: Expression) -> ExpressionParams {
    use Brows as B;
    use Eyes as E;
    use Mouth as M;
    match e {
        Expression::Neutral => BASE,
        Expression::Happy => ExpressionParams { brows: B::Relaxed, blush: 0.55, squash: 1.03, gloss: 1.0, ..BASE },
        Expression::Elated => ExpressionParams {
            eyes: E::Star,
            mouth: M::Grin,
            brows: B::Raised,
            blush: 0.7,
            squash: 1.07,
            gloss: 1.0,
            particle: Some(Particle::Sparkle),
            ..BASE
        },
        Expression::Blissful => ExpressionParams {
            eyes: E::Happy,
            mouth: M::Cat,
            brows: B::Relaxed,
            blush: 0.85,
            squash: 1.02,
            tilt: 0.08,
            gloss: 1.0,
            particle: Some(Particle::Heart),
            ..BASE
        },
        Expression::Laughing => ExpressionParams {
            eyes: E::Happy,
            mouth: M::Grin,
            brows: B::Raised,
            blush: 0.6,
            squash: 1.04,
            gloss: 1.0,
            tremble: 0.6,
            ..BASE
        },
        Expression::Shy => ExpressionParams {
            eyes: E::Happy,
            mouth: M::Wobbly,
            brows: B::Worried,
            blush: 1.0,
            squash: 0.97,
            tilt: 0.1,
            hands: Hands::CoverFace,
            ..BASE
        },
        Expression::Curious => {
            ExpressionParams { mouth: M::Open, brows: B::Raised, squash: 1.02, tilt: 0.18, gloss: 1.0, ..BASE }
        }
        Expression::Pleading => ExpressionParams {
            eyes: E::Teary,
            mouth: M::Wobbly,
            brows: B::Worried,
            blush: 0.6,
            squash: 0.98,
            tilt: -0.06,
            hands: Hands::Clasped,
            ..BASE
        },
        Expression::Sulky => ExpressionParams {
            eyes: E::Glance,
            mouth: M::Pout,
            brows: B::Angry,
            blush: 0.7,
            puff_cheeks: true,
            turn: 0.5,
            gloss: 0.85,
            particle: Some(Particle::Anger),
            ..BASE
        },
        Expression::Jealous => ExpressionParams { eyes: E::Glance, mouth: M::Pout, brows: B::Angry, blush: 0.3, ..BASE },
        Expression::Sad => ExpressionParams {
            mouth: M::Frown,
            brows: B::Worried,
            blush: 0.2,
            squash: 0.85,
            gloss: 0.6,
            saturation: 0.85,
            ..BASE
        },
        Expression::Panicked => ExpressionParams {
            eyes: E::Wide,
            mouth: M::Wobbly,
            brows: B::Worried,
            blush: 0.2,
            squash: 1.04,
            tremble: 1.6,
            particle: Some(Particle::Sweat),
            ..BASE
        },
        Expression::Startled => {
            ExpressionParams { eyes: E::Wide, mouth: M::Open, brows: B::Raised, blush: 0.2, squash: 1.1, ..BASE }
        }
        Expression::Dizzy => ExpressionParams {
            eyes: E::Swirl,
            mouth: M::Wobbly,
            blush: 0.3,
            squash: 0.97,
            tilt: 0.1,
            particle: Some(Particle::Stars),
            ..BASE
        },
        Expression::Sleepy => ExpressionParams {
            eyes: E::Sleepy,
            mouth: M::Flat,
            blush: 0.3,
            squash: 0.96,
            gloss: 0.75,
            particle: Some(Particle::Zzz),
            ..BASE
        },
        Expression::Sleeping => ExpressionParams {
            eyes: E::Closed,
            mouth: M::Open,
            blush: 0.4,
            squash: 0.94,
            tilt: 0.1,
            gloss: 0.8,
            particle: Some(Particle::Zzz),
            ..BASE
        },
        Expression::Withered => ExpressionParams {
            eyes: E::Sleepy,
            mouth: M::Flat,
            brows: B::Worried,
            blush: 0.1,
            squash: 0.9,
            gloss: 0.25,
            saturation: 0.45,
            ..BASE
        },
        Expression::Moved => ExpressionParams {
            eyes: E::Teary,
            mouth: M::Wobbly,
            brows: B::Worried,
            blush: 0.8,
            gloss: 1.0,
            hands: Hands::OnCheeks,
            particle: Some(Particle::Tear),
            ..BASE
        },
        Expression::Determined => {
            ExpressionParams { mouth: M::Flat, brows: B::Angry, blush: 0.3, squash: 1.05, gloss: 1.0, ..BASE }
        }
        Expression::Smug => ExpressionParams {
            eyes: E::Glance,
            mouth: M::Cat,
            brows: B::Relaxed,
            blush: 0.4,
            tilt: 0.08,
            particle: Some(Particle::Sparkle),
            ..BASE
        },
        Expression::Yawning => ExpressionParams {
            eyes: E::Sleepy,
            mouth: M::Yawn,
            brows: B::Relaxed,
            blush: 0.25,
            squash: 1.06,
            tilt: -0.05,
            ..BASE
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a viewer can tell apart at a glance (numbers like blush are subtler).
    fn look(p: &ExpressionParams) -> (Eyes, Mouth, Brows, Hands, Option<Particle>, bool, bool) {
        (p.eyes, p.mouth, p.brows, p.hands, p.particle, p.puff_cheeks, p.turn > 0.0)
    }

    #[test]
    fn every_expression_has_in_range_params_and_a_distinct_look() {
        for (i, a) in Expression::ALL.iter().enumerate() {
            let p = params(*a);
            for (name, v, lo, hi) in [
                ("blush", p.blush, 0.0, 1.0),
                ("gloss", p.gloss, 0.0, 1.0),
                ("saturation", p.saturation, 0.0, 1.0),
                ("turn", p.turn, 0.0, 0.5),
                ("squash", p.squash, 0.8, 1.2),
                ("tilt", p.tilt, -0.3, 0.3),
                ("tremble", p.tremble, 0.0, 3.0),
            ] {
                assert!((lo..=hi).contains(&v), "{a:?} {name} = {v}");
            }
            for b in &Expression::ALL[i + 1..] {
                assert_ne!(look(&p), look(&params(*b)), "{a:?} and {b:?} look the same");
            }
        }
    }

    #[test]
    fn spec_signatures_hold() {
        let p = params;
        assert_eq!(p(Expression::Shy).hands, Hands::CoverFace);
        assert!(p(Expression::Shy).blush >= p(Expression::Happy).blush);
        let sulky = p(Expression::Sulky);
        assert!(sulky.puff_cheeks && sulky.turn >= 0.5 && sulky.eyes == Eyes::Glance);
        assert_eq!(sulky.particle, Some(Particle::Anger));
        let jealous = p(Expression::Jealous);
        assert!(jealous.eyes == Eyes::Glance && jealous.mouth == Mouth::Pout && jealous.turn == 0.0);
        assert!(p(Expression::Sad).squash < p(Expression::Neutral).squash);
        assert!(p(Expression::Panicked).tremble > 0.0 && p(Expression::Panicked).eyes == Eyes::Wide);
        assert_eq!(p(Expression::Dizzy).eyes, Eyes::Swirl);
        assert_eq!(p(Expression::Elated).eyes, Eyes::Star);
        let withered = p(Expression::Withered);
        assert!(Expression::ALL.iter().all(|e| p(*e).saturation >= withered.saturation));
        assert!(Expression::ALL.iter().all(|e| p(*e).gloss >= withered.gloss));
        assert_eq!(p(Expression::Pleading).hands, Hands::Clasped);
        assert_eq!(p(Expression::Moved).particle, Some(Particle::Tear));
        assert_eq!(p(Expression::Yawning).mouth, Mouth::Yawn);
        assert_eq!(p(Expression::Blissful).eyes, Eyes::Happy);
        for e in [Expression::Sleepy, Expression::Sleeping] {
            assert_eq!(p(e).particle, Some(Particle::Zzz));
        }
    }

    #[test]
    fn names_round_trip_and_match_serde() {
        for e in Expression::ALL {
            assert_eq!(Expression::parse(e.as_str()), Some(e));
            #[derive(serde::Deserialize)]
            struct W {
                e: Expression,
            }
            let w: W = toml::from_str(&format!("e = \"{}\"", e.as_str())).unwrap();
            assert_eq!(w.e, e);
        }
    }
}
