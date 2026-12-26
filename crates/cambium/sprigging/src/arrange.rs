#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// From the side where lines begin.
    pub x: f32,
    pub y: f32,
    pub z: i32,
}

impl Placement {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y, z: 0 }
    }

    pub fn with_z(mut self, z: i32) -> Self {
        self.z = z;
        self
    }

    pub fn style(&self) -> String {
        format!(
            "position: absolute; inset-inline-start: {}px; top: {}px; z-index: {};",
            self.x, self.y, self.z
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualWindow {
    pub total_rows: usize,
    pub row_height: f32,
    pub viewport_height: f32,
    pub scroll: f32,
    pub overscan: usize,
}

impl VirtualWindow {
    pub fn range(&self) -> std::ops::Range<usize> {
        if self.total_rows == 0 || self.row_height <= 0.0 {
            return 0..0;
        }
        let first = (self.scroll / self.row_height).floor().max(0.0) as usize;
        let visible = (self.viewport_height / self.row_height).ceil() as usize + 1;
        let start = first.saturating_sub(self.overscan);
        let end = (first + visible + self.overscan).min(self.total_rows);
        start..end
    }

    pub fn total_height(&self) -> f32 {
        self.total_rows as f32 * self.row_height
    }

    pub fn row_placement(&self, i: usize) -> Placement {
        Placement::new(0.0, i as f32 * self.row_height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_materializes_a_slice_not_the_collection() {
        let vw = VirtualWindow {
            total_rows: 10_000,
            row_height: 24.0,
            viewport_height: 300.0,
            scroll: 4800.0,
            overscan: 3,
        };
        let r = vw.range();
        assert_eq!(r.start, 197, "first visible 200 minus overscan");
        assert_eq!(r.end, 217, "200 + ceil(300/24)+1 = 214 plus overscan");
        assert!(r.len() < 30, "a sliver of 10k rows");
        assert_eq!(vw.total_height(), 240_000.0);
        assert_eq!(vw.row_placement(200).y, 4800.0);
    }

    #[test]
    fn window_clamps_at_the_edges() {
        let vw = VirtualWindow {
            total_rows: 10,
            row_height: 24.0,
            viewport_height: 300.0,
            scroll: 0.0,
            overscan: 5,
        };
        assert_eq!(vw.range(), 0..10, "clamped to the collection");
        let empty = VirtualWindow {
            total_rows: 0,
            ..vw
        };
        assert_eq!(empty.range(), 0..0);
    }

    #[test]
    fn placement_style_realizes_position_and_z() {
        let s = Placement::new(12.0, 34.0).with_z(7).style();
        assert!(s.contains("inset-inline-start: 12px"));
        assert!(s.contains("top: 34px") && s.contains("z-index: 7"));
    }
}
