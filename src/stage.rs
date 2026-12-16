//! How drawn layers reach the screen: one surface per `LayerId`, reused pixel buffers, show/hide per frame, the z-order re-stack and the full release (§ Frame contract steps 3 and 5, § Layer lifecycle & memory release). What a layer shows and its rect come from `World` (`show/actor.rs` sizes and draws the actors).
//! Generic over `LayerHost` so it stays free of Win32; the shell's host wraps `overlay::LayerWindow` and `win::trim_working_set`.

use crate::frame::{LayerId, LayerSpec};
use crate::geom::RectI;
use crate::render::text::Fonts;
use tiny_skia::PixmapMut;

const LAYERS: usize = LayerId::ALL.len();

/// One on-screen window for a layer (the shell's is `overlay::LayerWindow`).
pub trait LayerSurface {
    /// Shows `rgba` (premultiplied, exactly `rect`-sized rows) at `rect`; true when the surface was hidden before.
    fn present(&mut self, rect: RectI, rgba: &[u8]) -> Result<bool, String>;
    fn hide(&mut self);
    /// Topmost of the topmost band (called bottom layer first).
    fn bring_to_top(&mut self);
    /// Gives the surface the keyboard focus; only the panel's does anything.
    fn take_focus(&mut self) {}
}

/// Creates layer surfaces and gives memory back once everything is gone.
pub trait LayerHost {
    type Surface: LayerSurface;
    fn create(&mut self, id: LayerId) -> Result<Self::Surface, String>;
    /// The shell's is `win::trim_working_set`.
    fn trim_memory(&mut self);
}

struct Slot<S> {
    surface: Option<S>,
    /// Premultiplied RGBA, grow-only while shown, freed when hidden.
    rgba: Vec<u8>,
    shown: bool,
    /// Creation failed: not retried until `release_all`, so a broken layer is reported once instead of every frame.
    failed: bool,
    /// Hash of the rect and pixels last presented; an identical frame skips the (costly) present.
    presented: Option<u64>,
}

impl<S: LayerSurface> Slot<S> {
    fn empty() -> Slot<S> {
        Slot { surface: None, rgba: Vec::new(), shown: false, failed: false, presented: None }
    }

    /// Draws and presents; `Ok(true)` when the surface was hidden before.
    fn show<H>(&mut self, host: &mut H, id: LayerId, rect: RectI, draw: &mut impl FnMut(LayerId, &mut PixmapMut<'_>)) -> Result<bool, String>
    where
        H: LayerHost<Surface = S>,
    {
        if self.failed {
            return Ok(false);
        }
        if self.surface.is_none() {
            match host.create(id) {
                Ok(surface) => self.surface = Some(surface),
                Err(e) => {
                    self.failed = true;
                    return Err(e);
                }
            }
        }
        let Some(surface) = self.surface.as_mut() else { return Ok(false) };
        let (w, h) = (rect.width() as u32, rect.height() as u32);
        self.rgba.clear();
        self.rgba.resize(w as usize * h as usize * 4, 0);
        let Some(mut pm) = PixmapMut::from_bytes(&mut self.rgba, w, h) else {
            return Err(format!("{id:?} layer has no pixmap for {w}x{h}"));
        };
        draw(id, &mut pm);
        let hash = frame_hash(rect, &self.rgba);
        if self.shown && self.presented == Some(hash) {
            return Ok(false);
        }
        let was_hidden = surface.present(rect, &self.rgba)?;
        self.shown = true;
        self.presented = Some(hash);
        Ok(was_hidden)
    }

    fn hide(&mut self) {
        if self.shown {
            if let Some(surface) = &mut self.surface {
                surface.hide();
            }
            self.shown = false;
        }
        self.presented = None;
        self.rgba = Vec::new();
    }
}

/// 64-bit hash of a layer's rect and RGBA bytes: equal frames are skipped, so a collision (about 2^-64 per change) would only hold one frame back.
fn frame_hash(rect: RectI, rgba: &[u8]) -> u64 {
    fn mix(h: u64, word: u64) -> u64 {
        let h = (h ^ word).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^ (h >> 32)
    }
    let mut h = [rect.left, rect.top, rect.right, rect.bottom].into_iter().fold(0xCBF2_9CE4_8422_2325, |h, v| mix(h, v as u64));
    let mut words = rgba.chunks_exact(8);
    for word in words.by_ref() {
        h = mix(h, u64::from_le_bytes([word[0], word[1], word[2], word[3], word[4], word[5], word[6], word[7]]));
    }
    words.remainder().iter().fold(h, |h, b| mix(h, u64::from(*b)))
}

/// The windows and pixel buffers behind the layers, indexed by `LayerId::z()`.
pub struct LayerStack<S> {
    slots: Vec<Slot<S>>,
}

impl<S: LayerSurface> Default for LayerStack<S> {
    fn default() -> Self {
        LayerStack::new()
    }
}

impl<S: LayerSurface> LayerStack<S> {
    pub fn new() -> Self {
        LayerStack { slots: LayerId::ALL.iter().map(|_| Slot::empty()).collect() }
    }

    /// § Frame contract step 3 (the last spec per layer wins); a failing layer is skipped and its error returned.
    pub fn present<H>(&mut self, host: &mut H, specs: &[LayerSpec], mut draw: impl FnMut(LayerId, &mut PixmapMut<'_>)) -> Vec<String>
    where
        H: LayerHost<Surface = S>,
    {
        let mut wanted: [Option<RectI>; LAYERS] = [None; LAYERS];
        for spec in specs {
            wanted[spec.id.z()] = (spec.visible && spec.rect.width() > 0 && spec.rect.height() > 0).then_some(spec.rect);
        }
        let mut errors = Vec::new();
        let mut appeared = false;
        for ((slot, id), want) in self.slots.iter_mut().zip(LayerId::ALL).zip(wanted) {
            let Some(rect) = want else {
                slot.hide();
                continue;
            };
            match slot.show(host, id, rect, &mut draw) {
                Ok(was_hidden) => appeared |= was_hidden,
                Err(e) => {
                    errors.push(e);
                    slot.hide();
                }
            }
        }
        if appeared {
            for slot in self.slots.iter_mut().filter(|s| s.shown) {
                if let Some(surface) = &mut slot.surface {
                    surface.bring_to_top();
                }
            }
        }
        errors
    }

    /// Hands the keyboard focus to a shown layer's surface; false when it is not on screen.
    pub fn focus(&mut self, id: LayerId) -> bool {
        let slot = &mut self.slots[id.z()];
        match slot.surface.as_mut().filter(|_| slot.shown) {
            Some(surface) => {
                surface.take_focus();
                true
            }
            None => false,
        }
    }

    /// True while any surface exists (shown or hidden).
    pub fn has_surfaces(&self) -> bool {
        self.slots.iter().any(|s| s.surface.is_some())
    }

    /// Everything hidden (§ Layer lifecycle): destroys every surface, drops every buffer and the fonts, trims memory.
    pub fn release_all<H>(&mut self, host: &mut H, fonts: &mut Fonts)
    where
        H: LayerHost<Surface = S>,
    {
        for slot in &mut self.slots {
            *slot = Slot::empty();
        }
        fonts.release();
        host.trim_memory();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Clone, Debug, PartialEq)]
    enum Call {
        Create(LayerId),
        Present(LayerId, RectI, usize),
        Hide(LayerId),
        Top(LayerId),
        Drop(LayerId),
        Trim,
    }

    type Log = Rc<RefCell<Vec<Call>>>;

    struct FakeSurface {
        id: LayerId,
        shown: bool,
        log: Log,
    }

    impl LayerSurface for FakeSurface {
        fn present(&mut self, rect: RectI, rgba: &[u8]) -> Result<bool, String> {
            self.log.borrow_mut().push(Call::Present(self.id, rect, rgba.len()));
            Ok(!std::mem::replace(&mut self.shown, true))
        }
        fn hide(&mut self) {
            self.shown = false;
            self.log.borrow_mut().push(Call::Hide(self.id));
        }
        fn bring_to_top(&mut self) {
            self.log.borrow_mut().push(Call::Top(self.id));
        }
    }

    impl Drop for FakeSurface {
        fn drop(&mut self) {
            self.log.borrow_mut().push(Call::Drop(self.id));
        }
    }

    struct FakeHost {
        log: Log,
        refuse: Option<LayerId>,
    }

    impl LayerHost for FakeHost {
        type Surface = FakeSurface;
        fn create(&mut self, id: LayerId) -> Result<FakeSurface, String> {
            self.log.borrow_mut().push(Call::Create(id));
            if self.refuse == Some(id) {
                return Err(format!("no window for {id:?}"));
            }
            Ok(FakeSurface { id, shown: false, log: self.log.clone() })
        }
        fn trim_memory(&mut self) {
            self.log.borrow_mut().push(Call::Trim);
        }
    }

    fn host() -> FakeHost {
        FakeHost { log: Rc::default(), refuse: None }
    }

    fn spec(id: LayerId, x: i32, w: i32, h: i32) -> LayerSpec {
        LayerSpec { id, rect: RectI::new(x, 10, x + w, 10 + h), visible: true }
    }

    fn take(host: &FakeHost) -> Vec<Call> {
        std::mem::take(&mut *host.log.borrow_mut())
    }

    #[test]
    fn new_layers_are_created_drawn_presented_and_restacked_bottom_first() {
        let mut host = host();
        let mut stack = LayerStack::new();
        let mut drawn = Vec::new();
        let specs = [spec(LayerId::Bubble, 0, 30, 20), spec(LayerId::Giot, 100, 50, 60)];
        let errors = stack.present(&mut host, &specs, |id, pm| drawn.push((id, pm.width(), pm.height())));
        assert!(errors.is_empty());
        assert_eq!(drawn, vec![(LayerId::Giot, 50, 60), (LayerId::Bubble, 30, 20)]);
        assert_eq!(
            take(&host),
            vec![
                Call::Create(LayerId::Giot),
                Call::Present(LayerId::Giot, specs[1].rect, 50 * 60 * 4),
                Call::Create(LayerId::Bubble),
                Call::Present(LayerId::Bubble, specs[0].rect, 30 * 20 * 4),
                Call::Top(LayerId::Giot),
                Call::Top(LayerId::Bubble),
            ]
        );
        assert!(stack.has_surfaces());
    }

    #[test]
    fn a_layer_missing_from_the_frame_is_hidden_and_no_restack_happens_while_nothing_reappears() {
        let mut host = host();
        let mut stack = LayerStack::new();
        let both = [spec(LayerId::Giot, 0, 10, 10), spec(LayerId::Bubble, 20, 10, 10)];
        stack.present(&mut host, &both, |_, _| {});
        take(&host);

        stack.present(&mut host, &both[..1], |_, _| {});
        assert_eq!(take(&host), vec![Call::Hide(LayerId::Bubble)]);

        let invisible = LayerSpec { visible: false, ..both[1] };
        stack.present(&mut host, &[both[0], invisible], |_, _| {});
        assert!(take(&host).is_empty(), "an invisible spec stays hidden");

        stack.present(&mut host, &both, |_, _| {});
        assert_eq!(
            take(&host),
            vec![
                Call::Present(LayerId::Bubble, both[1].rect, 400),
                Call::Top(LayerId::Giot),
                Call::Top(LayerId::Bubble),
            ],
            "the bubble came back: every visible layer re-stacks bottom first, without a second window"
        );
    }

    #[test]
    fn an_identical_frame_is_not_presented_again_but_any_change_or_reappearance_is() {
        let mut host = host();
        let mut stack = LayerStack::new();
        let paint = |shade: u8| move |_: LayerId, pm: &mut PixmapMut<'_>| pm.fill(tiny_skia::Color::from_rgba8(shade, 0, 0, 255));
        let a = spec(LayerId::Giot, 0, 10, 10);
        stack.present(&mut host, &[a], paint(1));
        assert_eq!(take(&host).len(), 3, "create, present, restack");
        stack.present(&mut host, &[a], paint(1));
        assert!(take(&host).is_empty(), "same rect and pixels: nothing reaches the window");
        stack.present(&mut host, &[a], paint(2));
        assert_eq!(take(&host), vec![Call::Present(LayerId::Giot, a.rect, 400)], "other pixels present");
        let moved = spec(LayerId::Giot, 5, 10, 10);
        stack.present(&mut host, &[moved], paint(2));
        assert_eq!(take(&host), vec![Call::Present(LayerId::Giot, moved.rect, 400)], "a moved rect presents");
        stack.present(&mut host, &[], paint(2));
        take(&host);
        stack.present(&mut host, &[moved], paint(2));
        assert!(take(&host).contains(&Call::Present(LayerId::Giot, moved.rect, 400)), "shown again after a hide");
    }

    #[test]
    fn the_buffer_is_cleared_every_frame_and_the_last_spec_per_layer_wins() {
        let mut host = host();
        let mut stack = LayerStack::new();
        stack.present(&mut host, &[spec(LayerId::Garden, 0, 4, 4)], |_, pm| pm.fill(tiny_skia::Color::WHITE));
        let mut seen_clean = false;
        let late = spec(LayerId::Garden, 0, 3, 2);
        stack.present(&mut host, &[spec(LayerId::Garden, 0, 4, 4), late], |_, pm| {
            seen_clean = pm.data_mut().iter().all(|b| *b == 0) && (pm.width(), pm.height()) == (3, 2);
        });
        assert!(seen_clean);
        assert!(take(&host).contains(&Call::Present(LayerId::Garden, late.rect, 3 * 2 * 4)));
    }

    #[test]
    fn empty_rects_are_hidden_and_a_refused_window_is_reported_once() {
        let mut host = FakeHost { refuse: Some(LayerId::Postcard), ..host() };
        let mut stack = LayerStack::new();
        let frame = [spec(LayerId::Giot, 0, 0, 10), spec(LayerId::Postcard, 0, 10, 10)];
        let first = stack.present(&mut host, &frame, |_, _| {});
        assert_eq!(first.len(), 1);
        assert_eq!(take(&host), vec![Call::Create(LayerId::Postcard)]);
        assert!(stack.present(&mut host, &frame, |_, _| {}).is_empty());
        assert!(take(&host).is_empty(), "no retry, no log spam");

        stack.release_all(&mut host, &mut Fonts::new());
        assert_eq!(take(&host), vec![Call::Trim]);
        assert_eq!(stack.present(&mut host, &frame, |_, _| {}).len(), 1, "a fresh show retries");
    }

    #[test]
    fn release_all_destroys_every_surface_frees_fonts_and_trims() {
        let mut host = host();
        let mut stack = LayerStack::new();
        stack.present(&mut host, &[spec(LayerId::Cast, 0, 8, 8), spec(LayerId::Giot, 9, 8, 8)], |_, _| {});
        stack.present(&mut host, &[spec(LayerId::Giot, 9, 8, 8)], |_, _| {});
        take(&host);
        let mut fonts = Fonts::new();
        fonts.measure(crate::render::text::Face::Ui, 12.0, "a");
        stack.release_all(&mut host, &mut fonts);
        assert_eq!(take(&host), vec![Call::Drop(LayerId::Cast), Call::Drop(LayerId::Giot), Call::Trim]);
        assert!(!stack.has_surfaces());
        assert!(!fonts.is_loaded());
    }
}
