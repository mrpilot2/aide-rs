//! Where a dragged Tool Window would land.

use super::{Anchor, Place, Split, ToolWindowAppearance, layout::Rect};

/// The share of the area, at each edge, that accepts drops: one quarter.
const BAND_DIVISOR: i32 = 4;

/// The place under the point (`x`, `y`) of an area; `None` in its middle and
/// at its top.
pub fn place_at(
    (width, height): (i32, i32),
    (x, y): (i32, i32),
    appearance: &ToolWindowAppearance,
) -> Option<Place> {
    let (band_width, band_height) = (width / BAND_DIVISOR, height / BAND_DIVISOR);
    if band_width <= 0 || band_height <= 0 {
        return None;
    }
    // How far the point is into each band: 0 at the edge, 1 at the far side.
    let depths = [
        (Anchor::Left, f64::from(x) / f64::from(band_width)),
        (Anchor::Right, f64::from(width - x) / f64::from(band_width)),
        (
            Anchor::Bottom,
            f64::from(height - y) / f64::from(band_height),
        ),
    ];
    let (anchor, depth) = depths
        .into_iter()
        .filter(|(_, depth)| *depth < 1.0)
        .reduce(|nearest, next| if next.1 < nearest.1 { next } else { nearest })?;
    let first_half = if appearance.side_by_side(anchor) {
        depth < 0.5
    } else if anchor == Anchor::Bottom {
        x < width / 2
    } else {
        y < height / 2
    };
    Some(Place::new(
        anchor,
        if first_half {
            Split::Primary
        } else {
            Split::Secondary
        },
    ))
}

/// The part of the area to highlight for a drop at `place`.
pub fn highlight(
    (width, height): (i32, i32),
    place: Place,
    appearance: &ToolWindowAppearance,
) -> Rect {
    let primary = place.split == Split::Primary;
    let (band_width, band_height) = (width / BAND_DIVISOR, height / BAND_DIVISOR);
    let (half_width, half_height) = (width / 2, height / 2);
    if place.anchor == Anchor::Bottom {
        let x = if primary { 0 } else { half_width };
        let w = if primary {
            half_width
        } else {
            width - half_width
        };
        return Rect::new(x, height - band_height, w, band_height);
    }
    let band_x = if place.anchor == Anchor::Left {
        0
    } else {
        width - band_width
    };
    if appearance.side_by_side(place.anchor) {
        let half = band_width / 2;
        let at_start = primary == (place.anchor == Anchor::Left);
        return if at_start {
            Rect::new(band_x, 0, half, height)
        } else {
            Rect::new(band_x + half, 0, band_width - half, height)
        };
    }
    let y = if primary { 0 } else { half_height };
    let h = if primary {
        half_height
    } else {
        height - half_height
    };
    Rect::new(band_x, y, band_width, h)
}
