//! The user's choices about the look of all Tool Windows.

use crate::{id::HierarchicalId, settings::Settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolWindowAppearance {
    pub show_bars: bool,
    pub show_names: bool,
    /// Both halves of the left anchor next to each other, each full height.
    pub side_by_side_left: bool,
    pub side_by_side_right: bool,
    /// The bottom anchor between the sides instead of below them.
    pub widescreen: bool,
    /// Every Tool Window has its own size, instead of one size per place.
    pub size_per_tool_window: bool,
}

impl Default for ToolWindowAppearance {
    fn default() -> Self {
        Self {
            show_bars: true,
            show_names: false,
            side_by_side_left: false,
            side_by_side_right: false,
            widescreen: false,
            size_per_tool_window: true,
        }
    }
}

fn key(option: &str) -> HierarchicalId {
    ["Appearance", "ToolWindows", option].into()
}

impl ToolWindowAppearance {
    fn options(&mut self) -> [(&'static str, &mut bool); 6] {
        [
            ("ShowBars", &mut self.show_bars),
            ("ShowNames", &mut self.show_names),
            ("SideBySideLeft", &mut self.side_by_side_left),
            ("SideBySideRight", &mut self.side_by_side_right),
            ("Widescreen", &mut self.widescreen),
            ("RememberSizePerToolWindow", &mut self.size_per_tool_window),
        ]
    }

    pub fn load(settings: &dyn Settings) -> Self {
        let mut appearance = Self::default();
        for (name, option) in appearance.options() {
            *option = settings.get(&key(name)).unwrap_or(*option);
        }
        appearance
    }

    pub fn store(mut self, settings: &mut dyn Settings) {
        for (name, option) in self.options() {
            settings.set(&key(name), option);
        }
    }

    pub const fn side_by_side(&self, anchor: super::Anchor) -> bool {
        match anchor {
            super::Anchor::Left => self.side_by_side_left,
            super::Anchor::Right => self.side_by_side_right,
            super::Anchor::Bottom => false,
        }
    }
}
