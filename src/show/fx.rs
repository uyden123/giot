//! Staged scene actions (docs/arch/architecture.md § Show/director/scene contract, Scene actions): a coworker's tease that
//! really lands (pillow, water balloon, feather, paper plane) and Giọt's own throws, dressing up, a selfie, fertilizing the
//! pot, a seed held up, shopping, a sticker pack torn open, a parcel for the house, the pot shining, cheering and the shared
//! tree's fruit. Each one is a timeline over `t` seconds of the actor's pose, expression, dissolve and props (`apply`, called
//! by the actor's overlay) plus the particle bursts the show schedules when it starts (`bursts`).
//!
//! Positions are screen px around the feet, sized by the actor's height `h`; `side` (+1 right, -1 left) is where a projectile
//! comes from or goes to, the side of the work area with more room.

use crate::anim::{clamp01, ease_in_out, ease_out_back, ease_out_cubic, lerp, lerp_point};
use crate::character::expression::{Expression, Particle};
use crate::character::{HeldProp, Pose};
use crate::entrance::ActorDirective;
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use crate::scene::SceneAction;
use crate::tuning::GIOT_LOGICAL_HEIGHT;
use std::f32::consts::{PI, TAU};

/// When the pillow, the balloon and the plane reach Giọt, seconds after the step starts.
pub(super) const BONK_HIT_S: f32 = 0.45;
pub(super) const SOAK_HIT_S: f32 = 0.5;
pub(super) const PLANE_HIT_S: f32 = 0.9;
/// The feather is at Giọt's side and the giggling starts.
pub(super) const TICKLE_AT_S: f32 = 0.5;
/// The dressing cloud is thickest and bursts open on the new look.
pub(super) const DRESS_REVEAL_S: f32 = crate::render::props::DRESS_CLOUD_BURST_S;
/// Walk to the pot before the fertilizer is poured.
pub(super) const FERTILIZE_WALK_MS: u64 = 800;
/// Release of a throw (`Pose::Toss` passes 0.5 of its phase here).
const THROW_RELEASE_S: f32 = 0.45;
const TOSS_S: f32 = 0.9;
const PACK_TEAR_S: f32 = 0.7;

/// Total length of a staged action, ms (`show::action_ms`).
pub(super) fn duration_ms(action: SceneAction) -> u64 {
    match action {
        SceneAction::Bonk => 2_200,
        SceneAction::Soak => 2_600,
        SceneAction::Tickle | SceneAction::PlaneHit => 2_400,
        SceneAction::ThrowPillow | SceneAction::ThrowBalloon | SceneAction::ThrowFeather | SceneAction::ThrowPlane => 1_400,
        SceneAction::RunOff => 1_600,
        SceneAction::Dress => 2_600,
        SceneAction::Selfie | SceneAction::Cheer => 1_600,
        SceneAction::Fertilize => FERTILIZE_WALK_MS + 2_200,
        SceneAction::ShowSeed | SceneAction::PotShine => 1_200,
        SceneAction::Shop | SceneAction::Carry | SceneAction::ShowFruit | SceneAction::ReadNote | SceneAction::Focus => 1_800,
        SceneAction::OpenPack => 2_200,
        _ => 0,
    }
}

/// Particle bursts of a staged action: (particle, ms after the step starts), at the subject's head.
pub(super) fn bursts(action: SceneAction) -> &'static [(Particle, u64)] {
    match action {
        SceneAction::Bonk => &[(Particle::Stars, 450), (Particle::Exclaim, 470)],
        SceneAction::Soak => &[(Particle::Droplet, 500), (Particle::Droplet, 1_550), (Particle::Droplet, 1_850)],
        SceneAction::Tickle => &[(Particle::Heart, 1_300)],
        SceneAction::PlaneHit => &[(Particle::Exclaim, 900), (Particle::Question, 1_500)],
        SceneAction::ThrowPillow | SceneAction::ThrowBalloon | SceneAction::ThrowFeather | SceneAction::ThrowPlane => &[(Particle::Dust, 450)],
        SceneAction::RunOff => &[(Particle::Dust, 0), (Particle::Dust, 500)],
        SceneAction::Dress => &[(Particle::Sparkle, 1_150), (Particle::Heart, 1_900)],
        SceneAction::Selfie => &[(Particle::Sparkle, 850)],
        SceneAction::Fertilize => &[(Particle::Sparkle, FERTILIZE_WALK_MS + 1_800)],
        SceneAction::ShowSeed => &[(Particle::Sparkle, 250)],
        SceneAction::Shop => &[(Particle::Coin, 0), (Particle::Coin, 650)],
        SceneAction::OpenPack => &[(Particle::Confetti, 700), (Particle::Sparkle, 900)],
        SceneAction::Carry => &[(Particle::Sparkle, 1_200)],
        SceneAction::PotShine => &[(Particle::Heart, 600)],
        SceneAction::Cheer => &[(Particle::Confetti, 0)],
        SceneAction::ShowFruit => &[(Particle::Sparkle, 500), (Particle::Heart, 1_100)],
        SceneAction::ReadNote => &[(Particle::Question, 500), (Particle::Sparkle, 1_200)],
        SceneAction::Focus => &[(Particle::Sparkle, 1_300)],
        _ => &[],
    }
}

/// Whether `action` is one of this module's.
pub(super) fn staged(action: SceneAction) -> bool {
    duration_ms(action) > 0
}

/// Parabola from `a` to `b` reaching `peak` px above the straight line halfway.
fn arc(a: PointF, b: PointF, u: f32, peak: f32) -> PointF {
    let u = clamp01(u);
    lerp_point(a, b, u).offset(0.0, -4.0 * peak * u * (1.0 - u))
}

/// Direction of travel at `u` along `arc`, radians clockwise on screen.
fn arc_angle(a: PointF, b: PointF, u: f32, peak: f32) -> f32 {
    let dy = (b.y - a.y) - 4.0 * peak * (1.0 - 2.0 * clamp01(u));
    dy.atan2(b.x - a.x)
}

/// 1 on a hit, ringing down like a struck jelly.
fn ring(since: f32, rate: f32, freq: f32) -> f32 {
    if since < 0.0 {
        return 0.0;
    }
    (-since * rate).exp() * (since * freq).cos()
}

/// Fades the last `tail` seconds of `dur`.
fn tail_fade(t: f32, dur: f32, tail: f32) -> f32 {
    clamp01((dur - t) / tail)
}

/// The pose, expression and props of a staged `action` `t` seconds in (`dur` long); false for other actions.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply(d: &mut ActorDirective, expr: &mut Expression, dissolve: &mut f32, props: &mut Vec<PropSpec>, action: SceneAction, t: f32, dur: f32, side: f32, h: f32) -> bool {
    let feet = d.feet;
    let at = |dx: f32, dy: f32| feet.offset(dx * h, dy * h);
    // Logical px of the rig to screen px.
    let s = h / GIOT_LOGICAL_HEIGHT;
    let facing = |flip: bool| if flip { -1.0 } else { 1.0 };
    let cycle = |period: f32| (t / period).fract();
    match action {
        SceneAction::Bonk => {
            let (from, head, floor) = (at(side * 3.0, -1.25), at(side * 0.15, -0.82), at(side * 0.85, -0.09));
            let fade = tail_fade(t, dur, 0.35);
            let (pos, angle) = if t < BONK_HIT_S {
                let u = t / BONK_HIT_S;
                (arc(from, head, u, 0.25 * h), -side * TAU * 1.2 * u)
            } else {
                let u = clamp01((t - BONK_HIT_S) / 0.6);
                let spin = -side * TAU * 1.2 + side * PI * 1.5 * ease_out_cubic(u);
                (arc(head, floor, ease_in_out(u), 0.45 * h), spin)
            };
            props.push(PropSpec { prop: Prop::Pillow { angle, fade }, at: pos });
            let since = t - BONK_HIT_S;
            if since >= 0.0 {
                d.squash = 1.0 - 0.26 * ring(since, 5.0, 24.0);
                d.rotation = -side * 0.32 * (-since * 4.0).exp();
                *expr = Expression::Dizzy;
                if since > 0.35 && t < dur - 0.2 {
                    d.pose = Pose::Dizzy { phase: ((since - 0.35) / 0.9).fract() };
                }
            }
        }
        SceneAction::Soak => {
            let (from, top) = (at(side * 2.6, -1.5), at(side * 0.05, -0.96));
            let since = t - SOAK_HIT_S;
            if since < 0.0 {
                let u = t / SOAK_HIT_S;
                props.push(PropSpec { prop: Prop::WaterBalloon { squish: 0.12 * (t * 30.0).sin(), fade: 1.0 }, at: arc(from, top, u, 0.35 * h) });
                return true;
            }
            if since < crate::render::props::SPLASH_DURATION_S {
                props.push(PropSpec { prop: Prop::Splash { t: since }, at: top });
            }
            if since < 1.1 {
                props.push(PropSpec { prop: Prop::Rain { t: since }, at: feet });
            }
            *expr = Expression::Panicked;
            d.squash = 1.0 - 0.3 * ring(since, 4.0, 18.0);
            let shake = t - 1.5;
            if (0.0..0.8).contains(&shake) {
                let env = (PI * shake / 0.8).sin();
                d.rotation = 0.16 * env * (shake * 40.0).sin();
                d.squash = 1.0 + 0.05 * env * (shake * 40.0).cos();
                *expr = Expression::Determined;
            } else if shake >= 0.8 {
                *expr = Expression::Sulky;
            }
        }
        SceneAction::Tickle => {
            let (from, rest) = (at(side * 2.2, -0.75), at(side * 0.46, -0.4));
            let fade = tail_fade(t, dur, 0.3);
            let base = if side > 0.0 { PI + 0.5 } else { -0.5 };
            let (pos, angle) = if t < TICKLE_AT_S {
                let u = ease_out_cubic(t / TICKLE_AT_S);
                (lerp_point(from, rest, u).offset(0.0, -0.12 * h * (PI * u).sin()), base + 0.4 * (t * 9.0).sin())
            } else if t < dur - 0.4 {
                (rest.offset(0.0, 0.05 * h * (t * 17.0).sin()), base + 0.55 * (t * 23.0).sin())
            } else {
                let u = ease_in_out((t - (dur - 0.4)) / 0.4);
                (lerp_point(rest, from, u), base + 0.3 * (t * 9.0).sin())
            };
            props.push(PropSpec { prop: Prop::Feather { angle, fade }, at: pos });
            if t >= TICKLE_AT_S - 0.05 && t < dur - 0.3 {
                d.pose = Pose::Giggle { phase: cycle(0.4) };
                *expr = Expression::Laughing;
                d.flip_x = side < 0.0;
            }
        }
        SceneAction::PlaneHit => {
            let (from, head, floor) = (at(side * 3.2, -1.45), at(side * 0.12, -0.95), at(side * 0.7, -0.06));
            let since = t - PLANE_HIT_S;
            let (pos, angle) = if since < 0.0 {
                let u = ease_in_out(t / PLANE_HIT_S);
                let bob = 0.09 * h * (TAU * u).sin();
                let ahead = ease_in_out((t + 0.02) / PLANE_HIT_S);
                let p = lerp_point(from, head, u).offset(0.0, bob);
                let q = lerp_point(from, head, ahead).offset(0.0, 0.09 * h * (TAU * ahead).sin());
                (p, (q.y - p.y).atan2(q.x - p.x))
            } else {
                let u = clamp01(since / 0.55);
                let flat = if side > 0.0 { PI } else { 0.0 };
                let nose_down = if side > 0.0 { PI - 0.9 } else { 0.9 };
                (arc(head, floor, ease_in_out(u), 0.2 * h), lerp(nose_down, flat, clamp01((u - 0.5) * 2.0)))
            };
            if since < dur - PLANE_HIT_S - 0.25 {
                props.push(PropSpec { prop: Prop::PaperPlane { angle }, at: pos });
            }
            if since >= 0.0 {
                d.squash = 1.0 - 0.1 * ring(since, 6.0, 20.0);
                *expr = if since < 0.45 { Expression::Startled } else { Expression::Curious };
                d.flip_x = side < 0.0;
                if since > 0.5 {
                    d.rotation = 0.08 * side * clamp01((since - 0.5) / 0.3);
                }
            }
        }
        SceneAction::ThrowPillow | SceneAction::ThrowBalloon | SceneAction::ThrowFeather | SceneAction::ThrowPlane => {
            d.flip_x = side < 0.0;
            d.pose = Pose::Toss { phase: clamp01(t / TOSS_S) };
            let f = side;
            // The hand of `Pose::Toss` (same phase); the projectile rides just
            // beyond the fist, up and out, so it never sits on the face.
            let t0 = clamp01(t / TOSS_S);
            let hand_rig = if t0 < 0.4 {
                let e = ease_in_out(t0 / 0.4);
                (lerp(56.0, 22.0, e), lerp(-36.0, -100.0, e))
            } else {
                let e = clamp01((t0 - 0.4) / 0.1);
                (lerp(22.0, 84.0, e), lerp(-100.0, -80.0, e))
            };
            let hand = feet.offset(f * (hand_rig.0 + 16.0) * s, (hand_rig.1 - 20.0) * s);
            let release = feet.offset(f * 100.0 * s, -100.0 * s);
            let target = at(side * 4.2, -1.7);
            let since = t - THROW_RELEASE_S;
            let u = clamp01(since / 0.85);
            let fade = if since < 0.0 { 1.0 } else { 1.0 - clamp01((u - 0.7) / 0.3) };
            if u >= 1.0 {
                return true;
            }
            let (mut pos, travel) = if since < 0.0 { (hand, 0.0) } else { (arc(release, target, u, 0.4 * h), arc_angle(release, target, u, 0.4 * h)) };
            let forward = if side > 0.0 { 0.0 } else { PI };
            let prop = match action {
                SceneAction::ThrowPillow => Prop::Pillow { angle: side * TAU * 1.5 * u, fade },
                SceneAction::ThrowBalloon => Prop::WaterBalloon { squish: 0.1 * (t * 26.0).sin(), fade },
                SceneAction::ThrowFeather => {
                    // A feather does not fly straight: it sways on its way and rocks.
                    pos = pos.offset(0.08 * h * (t * 11.0).sin() * u, 0.0);
                    Prop::Feather { angle: forward - side * 0.4 + 0.5 * (t * 10.0).sin() * u, fade }
                }
                _ => Prop::PaperPlane { angle: if since < 0.0 { forward - side * 0.3 } else { travel } },
            };
            props.push(PropSpec { prop, at: pos });
        }
        SceneAction::RunOff => {}
        SceneAction::Dress => {
            let anticip = clamp01(t / 0.3);
            if t < 0.3 {
                d.squash = 1.0 - 0.15 * ease_in_out(anticip);
            }
            if t < DRESS_REVEAL_S + 0.45 {
                props.push(PropSpec { prop: Prop::DressCloud { t }, at: feet });
            }
            let hide_in = clamp01((t - 0.25) / 0.15);
            let show_out = clamp01((t - DRESS_REVEAL_S) / 0.15);
            *dissolve = dissolve.max(hide_in * (1.0 - show_out));
            let since = t - DRESS_REVEAL_S;
            if since >= 0.0 {
                *expr = Expression::Elated;
                if since < 0.25 {
                    d.squash = 1.0 + 0.12 * (PI * since / 0.25).sin();
                } else if since < 1.05 {
                    d.pose = Pose::Spin { phase: (since - 0.25) / 0.8 };
                }
            }
        }
        SceneAction::Selfie => {
            d.pose = Pose::Selfie { phase: clamp01(t / dur) };
            d.held = Some(HeldProp::Camera);
            *expr = Expression::Elated;
            let flash = t - 0.85;
            if (0.0..crate::render::props::FLASH_DURATION_S).contains(&flash) {
                let f = facing(d.flip_x);
                props.push(PropSpec { prop: Prop::Flash { t: flash }, at: feet.offset(f * 82.0 * s, -80.0 * s) });
            }
        }
        SceneAction::Fertilize => {
            d.pose = Pose::Water { phase: cycle(1.0) };
            d.held = Some(HeldProp::FertilizerBag);
            d.flip_x = side < 0.0;
            *expr = Expression::Determined;
        }
        SceneAction::ShowSeed => {
            d.held = Some(HeldProp::Seed);
            *expr = Expression::Happy;
            if t < 0.5 {
                let u = t / 0.5;
                d.feet = feet.offset(0.0, -4.0 * u * (1.0 - u) * 0.18 * h);
                d.pose = Pose::Jump;
            }
        }
        SceneAction::Shop => {
            d.held = Some(HeldProp::ShoppingBag);
            *expr = Expression::Elated;
            let hop = (t / 0.6).fract();
            if t < 1.2 {
                d.feet = feet.offset(0.0, -4.0 * hop * (1.0 - hop) * 0.2 * h);
                d.pose = Pose::Jump;
                d.squash = 1.0 + 0.08 * (PI * hop).sin();
            }
        }
        SceneAction::OpenPack => {
            let since = t - PACK_TEAR_S;
            if since < 0.0 {
                d.held = Some(HeldProp::StickerPack);
                d.rotation = 0.07 * (t * 34.0).sin() * clamp01(t / 0.2);
                *expr = Expression::Curious;
            } else {
                let f = facing(d.flip_x);
                props.push(PropSpec { prop: Prop::StickerFly { t: since }, at: feet.offset(f * 0.3 * h, -0.62 * h) });
                d.pose = Pose::Cheer { phase: (since / 0.9).fract() };
                *expr = Expression::Elated;
            }
        }
        SceneAction::Carry => {
            d.held = Some(HeldProp::Parcel);
            *expr = Expression::Happy;
            if t < 1.0 {
                let hop = (t / 0.5).fract();
                d.feet = feet.offset(0.0, -4.0 * hop * (1.0 - hop) * 0.12 * h);
                d.pose = Pose::Jump;
            }
        }
        SceneAction::PotShine => {
            d.pose = Pose::Clap { phase: cycle(0.3) };
            *expr = Expression::Elated;
        }
        SceneAction::Cheer => {
            d.pose = Pose::Cheer { phase: cycle(0.9) };
            *expr = Expression::Elated;
        }
        SceneAction::ShowFruit => {
            let p = clamp01(t / dur);
            d.pose = if p > 0.2 { Pose::Jump } else { Pose::Stand };
            let lift = if p > 0.2 { ease_out_back(clamp01((p - 0.2) / 0.3)) * 0.1 * h } else { 0.0 };
            d.feet = feet.offset(0.0, -lift);
            *expr = Expression::Elated;
        }
        // Both sit for a moment with the book; the last fifth stands back up so the line after starts on her feet.
        SceneAction::ReadNote | SceneAction::Focus => {
            let p = clamp01(t / dur);
            if p < 0.85 {
                let phase = cycle(1.2);
                d.pose = if action == SceneAction::ReadNote { Pose::Read { phase } } else { Pose::Focus { phase } };
                d.held = Some(HeldProp::Book);
            }
            *expr = match action {
                SceneAction::ReadNote if p < 0.4 => Expression::Curious,
                SceneAction::ReadNote => Expression::Happy,
                _ => Expression::Determined,
            };
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::RectF;

    const H: f32 = 140.0;

    fn run(action: SceneAction, t: f32, side: f32) -> (ActorDirective, Expression, f32, Vec<PropSpec>) {
        let mut d = ActorDirective::at(PointF::new(1000.0, 900.0));
        let (mut expr, mut dissolve, mut props) = (Expression::Neutral, 0.0, Vec::new());
        assert!(apply(&mut d, &mut expr, &mut dissolve, &mut props, action, t, duration_ms(action) as f32 / 1000.0, side, H));
        (d, expr, dissolve, props)
    }

    #[test]
    fn reading_the_quests_and_starting_a_pomodoro_sit_with_the_book_then_stand_up() {
        for action in [SceneAction::ReadNote, SceneAction::Focus] {
            let (d, ..) = run(action, 0.6, 1.0);
            assert!(matches!(d.pose, Pose::Read { .. } | Pose::Focus { .. }), "{action:?} sits");
            assert_eq!(d.held, Some(HeldProp::Book));
            let (d, ..) = run(action, 1.75, 1.0);
            assert_eq!(d.held, None, "{action:?} ends on her feet with the cup back");
        }
    }

    #[test]
    fn every_machine_event_has_a_pose() {
        for event in crate::machine::MachineEvent::ALL {
            assert_ne!(crate::show::machine_action(event), SceneAction::None, "{event:?}");
        }
    }

    const STAGED: [SceneAction; 19] = [
        SceneAction::Bonk,
        SceneAction::Soak,
        SceneAction::Tickle,
        SceneAction::PlaneHit,
        SceneAction::ThrowPillow,
        SceneAction::ThrowBalloon,
        SceneAction::ThrowFeather,
        SceneAction::ThrowPlane,
        SceneAction::RunOff,
        SceneAction::Dress,
        SceneAction::Selfie,
        SceneAction::Fertilize,
        SceneAction::ShowSeed,
        SceneAction::Shop,
        SceneAction::OpenPack,
        SceneAction::Carry,
        SceneAction::PotShine,
        SceneAction::Cheer,
        SceneAction::ShowFruit,
    ];

    #[test]
    fn every_staged_action_has_a_length_and_stays_finite_all_the_way_through() {
        for action in STAGED {
            let dur = duration_ms(action);
            assert!(staged(action) && dur >= 1_000, "{action:?}");
            for i in 0..=40 {
                let t = dur as f32 / 1000.0 * i as f32 / 40.0;
                for side in [-1.0, 1.0] {
                    let (d, _, dissolve, props) = run(action, t, side);
                    assert!(d.feet.x.is_finite() && d.feet.y.is_finite() && d.rotation.is_finite() && d.squash > 0.3, "{action:?} t {t}");
                    assert!((0.0..=1.0).contains(&dissolve), "{action:?} t {t}");
                    for p in props {
                        assert!(p.at.x.is_finite() && p.at.y.is_finite(), "{action:?} t {t} {p:?}");
                    }
                }
            }
            for &(_, at) in bursts(action) {
                assert!(at < dur, "{action:?} bursts after its end");
            }
        }
        assert!(!staged(SceneAction::Jump) && !staged(SceneAction::Tremble));
    }

    #[test]
    fn the_pillow_flies_in_from_the_roomy_side_lands_on_the_head_then_on_the_floor_and_giot_goes_dizzy() {
        let pillow = |t: f32, side: f32| run(SceneAction::Bonk, t, side).3.into_iter().find(|p| matches!(p.prop, Prop::Pillow { .. })).map(|p| p.at);
        let feet = PointF::new(1000.0, 900.0);
        let start = pillow(0.0, 1.0).unwrap();
        assert!(start.x > feet.x + 2.0 * H, "comes from the right: {start:?}");
        assert!(pillow(0.0, -1.0).unwrap().x < feet.x - 2.0 * H, "or from the left");
        let hit = pillow(BONK_HIT_S, 1.0).unwrap();
        assert!((hit.x - feet.x).abs() < 0.3 * H && hit.y < feet.y - 0.6 * H, "on the head: {hit:?}");
        let rest = pillow(1.5, 1.0).unwrap();
        assert!(rest.y > feet.y - 0.2 * H && rest.x > feet.x, "on the floor beside Giọt: {rest:?}");
        let (before, e0, _, _) = run(SceneAction::Bonk, 0.2, 1.0);
        assert!(before.squash == 1.0 && e0 == Expression::Neutral, "nothing happens before the hit");
        let (after, e1, _, _) = run(SceneAction::Bonk, 1.2, 1.0);
        assert!(matches!(after.pose, Pose::Dizzy { .. }) && e1 == Expression::Dizzy);
    }

    #[test]
    fn the_balloon_bursts_into_a_splash_and_rain_and_giot_shakes_dry() {
        let kinds = |t: f32| run(SceneAction::Soak, t, -1.0).3.into_iter().map(|p| std::mem::discriminant(&p.prop)).collect::<Vec<_>>();
        let balloon = std::mem::discriminant(&Prop::WaterBalloon { squish: 0.0, fade: 1.0 });
        let splash = std::mem::discriminant(&Prop::Splash { t: 0.0 });
        let rain = std::mem::discriminant(&Prop::Rain { t: 0.0 });
        assert_eq!(kinds(0.2), vec![balloon]);
        let burst = kinds(SOAK_HIT_S + 0.1);
        assert!(burst.contains(&splash) && burst.contains(&rain) && !burst.contains(&balloon));
        let shaking: Vec<f32> = (0..8).map(|i| run(SceneAction::Soak, 1.6 + i as f32 * 0.05, -1.0).0.rotation).collect();
        assert!(shaking.iter().any(|r| *r > 0.05) && shaking.iter().any(|r| *r < -0.05), "{shaking:?}");
    }

    #[test]
    fn the_dressing_cloud_hides_giot_until_the_reveal() {
        assert_eq!(run(SceneAction::Dress, 0.1, 1.0).2, 0.0);
        assert_eq!(run(SceneAction::Dress, 0.8, 1.0).2, 1.0, "hidden in the cloud");
        let (d, expr, dissolve, props) = run(SceneAction::Dress, DRESS_REVEAL_S + 0.6, 1.0);
        assert_eq!(dissolve, 0.0);
        assert!(matches!(d.pose, Pose::Spin { .. }) && expr == Expression::Elated);
        assert!(props.is_empty(), "the cloud is gone");
    }

    #[test]
    fn a_throw_leaves_the_hand_toward_the_side_and_is_gone_before_the_step_ends() {
        for side in [-1.0f32, 1.0] {
            for action in [SceneAction::ThrowPillow, SceneAction::ThrowBalloon, SceneAction::ThrowFeather, SceneAction::ThrowPlane] {
                let (d, _, _, held) = run(action, 0.2, side);
                assert_eq!(d.flip_x, side < 0.0, "faces the throw");
                assert_eq!(held.len(), 1, "{action:?} in the hand");
                let far = run(action, 1.1, side).3;
                let x = far[0].at.x - 1000.0;
                assert!(x * side > 2.0 * H, "{action:?} flies off: {x}");
                assert!(run(action, 1.39, side).3.is_empty(), "{action:?} gone");
            }
        }
    }

    #[test]
    fn props_of_every_staged_action_stay_within_a_few_actor_heights() {
        let near = RectF::new(1000.0 - 5.0 * H, 900.0 - 3.0 * H, 1000.0 + 5.0 * H, 900.0 + 0.5 * H);
        for action in STAGED {
            for i in 0..=30 {
                let t = duration_ms(action) as f32 / 1000.0 * i as f32 / 30.0;
                for p in run(action, t, 1.0).3 {
                    assert!(near.contains(p.at), "{action:?} t {t}: {:?}", p.at);
                }
            }
        }
    }
}
