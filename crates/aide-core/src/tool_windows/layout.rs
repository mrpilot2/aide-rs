//! The geometry of the dock: rectangles for the central area, every visible
//! Tool Window and the splitters between them.

use super::{Anchor, Place, Split, ToolWindowManager, ViewMode};

/// The size of a Tool Window nobody gave one.
pub const DEFAULT_SIZE: u32 = 300;
/// The least a Tool Window shrinks to.
pub const MIN_SIZE: i32 = 60;
/// What sizes leave of the central area, as long as the dock is big enough.
const MIN_CENTRAL: i32 = 80;
pub const SPLITTER: i32 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    /// Cuts `size` pixels off an edge: the cut piece and the rest.
    fn cut(self, edge: Anchor, size: i32) -> (Self, Self) {
        let Self { x, y, w, h } = self;
        match edge {
            Anchor::Left => {
                let size = size.clamp(0, w);
                (
                    Self::new(x, y, size, h),
                    Self::new(x + size, y, w - size, h),
                )
            }
            Anchor::Right => {
                let size = size.clamp(0, w);
                (
                    Self::new(x + w - size, y, size, h),
                    Self::new(x, y, w - size, h),
                )
            }
            Anchor::Bottom => {
                let size = size.clamp(0, h);
                (
                    Self::new(x, y + h - size, w, size),
                    Self::new(x, y, w, h - size),
                )
            }
        }
    }
}

/// What dragging a [`Splitter`] changes.
#[derive(Clone, Debug, PartialEq)]
pub enum SplitterTarget {
    /// The size of a Tool Window, which grows away from its anchor.
    Size { id: String, anchor: Anchor },
    /// How an anchor is shared by its two halves; `start` and `length` are the
    /// position and extent of the anchor along the drag.
    Ratio {
        anchor: Anchor,
        start: i32,
        length: i32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Splitter {
    pub rect: Rect,
    /// Whether it is dragged left and right.
    pub horizontal: bool,
    pub target: SplitterTarget,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub id: String,
    /// `None` for floating windows, which are wherever the user puts them, and
    /// for windows hidden behind a maximized one.
    pub rect: Option<Rect>,
    pub mode: ViewMode,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DockLayout {
    /// `None` while a Tool Window is maximized.
    pub central: Option<Rect>,
    pub panels: Vec<Panel>,
    pub splitters: Vec<Splitter>,
}

impl DockLayout {
    pub fn panel(&self, id: &str) -> Option<&Panel> {
        self.panels.iter().find(|panel| panel.id == id)
    }
}

struct Docked<'a> {
    id: &'a str,
    place: Place,
    size: i32,
}

/// Lays out a dock of `width` × `height` pixels.
pub fn compute((width, height): (i32, i32), manager: &ToolWindowManager) -> DockLayout {
    let mut layout = DockLayout::default();
    let area = Rect::new(0, 0, width, height);
    let mut docked = Vec::new();
    for (id, state) in manager.visible() {
        let size = state
            .size
            .unwrap_or(DEFAULT_SIZE)
            .cast_signed()
            .max(MIN_SIZE);
        let rect = match state.view_mode {
            ViewMode::DockPinned => {
                docked.push(Docked {
                    id,
                    place: state.place,
                    size,
                });
                continue;
            }
            ViewMode::DockUnpinned => Some(area.cut(state.place.anchor, size).0),
            ViewMode::Float | ViewMode::Window => None,
        };
        layout.panels.push(Panel {
            id: id.to_owned(),
            rect,
            mode: state.view_mode,
        });
    }
    let mut dock = |id: &str, rect| {
        layout.panels.push(Panel {
            id: id.to_owned(),
            rect,
            mode: ViewMode::DockPinned,
        });
    };

    if let Some(maximized) = manager.maximized() {
        for window in &docked {
            dock(window.id, (window.id == maximized).then_some(area));
        }
        return layout;
    }

    let appearance = manager.appearance();
    let order = if appearance.widescreen {
        [Anchor::Left, Anchor::Right, Anchor::Bottom]
    } else {
        [Anchor::Bottom, Anchor::Left, Anchor::Right]
    };
    let mut rest = area;
    let mut splitters = Vec::new();
    for anchor in order {
        let at = |split| {
            docked
                .iter()
                .find(|window| window.place == Place::new(anchor, split))
        };
        let side_by_side = appearance.side_by_side(anchor);
        let (primary, secondary) = (at(Split::Primary), at(Split::Secondary));
        // Pieces to cut off one after the other, from the edge inwards.
        let cuts: Vec<Vec<&Docked>> = match (primary, secondary) {
            (Some(outer), Some(inner)) if side_by_side => vec![vec![outer], vec![inner]],
            _ => {
                let windows: Vec<_> = primary.into_iter().chain(secondary).collect();
                if windows.is_empty() {
                    Vec::new()
                } else {
                    vec![windows]
                }
            }
        };
        for windows in cuts {
            let available = if anchor == Anchor::Bottom {
                rest.h
            } else {
                rest.w
            } - MIN_CENTRAL
                - SPLITTER;
            let wanted = windows
                .iter()
                .map(|window| window.size)
                .max()
                .unwrap_or_default();
            let (piece, remaining) = rest.cut(anchor, wanted.min(available.max(MIN_SIZE)));
            let (splitter, remaining) = remaining.cut(anchor, SPLITTER);
            rest = remaining;
            splitters.push(Splitter {
                rect: splitter,
                horizontal: anchor != Anchor::Bottom,
                target: SplitterTarget::Size {
                    id: windows[0].id.to_owned(),
                    anchor,
                },
            });
            if let [first, second] = windows[..] {
                let (a, divider, b) = share(piece, anchor, manager.split_ratio(anchor));
                dock(first.id, Some(a));
                dock(second.id, Some(b));
                let bottom = anchor == Anchor::Bottom;
                let (start, length) = if bottom {
                    (piece.x, piece.w)
                } else {
                    (piece.y, piece.h)
                };
                splitters.push(Splitter {
                    rect: divider,
                    horizontal: bottom,
                    target: SplitterTarget::Ratio {
                        anchor,
                        start,
                        length,
                    },
                });
            } else {
                dock(windows[0].id, Some(piece));
            }
        }
    }
    layout.splitters = splitters;
    layout.central = Some(rest);
    layout
}

/// Divides an anchor's piece among its halves: first half, splitter, second.
fn share(piece: Rect, anchor: Anchor, ratio: f64) -> (Rect, Rect, Rect) {
    let Rect { x, y, w, h } = piece;
    let length = if anchor == Anchor::Bottom { w } else { h };
    let splitter = SPLITTER.min(length);
    let first = (f64::from(length - splitter) * ratio).round() as i32;
    let second = length - splitter - first;
    if anchor == Anchor::Bottom {
        (
            Rect::new(x, y, first, h),
            Rect::new(x + first, y, splitter, h),
            Rect::new(x + first + splitter, y, second, h),
        )
    } else {
        (
            Rect::new(x, y, w, first),
            Rect::new(x, y + first, w, splitter),
            Rect::new(x, y + first + splitter, w, second),
        )
    }
}
