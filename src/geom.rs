//! Screen geometry in physical pixels (f32 for simulation, i32 for window placement).

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointF {
    pub x: f32,
    pub y: f32,
}

impl PointF {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn offset(self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy)
    }

    pub fn dist(self, other: PointF) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }

    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

/// Axis-aligned rectangle; `right`/`bottom` are exclusive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectF {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom }
    }

    pub fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self::new(x, y, x + w, y + h)
    }

    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    pub fn center(&self) -> PointF {
        PointF::new((self.left + self.right) * 0.5, (self.top + self.bottom) * 0.5)
    }

    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub fn contains(&self, p: PointF) -> bool {
        p.x >= self.left && p.x < self.right && p.y >= self.top && p.y < self.bottom
    }

    pub fn intersection(&self, o: &RectF) -> Option<RectF> {
        let r = RectF::new(self.left.max(o.left), self.top.max(o.top), self.right.min(o.right), self.bottom.min(o.bottom));
        (!r.is_empty()).then_some(r)
    }

    pub fn intersects(&self, o: &RectF) -> bool {
        self.intersection(o).is_some()
    }

    pub fn union(&self, o: &RectF) -> RectF {
        RectF::new(self.left.min(o.left), self.top.min(o.top), self.right.max(o.right), self.bottom.max(o.bottom))
    }

    pub fn inflate(&self, d: f32) -> RectF {
        RectF::new(self.left - d, self.top - d, self.right + d, self.bottom + d)
    }

    pub fn translate(&self, dx: f32, dy: f32) -> RectF {
        RectF::new(self.left + dx, self.top + dy, self.right + dx, self.bottom + dy)
    }

    /// Moves (never resizes) the rect so it lies inside `bounds` where possible; left/top win when it is larger.
    pub fn shift_inside(&self, bounds: &RectF) -> RectF {
        let dx = if self.right > bounds.right { bounds.right - self.right } else { 0.0 };
        let dy = if self.bottom > bounds.bottom { bounds.bottom - self.bottom } else { 0.0 };
        let r = self.translate(dx, dy);
        let dx = if r.left < bounds.left { bounds.left - r.left } else { 0.0 };
        let dy = if r.top < bounds.top { bounds.top - r.top } else { 0.0 };
        r.translate(dx, dy)
    }

    /// Smallest integer rect containing this one.
    pub fn to_rect_i(&self) -> RectI {
        RectI {
            left: self.left.floor() as i32,
            top: self.top.floor() as i32,
            right: self.right.ceil() as i32,
            bottom: self.bottom.ceil() as i32,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RectI {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn to_rect_f(&self) -> RectF {
        RectF::new(self.left as f32, self.top as f32, self.right as f32, self.bottom as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_inside_keeps_size() {
        let b = RectF::new(0.0, 0.0, 100.0, 100.0);
        let r = RectF::new(90.0, -5.0, 120.0, 10.0).shift_inside(&b);
        assert_eq!(r, RectF::new(70.0, 0.0, 100.0, 15.0));
    }

    #[test]
    fn intersection_of_disjoint_is_none() {
        let a = RectF::new(0.0, 0.0, 10.0, 10.0);
        assert!(a.intersection(&RectF::new(10.0, 0.0, 20.0, 10.0)).is_none());
    }
}
