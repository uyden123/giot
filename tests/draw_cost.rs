//! Draw cost of the heaviest art (docs/arch/architecture.md § Art kit, light and grade): average milliseconds per draw of Giọt, a giant
//! plant and a speech bubble at monitor scale 1 and 2. Uses only API that 0.3.3 also has (bar the bubble's `pop`), so a copy measures the baseline.
//! Run: `cargo test --release --test draw_cost -- --ignored --nocapture`.

use giot::alive::AliveFrame;
use giot::bubble::{self, BubbleSpec, BubbleStyle};
use giot::character::expression::{self, Expression};
use giot::character::giot::GiotCharacter;
use giot::character::{Character, CharacterId, DrawParams, Pose};
use giot::garden::PlantKind;
use giot::geom::{PointF, RectF};
use giot::render::garden::{self, PotView};
use giot::render::text::Fonts;
use std::time::Instant;
use tiny_skia::Pixmap;

const RUNS: u32 = 60;

fn report(label: &str, mut draw: impl FnMut()) {
    draw();
    let start = Instant::now();
    for _ in 0..RUNS {
        draw();
    }
    println!("| {label} | {:.2} |", start.elapsed().as_secs_f64() * 1000.0 / f64::from(RUNS));
}

fn giot_params(scale: f32) -> DrawParams<'static> {
    DrawParams {
        pose: Pose::Wave { phase: 0.3 },
        expr: expression::params(Expression::Happy),
        t: 0.7,
        look: PointF::default(),
        blink: 0.0,
        squash: 1.0,
        rotation: 0.0,
        flip_x: false,
        plumpness: 1.0,
        accessories: &[],
        held: None,
        tint: None,
        dissolve: 0.0,
        scale,
        talking: false,
        leaving: false,
        alive: AliveFrame::NEUTRAL,
    }
}

#[test]
#[ignore]
fn draw_cost() {
    println!("| Draw | ms |\n|---|---|");
    for scale in [1.0f32, 2.0] {
        let mut pm = Pixmap::new((260.0 * scale) as u32, (260.0 * scale) as u32).expect("pixmap");
        let p = giot_params(scale);
        report(&format!("Giọt waving, scale {scale}"), || {
            pm.fill(tiny_skia::Color::TRANSPARENT);
            GiotCharacter::new().draw(&mut pm.as_mut(), PointF::new(130.0 * scale, 230.0 * scale), &p);
        });

        for kind in [PlantKind::Apple, PlantKind::GrapeVine, PlantKind::Rose] {
            let view = PotView { plant: kind, growth: 6.0, freshness: 1.0, t: 1.0, giant: 6.0, ..PotView::default() };
            let b = garden::bounds_giant(PointF::default(), scale, 6.0, 1040.0);
            let mut pm = Pixmap::new(b.width().ceil() as u32, b.height().ceil() as u32).expect("pixmap");
            let base = PointF::new(-b.left, -b.top);
            report(&format!("Giant {kind:?} stage 6, scale {scale}"), || {
                pm.fill(tiny_skia::Color::TRANSPARENT);
                garden::draw(&mut pm.as_mut(), &view, base, scale);
            });
        }

        let mut fonts = Fonts::new();
        let spec = BubbleSpec { text: "Ê... bạn uống nước chưa đó?".to_string(), choices: vec!["Uống rồi!".to_string(), "Lát nữa".to_string()], speaker: CharacterId::Giot, style: BubbleStyle::Speech };
        let layout = bubble::layout(&spec, &mut fonts, scale);
        let anchor = PointF::new(600.0 * scale, 700.0 * scale);
        let speaker = RectF::new(anchor.x - 45.0 * scale, anchor.y, anchor.x + 45.0 * scale, anchor.y + 120.0 * scale);
        let place = bubble::place(layout.size, anchor, speaker, RectF::new(0.0, 0.0, 1600.0 * scale, 1000.0 * scale), scale);
        let mut pm = Pixmap::new(place.rect.width() as u32, place.rect.height() as u32).expect("pixmap");
        report(&format!("Bubble with buttons, scale {scale}"), || {
            pm.fill(tiny_skia::Color::TRANSPARENT);
            draw_bubble(&mut pm, &spec, &layout, &place, &mut fonts);
        });
    }
}

fn draw_bubble(pm: &mut Pixmap, spec: &BubbleSpec, layout: &bubble::BubbleLayout, place: &bubble::Placement, fonts: &mut Fonts) {
    bubble::draw(&mut pm.as_mut(), spec, layout, place, layout.chars, None, 1.0, fonts);
}
