//! The docked handle (docs/arch/architecture.md § Panel): one tiny static window at the right edge of the primary work area, drawn once and again on hover or a display change, with no timer of its own.

use crate::geom::RectI;
use crate::log;
use crate::overlay::LayerWindow;
use crate::panel;
use tiny_skia::PixmapMut;

#[derive(Default)]
pub(super) struct Handle {
    window: Option<LayerWindow>,
    hover: bool,
    /// What the window shows now: its rect and whether it is drawn highlighted.
    shown: Option<(RectI, bool)>,
}

impl Handle {
    /// Shows the handle at `wanted` (rect and monitor scale) or hides it; repaints only when the rect or the hover look changed.
    pub fn sync(&mut self, wanted: Option<(RectI, f32)>) {
        let Some((rect, scale)) = wanted else {
            if self.shown.take().is_some() {
                if let Some(window) = self.window.as_mut() {
                    window.hide();
                }
            }
            return;
        };
        if self.shown == Some((rect, self.hover)) {
            return;
        }
        if self.window.is_none() {
            match LayerWindow::create_handle() {
                Ok(window) => self.window = Some(window),
                Err(e) => return log::error(&e),
            }
        }
        let (w, h) = (rect.width().max(1) as u32, rect.height().max(1) as u32);
        let mut rgba = vec![0u8; w as usize * h as usize * 4];
        if let Some(mut pm) = PixmapMut::from_bytes(&mut rgba, w, h) {
            panel::draw_handle(&mut pm, scale, self.hover);
        }
        let Some(window) = self.window.as_mut() else { return };
        match window.present(rect, &rgba) {
            Ok(was_hidden) => {
                if was_hidden {
                    window.bring_to_top();
                }
                self.shown = Some((rect, self.hover));
            }
            Err(e) => log::error(&e),
        }
    }

    /// The pointer entered or left it; true when the look must change.
    pub fn set_hover(&mut self, hover: bool) -> bool {
        std::mem::replace(&mut self.hover, hover) != hover
    }

    /// `[ui] handle` turned off: the window goes away.
    pub fn drop_window(&mut self) {
        self.window = None;
        self.shown = None;
        self.hover = false;
    }
}
