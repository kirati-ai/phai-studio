//! A form's colours ([`crate::Live::theme`]): Phai's own emerald glass, a light one and a dark one,
//! so a program lets the person choose, as a web browser does (the owner, 2026-12-04: "มีให้เลือก
//! theme ได้"; Phai Browser starts light: "default theme เป็นสีสว่าง สีเขียวดำ มันมืดไป").

use crate::{rgba, Rgb};

/// The colours a form is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Its name in a settings file: `light`, `dark`, `phai`.
    pub name: &'static str,
    /// Its name for people.
    pub thai: &'static str,
    /// Words.
    pub text: Rgb,
    /// Words that matter less.
    pub dim: Rgb,
    /// The light that marks: a caret, the tab shown's icon, a text box with the keyboard.
    pub accent: Rgb,
    /// Behind a row of tabs (a panel of class `frame`).
    pub frame: Rgb,
    /// The tab shown and the bar under it (a panel of class `bar`).
    pub bar: Rgb,
    /// The window's own background.
    pub window: Rgb,
    /// What lights up under the pointer, and how strongly (percent of the emerald glass's own).
    pub hover: Rgb,
    pub hover_k: u32,
    /// Inside a text box, how opaque, and its rim.
    pub field: Rgb,
    pub field_a: u8,
    pub rim: Rgb,
    /// A menu's paper.
    pub menu: Rgb,
    /// Dark glass behind everything (phai-app's gradient), as Phai OS's own programs have.
    pub glass: bool,
}

impl Theme {
    /// Phai OS's water-drop emerald glass: dark green, light words.
    pub const PHAI: Theme = Theme {
        name: "phai",
        thai: "มรกต",
        text: crate::TEXT,
        dim: crate::DIM,
        accent: crate::EMERALD,
        frame: crate::tabs::FRAME,
        bar: crate::tabs::BAR,
        window: (14, 34, 24),
        hover: (150, 255, 200),
        hover_k: 100,
        field: (4, 14, 9),
        field_a: 200,
        rim: (150, 255, 200),
        menu: (18, 40, 29),
        glass: true,
    };
    /// Light: white bar and paper, a soft grey-green behind the tabs, dark words, emerald to mark.
    pub const LIGHT: Theme = Theme {
        name: "light",
        thai: "สว่าง",
        text: (31, 41, 36),
        dim: (92, 108, 100),
        accent: (5, 150, 105),
        frame: (223, 232, 227),
        bar: (255, 255, 255),
        window: (255, 255, 255),
        hover: (20, 60, 40),
        hover_k: 45,
        field: (240, 245, 242),
        field_a: 255,
        rim: (40, 90, 65),
        menu: (255, 255, 255),
        glass: false,
    };
    /// Dark grey, for the night: not green.
    pub const DARK: Theme = Theme {
        name: "dark",
        thai: "มืด",
        text: (232, 234, 237),
        dim: (165, 170, 176),
        accent: (52, 211, 153),
        frame: (30, 31, 34),
        bar: (53, 54, 58),
        window: (53, 54, 58),
        hover: (255, 255, 255),
        hover_k: 70,
        field: (32, 33, 36),
        field_a: 255,
        rim: (200, 205, 210),
        menu: (45, 46, 50),
        glass: false,
    };
    /// Every theme, in the order a person is offered them.
    pub const ALL: [Theme; 3] = [Theme::LIGHT, Theme::DARK, Theme::PHAI];

    /// The theme named `name` (a settings file's word).
    pub fn named(name: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.name == name.trim())
    }

    /// The light under the pointer at strength `a` (the emerald glass's alpha; scaled for the theme).
    pub fn lit(&self, a: u8) -> u32 {
        let a = (a as u32 * self.hover_k / 100).min(255) as u8;
        rgba(self.hover.0, self.hover.1, self.hover.2, a)
    }

    /// One of its colours, opaque.
    pub fn solid(c: Rgb) -> u32 {
        rgba(c.0, c.1, c.2, 255)
    }
}

impl Default for Theme {
    /// Phai's own glass: what every form had before themes.
    fn default() -> Theme {
        Theme::PHAI
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_are_found_by_name_and_light_is_light() {
        assert_eq!(Theme::named("light"), Some(Theme::LIGHT));
        assert_eq!(Theme::named(" phai\n"), Some(Theme::PHAI));
        assert_eq!(Theme::named("blue"), None);
        let lum = |c: Rgb| c.0 as u32 + c.1 as u32 + c.2 as u32;
        let l = Theme::LIGHT;
        assert!(lum(l.bar) > 600 && lum(l.text) < 200, "light paper, dark words");
        assert!(lum(Theme::DARK.bar) < 200 && lum(Theme::DARK.text) > 600, "dark paper, light words");
        assert_eq!(Theme::default(), Theme::PHAI, "forms without a theme look as before");
        assert!(l.lit(100) >> 24 < 100, "the light theme's hover is gentler");
    }
}
