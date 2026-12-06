//! The one standard every theme speaks (the owner, 2026-12-06: "อิสระของคนสร้างงาน สร้างโปรแกรม มันต้องเป็น
//! standardize"): the kinds a rule may name, each kind's classes, the variables. Anyone may draw a theme
//! any way they like, but with these names, so anyone's theme fits anyone's program and a program may
//! change its theme without breaking. [`crate::Theme::check`] says where a sheet steps outside it, or
//! gives a background its words cannot be read on. docs/theme-standard.md is written from these lists.

/// The kinds of control a rule may name, Windows and Phai OS alike (`edit` is a text area and a
/// number box too; a grid is a `list`, rich text an `edit`, a link a `label`, a split a `group`;
/// `canvas` a program's own drawing surface).
pub const KINDS: &[&str] = &[
    "window", "label", "button", "checkbox", "radio", "edit", "combo", "list", "tree", "tabs", "group", "date", "progress", "slider", "statusbar", "toolbar", "menubar", "calendar", "chart", "picture", "panel", "canvas",
];

/// Each kind's standard classes (the looks a theme gives them; a form chooses one in Class). `*`:
/// any kind. A picture's tiles are `tile tile-<colour>` (see [`TILE_COLOURS`]).
pub const CLASSES: &[(&str, &[&str])] = &[
    ("*", &["muted", "float"]),
    ("button", &["primary", "choice", "flat", "quiet", "nav", "pager", "pager-page", "pager-current", "pager-gap"]),
    ("label", &["heading", "dim", "section", "right", "center", "emerald"]),
    ("panel", &["dock", "launcher", "menubar", "document", "card", "group", "chips", "line", "field", "bar", "frame"]),
    ("group", &["group", "card"]),
    ("checkbox", &["switch"]),
    ("combo", &["segmented"]),
    ("list", &["compact"]),
    ("edit", &["password", "address"]),
    ("picture", &["tile"]),
];

/// A tile's colours: `tile-blue`.
pub const TILE_COLOURS: &[&str] = &["green", "blue", "violet", "orange", "pink", "teal", "red", "indigo", "gray", "slate"];

/// The variables of `:root` every theme gives (the standard sheet's own, light.css).
pub const VARIABLES: &[&str] = &[
    "--accent", "--accent-hover", "--accent-pressed", "--accent-tint", "--accent-tint-pressed", "--border", "--disabled-bg", "--disabled-border", "--disabled-text", "--icon", "--muted", "--raised", "--rule", "--surface", "--text",
];

/// Whether `class` is a standard class of `kind` (or of any kind).
pub fn is_standard_class(kind: Option<&str>, class: &str) -> bool {
    if class.starts_with("cursor-") || class.strip_prefix("tile-").is_some_and(|c| TILE_COLOURS.contains(&c)) {
        return true;
    }
    CLASSES.iter().filter(|(k, _)| *k == "*" || kind.is_none_or(|kind| kind == *k)).any(|(_, cs)| cs.contains(&class))
}

/// Something a sheet does that a theme on the standard should not.
#[derive(Clone, Debug, PartialEq)]
pub enum Concern {
    /// A kind no Phai control is (`buton`).
    Kind(String),
    /// A class outside the standard: other themes will not style it (the selector, the class).
    Class(String, String),
    /// A variable outside the standard: other themes will not give it.
    Variable(String),
    /// A background with no colour for the words on it, here or in a rule under it (the selector).
    NoWords(String),
    /// Words hard to read on their background: the selector and the contrast (1 to 21; 4.5 is
    /// what words need, 3 what large ones need).
    LowContrast(String, f32),
}

/// One concern and the line of the sheet it is on (0: the sheet as a whole).
#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    pub line: usize,
    pub concern: Concern,
}

/// WCAG's contrast between two colours, 1 to 21.
pub fn contrast(a: crate::Color, b: crate::Color) -> f32 {
    let lum = |c: crate::Color| {
        let ch = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
