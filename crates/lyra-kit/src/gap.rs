//! Gap borders (catalog-next.html, "Construction: gap borders"): nobody
//! draws lines. A *frame* is painted in the line colour (the ground); its
//! children are borderless *surfaces* laid out with a gap, and the ground
//! showing through the gaps is every line: seams, plate edges, tab edges.
//! So lines are always exactly one gap wide and can't double up.
//!
//! The three parts, nothing else:
//! * **frame**: the line colour, one per panel, never nested ([`Frame`]).
//! * **group**: no paint, only lays children out with the same gap
//!   (`flex::row` / `flex::col` / [`tabs`] with that gap).
//! * **surface**: a borderless leaf, filled flat ([`Frame::surface`]).
//!
//! Tabs are a row of surfaces; the chosen one reaches down over the gap below
//! it and becomes one shape with the surface under it. Give a tabbed view a
//! full-width surface right under its tabs (a strip: transport, path…), so
//! the chosen tab always joins one surface.
//!
//! ```ignore
//! let f = gap::Frame::paint(ui.painter(), r, GROUND, 0.0); // the area is the frame
//! let [tabs_r, strip, body] = flex::col(f.inner, [Px(28.0 + gap::GAP), Px(40.0), Grow(1.0)], 0.0);
//! for (i, cell) in gap::tabs(tabs_r, 3, chosen).into_iter().enumerate() { … }
//! ```

use egui::{pos2, Color32, Painter, Rect};

/// The gap: one line, in points.
pub const GAP: f32 = 2.0;

/// The gap between the window's main panels (toolbar, side panels, the two
/// areas): a thicker seam than the gaps inside a panel. Two levels only.
pub const PANEL_GAP: f32 = 6.0;

/// A frame: `outer` painted in the line colour; children go in `inner`.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub outer: Rect,
    pub inner: Rect,
}

impl Frame {
    /// Paint `outer` in `line`, and leave `pad` of it as the frame's own
    /// edge (`GAP`; or 0 when the frame's edges are already seams, like an
    /// area's).
    pub fn paint(p: &Painter, outer: Rect, line: Color32, pad: f32) -> Self {
        p.rect_filled(outer, 0.0, line);
        Self { outer, inner: outer.shrink(pad) }
    }

    /// A borderless surface: a flat fill, nothing else.
    pub fn surface(p: &Painter, r: Rect, fill: Color32) {
        p.rect_filled(r, 0.0, fill);
    }
}

/// `n` equal tab cells across `row`. The row's last `GAP` is the line under
/// the tabs: every cell stops above it, except `chosen`, which runs to the
/// row's bottom and so joins the surface below.
pub fn tabs(row: Rect, n: usize, chosen: usize) -> Vec<Rect> {
    let cells = Rect::from_min_max(row.min, pos2(row.right(), row.bottom() - GAP));
    crate::flex::even_row(cells, n, GAP)
        .into_iter()
        .enumerate()
        .map(|(i, c)| if i == chosen { Rect::from_min_max(c.min, pos2(c.right(), row.bottom())) } else { c })
        .collect()
}

/// The part of a chosen tab to centre its legend in (without the gap it
/// reaches over), so chosen and unchosen legends sit on one line.
pub fn tab_face(cell: Rect, row: Rect) -> Rect {
    Rect::from_min_max(cell.min, pos2(cell.right(), cell.bottom().min(row.bottom() - GAP)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn the_chosen_tab_reaches_over_the_line_the_others_stop_above_it() {
        let row = Rect::from_min_size(pos2(0.0, 0.0), vec2(302.0, 30.0));
        let t = tabs(row, 3, 1);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].bottom(), 28.0);
        assert_eq!(t[2].bottom(), 28.0);
        assert_eq!(t[1].bottom(), 30.0);
        // one gap between neighbours, edge to edge
        assert!((t[1].left() - t[0].right() - GAP).abs() < 1e-4);
        assert!((t[2].right() - 302.0).abs() < 1e-4);
        assert_eq!(tab_face(t[1], row).bottom(), 28.0);
    }
}
