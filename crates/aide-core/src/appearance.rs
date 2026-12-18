//! Themes, fonts and the colors derived from them.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{id::HierarchicalId, notifications::NotificationType, settings::Settings};

pub const SYSTEM_THEME: &str = "System";
pub const LIGHT_THEME: &str = "Light";
pub const DARK_THEME: &str = "Dark";
/// Icons drawn dark, for light themes.
pub const DARK_ICONS: &str = "aide-dark";
/// Icons drawn light, for dark themes.
pub const LIGHT_ICONS: &str = "aide-light";

pub const MIN_FONT_SIZE: u32 = 6;
pub const MAX_FONT_SIZE: u32 = 32;
const DEFAULT_FONT_SIZE: u32 = 10;
/// The relative luminance above which a window color counts as light.
const LIGHT_LUMINANCE: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color(pub u8, pub u8, pub u8);

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

impl Color {
    const fn gray(value: u8) -> Self {
        Self(value, value, value)
    }

    fn luminance(self) -> f64 {
        (0.2126 * f64::from(self.0) + 0.7152 * f64::from(self.1) + 0.0722 * f64::from(self.2))
            / 255.0
    }

    /// This color moved by `percent` towards `other`.
    fn towards(self, other: Self, percent: u16) -> Self {
        let mix =
            |a: u8, b: u8| ((u16::from(a) * (100 - percent) + u16::from(b) * percent) / 100) as u8;
        Self(
            mix(self.0, other.0),
            mix(self.1, other.1),
            mix(self.2, other.2),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorScheme {
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub window: Color,
    pub window_text: Color,
    pub base: Color,
    pub alternate_base: Color,
    pub text: Color,
    pub tooltip_base: Color,
    pub tooltip_text: Color,
    pub button: Color,
    pub button_text: Color,
    pub link: Color,
    pub highlight: Color,
    pub highlighted_text: Color,
    pub disabled_text: Color,
}

impl Palette {
    pub const fn light() -> Self {
        Self {
            window: Color::gray(240),
            window_text: Color::gray(0),
            base: Color::gray(255),
            alternate_base: Color(233, 231, 227),
            text: Color::gray(0),
            tooltip_base: Color(255, 255, 220),
            tooltip_text: Color::gray(0),
            button: Color::gray(240),
            button_text: Color::gray(0),
            link: Color(0, 0, 255),
            highlight: Color(48, 140, 198),
            highlighted_text: Color::gray(255),
            disabled_text: Color::gray(120),
        }
    }

    pub const fn dark() -> Self {
        Self {
            window: Color::gray(53),
            window_text: Color::gray(255),
            base: Color::gray(25),
            alternate_base: Color::gray(53),
            text: Color::gray(255),
            tooltip_base: Color::gray(53),
            tooltip_text: Color::gray(255),
            button: Color::gray(53),
            button_text: Color::gray(255),
            link: Color(42, 130, 218),
            highlight: Color(42, 130, 218),
            highlighted_text: Color::gray(0),
            disabled_text: Color::gray(127),
        }
    }

    pub fn scheme(&self) -> ColorScheme {
        if self.window.luminance() > LIGHT_LUMINANCE {
            ColorScheme::Light
        } else {
            ColorScheme::Dark
        }
    }

    /// The palette as CSS custom properties.
    pub fn css_variables(&self) -> Vec<(&'static str, String)> {
        vec![
            ("--aide-window", self.window.to_string()),
            ("--aide-window-text", self.window_text.to_string()),
            ("--aide-base", self.base.to_string()),
            ("--aide-alternate-base", self.alternate_base.to_string()),
            ("--aide-text", self.text.to_string()),
            ("--aide-tooltip-base", self.tooltip_base.to_string()),
            ("--aide-tooltip-text", self.tooltip_text.to_string()),
            ("--aide-button", self.button.to_string()),
            ("--aide-button-text", self.button_text.to_string()),
            ("--aide-link", self.link.to_string()),
            ("--aide-highlight", self.highlight.to_string()),
            ("--aide-highlighted-text", self.highlighted_text.to_string()),
            ("--aide-disabled-text", self.disabled_text.to_string()),
            (
                "--aide-border",
                self.window.towards(self.window_text, 25).to_string(),
            ),
            // Balloons and hints stand out from the window behind them.
            (
                "--aide-raised",
                self.window.towards(self.window_text, 12).to_string(),
            ),
        ]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub name: String,
    /// `None` follows the light or dark setting of the operating system.
    pub palette: Option<Palette>,
    /// The icon theme; `None` picks aIDE's icons that suit the palette.
    pub icon_theme: Option<String>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ThemeError {
    #[error("there already is a theme \"{0}\"")]
    Duplicate(String),
    #[error("there is no theme \"{0}\"")]
    Unknown(String),
}

/// What the user chose on the Appearance page.
#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub theme: String,
    /// Empty for the font of the operating system.
    pub font_family: String,
    pub font_size: u32,
}

fn theme_key() -> HierarchicalId {
    ["Appearance", "Theme"].into()
}
fn font_family_key() -> HierarchicalId {
    ["Appearance", "Font", "Family"].into()
}
fn font_size_key() -> HierarchicalId {
    ["Appearance", "Font", "Size"].into()
}

/// The registered themes and the appearance in effect.
#[derive(Clone, Debug)]
pub struct AppearanceManager {
    themes: Vec<Theme>,
    current: Appearance,
    /// The stored theme, until a theme of that name is registered.
    wanted_theme: Option<String>,
    os_scheme: ColorScheme,
}

impl AppearanceManager {
    pub fn new(settings: &dyn Settings, os_scheme: ColorScheme) -> Self {
        let theme = |name: &str, palette| Theme {
            name: name.into(),
            palette,
            icon_theme: None,
        };
        let mut manager = Self {
            themes: vec![
                theme(SYSTEM_THEME, None),
                theme(LIGHT_THEME, Some(Palette::light())),
                theme(DARK_THEME, Some(Palette::dark())),
            ],
            current: Appearance {
                theme: SYSTEM_THEME.into(),
                font_family: settings.get(&font_family_key()).unwrap_or_default(),
                font_size: settings
                    .get::<u32>(&font_size_key())
                    .unwrap_or(DEFAULT_FONT_SIZE)
                    .clamp(MIN_FONT_SIZE, MAX_FONT_SIZE),
            },
            wanted_theme: settings.get(&theme_key()),
            os_scheme,
        };
        manager.adopt_wanted_theme();
        manager
    }

    /// Adds a theme, and switches to it if it is the one the user had chosen.
    pub fn register_theme(&mut self, theme: Theme) -> Result<(), ThemeError> {
        if self.theme(&theme.name).is_some() {
            return Err(ThemeError::Duplicate(theme.name));
        }
        self.themes.push(theme);
        self.adopt_wanted_theme();
        Ok(())
    }

    fn adopt_wanted_theme(&mut self) {
        if let Some(wanted) = self
            .wanted_theme
            .take_if(|name| self.themes.iter().any(|t| t.name == *name))
        {
            self.current.theme = wanted;
        }
    }

    fn theme(&self, name: &str) -> Option<&Theme> {
        self.themes.iter().find(|theme| theme.name == name)
    }

    pub fn theme_names(&self) -> Vec<String> {
        self.themes.iter().map(|theme| theme.name.clone()).collect()
    }

    pub fn current(&self) -> &Appearance {
        &self.current
    }

    /// Switches to `appearance` and stores it.
    pub fn apply(
        &mut self,
        mut appearance: Appearance,
        settings: &mut dyn Settings,
    ) -> Result<(), ThemeError> {
        if self.theme(&appearance.theme).is_none() {
            return Err(ThemeError::Unknown(appearance.theme));
        }
        appearance.font_size = appearance.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        settings.set(&theme_key(), &appearance.theme);
        settings.set(&font_family_key(), &appearance.font_family);
        settings.set(&font_size_key(), &appearance.font_size);
        self.wanted_theme = None;
        self.current = appearance;
        Ok(())
    }

    /// The operating system switched between light and dark.
    pub fn set_os_scheme(&mut self, scheme: ColorScheme) {
        self.os_scheme = scheme;
    }

    pub fn palette(&self) -> Palette {
        self.theme(&self.current.theme)
            .and_then(|theme| theme.palette.clone())
            .unwrap_or_else(|| match self.os_scheme {
                ColorScheme::Light => Palette::light(),
                ColorScheme::Dark => Palette::dark(),
            })
    }

    pub fn color_scheme(&self) -> ColorScheme {
        self.palette().scheme()
    }

    /// The icon themes to look an icon up in, best first.
    pub fn icon_themes(&self) -> Vec<String> {
        let built_in = match self.color_scheme() {
            ColorScheme::Light => DARK_ICONS,
            ColorScheme::Dark => LIGHT_ICONS,
        };
        self.theme(&self.current.theme)
            .and_then(|theme| theme.icon_theme.clone())
            .into_iter()
            .chain([built_in.to_owned()])
            .collect()
    }
}

/// The color that marks notifications of a type.
pub const fn severity_color(kind: NotificationType, scheme: ColorScheme) -> Color {
    match (scheme, kind) {
        (ColorScheme::Light, NotificationType::Information) => Color(0x35, 0x74, 0xf0),
        (ColorScheme::Light, NotificationType::Success) => Color(0x36, 0x96, 0x50),
        (ColorScheme::Light, NotificationType::Warning) => Color(0xb8, 0x84, 0x00),
        (ColorScheme::Light, NotificationType::Error) => Color(0xdb, 0x58, 0x60),
        (ColorScheme::Dark, NotificationType::Information) => Color(0x54, 0x8a, 0xf7),
        (ColorScheme::Dark, NotificationType::Success) => Color(0x5f, 0xad, 0x65),
        (ColorScheme::Dark, NotificationType::Warning) => Color(0xcb, 0xa6, 0x4d),
        (ColorScheme::Dark, NotificationType::Error) => Color(0xe0, 0x70, 0x7a),
    }
}

/// The background of banners of a type.
pub const fn banner_color(kind: NotificationType, scheme: ColorScheme) -> Color {
    match (scheme, kind) {
        (ColorScheme::Light, NotificationType::Information) => Color(227, 242, 253),
        (ColorScheme::Light, NotificationType::Success) => Color(232, 245, 233),
        (ColorScheme::Light, NotificationType::Warning) => Color(255, 243, 224),
        (ColorScheme::Light, NotificationType::Error) => Color(255, 235, 238),
        (ColorScheme::Dark, NotificationType::Information) => Color(0x26, 0x31, 0x41),
        (ColorScheme::Dark, NotificationType::Success) => Color(0x25, 0x33, 0x27),
        (ColorScheme::Dark, NotificationType::Warning) => Color(0x3a, 0x33, 0x20),
        (ColorScheme::Dark, NotificationType::Error) => Color(0x3a, 0x26, 0x26),
    }
}
