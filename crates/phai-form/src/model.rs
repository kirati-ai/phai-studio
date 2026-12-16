//! What a form file (`.phf`) holds, read and written as TOML (see `docs/phaiform.md`). Every mistake is
//! an error with its line - a field nobody knows, a wrong value, two controls with one id -
//! because a form that half-loads is a form whose missing half someone loses on the next save.

use serde::{Deserialize, Serialize};

pub const FORMAT: u32 = 1;

/// The font sizes a form or a control may ask for, in points. Up to 200, not 48: a figure on a
/// wall screen is read from across a room (yadana-ems' "Read to pilot", 2026-12-07: about 110 pt
/// for 4 m on a 24-inch screen at a 40 arc-minute viewing angle).
pub const FONT_POINTS: std::ops::RangeInclusive<i32> = 6..=200;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FormFile {
    pub format: u32,
    pub form: Form,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub menu: Vec<Menu>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub toolbar: Vec<Tool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub control: Vec<Control>,
    /// Settings windows of pages (Excel's Format Cells, Word's Font): each written as
    /// `dialog_<name>()`, a `phai_surface::Dialog` the program opens and fills.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dialog: Vec<DialogForm>,
    /// Backstage pages of the program's own (Word's พิมพ์ and ส่งออก): each written as `sheet_<name>()`, a
    /// `phai_surface::backstage::Sheet` whose id is its name (the side bar's item it is the page of).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheet: Vec<SheetForm>,
}

/// A Backstage page designed in the form (`[[sheet]]`): its column of pieces, top to bottom
/// (`phai_surface::backstage::Piece`). The program fills what only it knows (the printers, the margins as
/// the document has them: `Sheet::set_options`) and adds the preview of its pages when it has one.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct SheetForm {
    /// The side bar item's id it is the page of; `sheet_<name>()`.
    pub name: String,
    #[serde(default)]
    pub pieces: Vec<SheetPieceForm>,
}

/// A piece of a Backstage page: `kind` one of [`SHEET_PIECES`].
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct SheetPieceForm {
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// A big button's icon (Studio's colour icons, the ribbon's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// A line to type in: its words at first; `hint` what it shows while empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hint: String,
    /// A number's value, least and most.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// A pick's rows (the program may give them instead, as the printers).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<SheetChoiceForm>,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub chosen: usize,
    /// A words piece's bold first line over its words (Word's ข้อมูล: ป้องกันเอกสาร over what it does).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// In the same row as the piece before it, to its right.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beside: bool,
    /// Dim; a click does nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

/// A row of a pick: Studio's colour icon, its words and a second line about it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct SheetChoiceForm {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    pub words: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// The kinds a Backstage page's piece may be (`phai_surface::backstage::Piece`'s makers).
pub const SHEET_PIECES: [&str; 7] = ["heading", "words", "big", "number", "text", "pick", "link"];

/// A settings window designed in the form (`[[dialog]]`): its pages of rows of parts
/// (`phai_surface::dialogparts`), ยกเลิก and ตกลง (ids `<name>:cancel`, `<name>:ok`). Studio writes
/// `dialog_<name>()`; the program puts in the values of what it opens on (`part_mut`), reads them
/// when ตกลง is pressed, and draws the `own` parts (a sample).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct DialogForm {
    pub name: String,
    pub title: String,
    /// How wide it wants to be (0: the dialog's own 440).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub width: i32,
    /// How far from the window's top (under a ribbon).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub top: i32,
    /// The buttons' words (none: ยกเลิก and ตกลง).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<String>,
    #[serde(default)]
    pub page: Vec<DialogPageForm>,
}

/// A page of a settings window: a tab across the top, rows of parts sharing each row's width.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct DialogPageForm {
    pub label: String,
    #[serde(default)]
    pub rows: Vec<Vec<DialogPartForm>>,
}

/// A part of a page: `kind` is one of [`DIALOG_PARTS`], with what that kind takes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct DialogPartForm {
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// A text box's words; a number's unit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// A number's value (none: a blank number box).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub digits: u8,
    /// A choice's or a list's rows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<usize>,
    /// A list's height in rows; an `own` part's height in pixels.
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub rows: usize,
    /// A list of font names, each written in its own face.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub faces: bool,
    /// A colour button's words for no colour of its own (อัตโนมัติ).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub auto: String,
    /// A tick ticked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on: bool,
    /// Its share of the row's width (none: 1).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub weight: u8,
    /// Greyed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// A tick of three states (on, off, neither: things that differ), which the program sets as it opens.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mixed: bool,
    /// A colour button that also offers ไม่มีสี (no fill), beside its อัตโนมัติ.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_fill: bool,
    /// `false`: not shown until the program shows it (`set_shown`), as a control's `visible`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    /// A list's words while it has no rows (ยังไม่มีบุ๊กมาร์ก: what to do to have one).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hint: String,
}

/// The kinds a settings window's part may be (`phai_surface::dialogparts::Part`'s makers).
pub const DIALOG_PARTS: [&str; 11] = ["heading", "words", "value", "text", "number", "choice", "list", "colour", "tick", "button", "own"];

fn is_zero(v: &i32) -> bool {
    *v == 0
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

fn is_zero_usize(v: &usize) -> bool {
    *v == 0
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Form {
    pub name: String,
    pub title: String,
    pub size: [i32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Points for every control's words; none is Windows' own (9 pt). A control may set its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<i32>,
    /// Where the window first appears, as WinForms' StartPosition: `"center"` (none: the middle of
    /// the screen) or `"windows"` (where Windows puts it). A window shown over another is centred on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// Opens filling the screen, as WinForms' WindowState = Maximized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximized: Option<bool>,
    /// Its events' methods beyond `loaded`, by the table's names (`events::FORM`): `closing = "...")`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub events: std::collections::BTreeMap<String, String>,
    /// The rest of its properties, by the table's names (`props::FORM`): `border = "fixed_single"`,
    /// `accept_button = "ok"`, `min_size = [300, 200]`.
    #[serde(flatten)]
    pub more: Props,
}

/// Properties from the table in `props.rs`, by name - kept in the file as `name = value`.
pub type Props = std::collections::BTreeMap<String, toml::Value>;

/// Reading the table's properties of a form or a control.
pub trait HasProps {
    fn more(&self) -> &Props;
    fn more_mut(&mut self) -> &mut Props;

    /// The value set, if any.
    fn prop(&self, name: &str) -> Option<&toml::Value> {
        self.more().get(name)
    }
    fn flag(&self, name: &str, default: bool) -> bool {
        self.prop(name).and_then(|v| v.as_bool()).unwrap_or(default)
    }
    fn int(&self, name: &str) -> Option<i32> {
        self.prop(name).and_then(|v| v.as_integer()).map(|n| n as i32)
    }
    fn word(&self, name: &str) -> Option<&str> {
        self.prop(name).and_then(|v| v.as_str())
    }
    fn size_of(&self, name: &str) -> Option<[i32; 2]> {
        let a = self.prop(name)?.as_array()?;
        Some([a.first()?.as_integer()? as i32, a.get(1)?.as_integer()? as i32])
    }
    /// Sets a value, or takes it out with `None`.
    fn set_prop(&mut self, name: &str, v: Option<toml::Value>) {
        match v {
            Some(v) => self.more_mut().insert(name.to_string(), v),
            None => self.more_mut().remove(name),
        };
    }
    fn set_size(&mut self, name: &str, s: Option<[i32; 2]>) {
        self.set_prop(name, s.map(|[w, h]| toml::Value::Array(vec![toml::Value::Integer(w as i64), toml::Value::Integer(h as i64)])));
    }
}

impl HasProps for Form {
    fn more(&self) -> &Props {
        &self.more
    }
    fn more_mut(&mut self) -> &mut Props {
        &mut self.more
    }
}

impl HasProps for Control {
    fn more(&self) -> &Props {
        &self.more
    }
    fn more_mut(&mut self) -> &mut Props {
        &mut self.more
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Menu {
    pub label: String,
    #[serde(default)]
    pub items: Vec<MenuItem>,
    /// Its events' methods: `drop_down_opening`, `drop_down_closed` (`events::MENU`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub events: std::collections::BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct MenuItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub separator: bool,
    /// Its words in English, for a form for Phai OS shown in English (`menu_<label>_for(true)`); a
    /// table beside the form (`<form>.en.phs`, key `menu.<label>.<id>`) over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_en: Option<String>,
    /// A picture beside it: a glyph's name, as a toolbar button's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glyph: Option<String>,
    /// A second line under its words, dim and smaller (Word's ตัวแบ่ง: หน้าถัดไป over "เริ่มส่วนใหม่ที่หน้าถัดไป");
    /// a form for Phai OS only (`phai_surface::MenuItem::detail`). Its words in English, key
    /// `menu.<label>.<id>.detail`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Its look's classes, as a control's (a form for Phai OS: `tile tile-red`, its icon white on a
    /// red tile, as Phai Desktop's Phai menu has them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Ticked - Checked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
    /// Not shown - Visible = false. In a context menu until the program shows it
    /// (`set_menu_item_visible`); on the menu bar, left out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// A click ticks it or takes the tick away - CheckOnClick.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub check_on_click: bool,
    /// Greyed, not to be chosen - Enabled = false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    /// A menu of its own that opens beside it - DropDownItems; it has no id then.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<MenuItem>,
    /// Its events' methods beyond its Click: `checked_changed`, `drop_down_opening`,
    /// `drop_down_closed` (`events::MENU_ITEM`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub events: std::collections::BTreeMap<String, String>,
}

impl MenuItem {
    /// It and the items of its menus, all the way down, in order.
    pub fn all(&self) -> Vec<&MenuItem> {
        let mut out = vec![self];
        for it in &self.items {
            out.extend(it.all());
        }
        out
    }
}

impl Menu {
    /// Every item, those of its menus within menus too, in order.
    pub fn all_items(&self) -> Vec<&MenuItem> {
        self.items.iter().flat_map(|it| it.all()).collect()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    /// Its click's method (none for a separator).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// Its words: the tooltip.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub glyph: String,
    /// A button that stays pressed until clicked again - CheckOnClick.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub toggle: bool,
    /// A line between groups of buttons - a ToolStripSeparator.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub separator: bool,
    /// Pressed when the window opens (a toggle) - Checked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
    /// Greyed, not to be clicked - Enabled = false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    /// Its events' methods beyond its Click: `checked_changed` (`events::TOOL`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub events: std::collections::BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Label,
    Edit,
    Button,
    Checkbox,
    Radio,
    Combo,
    List,
    Group,
    Tabs,
    Statusbar,
    Date,
    Number,
    Progress,
    Slider,
    Textarea,
    /// A tree of items, indented lines.
    Tree,
    /// A picture from a file.
    Picture,
    /// A web page inside the window - Microsoft Edge WebView2, as WinForms' WebView2 control;
    /// `url` is the page it opens. Needs phai-ui's `browser` feature and WebView2Loader.dll
    /// beside the program; without them it says so in its place.
    Browser,
    /// A chart - columns, bars, lines, areas, a pie, a doughnut or candlesticks - of the table in
    /// `items`: a line a row, commas between, the first line the headings (`Month, Sales, Cost`).
    /// `text` is its title, `chart_type` what it draws.
    Chart,
    /// A component, not a control: something happens every so many milliseconds.
    Timer,
    /// A panel that lays the controls in it out left to right, row after row.
    Flow,
    /// A panel that lays the controls in it out in equal columns.
    Table,
    /// Text with many lines - Windows' RichEdit.
    #[serde(rename = "richtext")]
    Rich,
    /// A grid of cells to change in place: columns, then rows the program adds.
    Grid,
    /// A component: the menu a right-click on a control opens - its items `id | label`.
    #[serde(rename = "contextmenu")]
    ContextMenu,
    /// A panel that holds controls, a colour of its own or none, a line round it or none.
    Panel,
    /// Lines to choose one of, or several - WinForms' ListBox; its lines are `items`.
    #[serde(rename = "listbox")]
    ListBox,
    /// Lines each with a tick box - WinForms' CheckedListBox.
    #[serde(rename = "checkedlist")]
    CheckedList,
    /// Words that are a link - WinForms' LinkLabel.
    Link,
    /// A box that takes only what its `mask` allows - WinForms' MaskedTextBox.
    Masked,
    /// A month to choose a day in - WinForms' MonthCalendar.
    Calendar,
    /// Components: Windows' dialogs for a file to open or save, a folder, a colour, a font.
    #[serde(rename = "openfiledialog")]
    OpenFile,
    #[serde(rename = "savefiledialog")]
    SaveFile,
    #[serde(rename = "folderbrowserdialog")]
    FolderDialog,
    #[serde(rename = "colordialog")]
    ColorDialog,
    #[serde(rename = "fontdialog")]
    FontDialog,
    /// A component: red marks beside controls whose values are wrong - WinForms' ErrorProvider.
    #[serde(rename = "errorprovider")]
    ErrorProvider,
    /// A component: the program's icon in the corner of the taskbar - WinForms' NotifyIcon.
    #[serde(rename = "notifyicon")]
    NotifyIcon,
    /// Two panes and a bar between them the mouse drags - WinForms' SplitContainer.
    Split,
    /// A component: pages the program draws in its PrintPage event, printed or shown first -
    /// WinForms' PrintDocument with its PrintDialog, PageSetupDialog and PrintPreviewDialog.
    #[serde(rename = "printdocument")]
    PrintDocument,
    /// A component: rows and the current one, shown in the controls whose `data_binding` names
    /// it - WinForms' BindingSource; `bind` to a table fills it from the database.
    #[serde(rename = "bindingsource")]
    BindingSource,
    /// A control made in the project as a form of its own (`user_control = true`) - WinForms'
    /// UserControl; `control_type` names it.
    #[serde(rename = "usercontrol")]
    UserControl,
}

impl Kind {
    /// The kind a theme's rules name it by (phai-theme's standard: `edit` for every box words are
    /// typed in, `list` for every list, `panel` for what holds controls); None for a component, which
    /// is not seen. Every kind must say (no `_` here): a control added to the Toolbox is in the
    /// theme's standard, the Theme Editor and the theme check at once, or Studio does not build (the
    /// owner: "เพิ่ม control ใหม่เข้าไปมันน่าจะ ได้ด้วยนะ").
    pub fn css_kind(self) -> Option<&'static str> {
        Some(match self {
            Kind::Label | Kind::Link => "label",
            Kind::Edit | Kind::Textarea | Kind::Masked | Kind::Number | Kind::Rich => "edit",
            Kind::Button => "button",
            Kind::Checkbox => "checkbox",
            Kind::Radio => "radio",
            Kind::Combo => "combo",
            Kind::List | Kind::ListBox | Kind::CheckedList | Kind::Grid => "list",
            Kind::Tree => "tree",
            Kind::Tabs => "tabs",
            Kind::Group | Kind::Split | Kind::Browser => "group",
            Kind::Date => "date",
            Kind::Calendar => "calendar",
            Kind::Progress => "progress",
            Kind::Slider => "slider",
            Kind::Statusbar => "statusbar",
            Kind::Picture => "picture",
            Kind::Chart => "chart",
            Kind::Panel | Kind::Flow | Kind::Table | Kind::UserControl => "panel",
            Kind::Timer | Kind::ContextMenu | Kind::OpenFile | Kind::SaveFile | Kind::FolderDialog | Kind::ColorDialog | Kind::FontDialog | Kind::PrintDocument | Kind::BindingSource | Kind::ErrorProvider | Kind::NotifyIcon => return None,
        })
    }
}

impl Kind {
    pub const ALL: [Kind; 42] = [Kind::Label, Kind::Edit, Kind::Textarea, Kind::Rich, Kind::Button, Kind::Checkbox, Kind::Radio, Kind::Combo, Kind::List, Kind::Grid, Kind::Tree, Kind::Picture, Kind::Browser, Kind::Chart, Kind::Date, Kind::Number, Kind::Slider, Kind::Progress, Kind::Group, Kind::Tabs, Kind::Flow, Kind::Table, Kind::Statusbar, Kind::Timer, Kind::ContextMenu, Kind::Panel, Kind::ListBox, Kind::CheckedList, Kind::Link, Kind::Masked, Kind::Calendar, Kind::OpenFile, Kind::SaveFile, Kind::FolderDialog, Kind::ColorDialog, Kind::FontDialog, Kind::ErrorProvider, Kind::NotifyIcon, Kind::Split, Kind::PrintDocument, Kind::BindingSource, Kind::UserControl];

    /// A container that places the controls in it itself.
    pub fn arranges(self) -> bool {
        matches!(self, Kind::Flow | Kind::Table)
    }

    /// A component: nothing on the form itself - Visual Studio puts it in the tray below.
    pub fn is_component(self) -> bool {
        matches!(self, Kind::Timer | Kind::ContextMenu | Kind::OpenFile | Kind::SaveFile | Kind::FolderDialog | Kind::ColorDialog | Kind::FontDialog | Kind::ErrorProvider | Kind::NotifyIcon | Kind::PrintDocument | Kind::BindingSource)
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Label => "label",
            Kind::Edit => "edit",
            Kind::Button => "button",
            Kind::Checkbox => "checkbox",
            Kind::Radio => "radio",
            Kind::Combo => "combo",
            Kind::List => "list",
            Kind::Group => "group",
            Kind::Tabs => "tabs",
            Kind::Statusbar => "statusbar",
            Kind::Date => "date",
            Kind::Number => "number",
            Kind::Progress => "progress",
            Kind::Slider => "slider",
            Kind::Tree => "tree",
            Kind::Picture => "picture",
            Kind::Browser => "browser",
            Kind::Chart => "chart",
            Kind::Timer => "timer",
            Kind::Flow => "flow",
            Kind::Table => "table",
            Kind::Rich => "richtext",
            Kind::Grid => "grid",
            Kind::ContextMenu => "contextmenu",
            Kind::Textarea => "textarea",
            Kind::Panel => "panel",
            Kind::ListBox => "listbox",
            Kind::CheckedList => "checkedlist",
            Kind::Link => "link",
            Kind::Masked => "masked",
            Kind::Calendar => "calendar",
            Kind::OpenFile => "openfiledialog",
            Kind::SaveFile => "savefiledialog",
            Kind::FolderDialog => "folderbrowserdialog",
            Kind::ColorDialog => "colordialog",
            Kind::FontDialog => "fontdialog",
            Kind::ErrorProvider => "errorprovider",
            Kind::NotifyIcon => "notifyicon",
            Kind::Split => "split",
            Kind::PrintDocument => "printdocument",
            Kind::BindingSource => "bindingsource",
            Kind::UserControl => "usercontrol",
        }
    }

    /// The size a control gets when it is dropped with a click rather than drawn, in design
    /// pixels - Windows' own sizes.
    pub fn default_size(self) -> (i32, i32) {
        match self {
            Kind::Label => (60, 23),
            Kind::Edit => (150, 23),
            Kind::Button => (75, 23),
            Kind::Checkbox | Kind::Radio => (110, 20),
            Kind::Combo => (150, 23),
            Kind::List => (240, 150),
            Kind::Group => (240, 120),
            Kind::Tabs => (240, 30),
            Kind::Statusbar => (0, 26),
            Kind::Date => (150, 23),
            Kind::Number => (80, 23),
            Kind::Progress => (200, 20),
            Kind::Slider => (200, 30),
            Kind::Tree => (200, 150),
            Kind::Picture => (120, 90),
            Kind::Browser => (320, 240),
            Kind::Chart => (360, 240),
            Kind::Timer => (32, 32),
            Kind::Flow | Kind::Table => (240, 120),
            Kind::Rich => (240, 120),
            Kind::Grid => (300, 150),
            Kind::ContextMenu => (32, 32),
            Kind::Textarea => (240, 90),
            Kind::Panel => (200, 100),
            Kind::ListBox | Kind::CheckedList => (120, 95),
            Kind::Link => (80, 23),
            Kind::Masked => (150, 23),
            Kind::Calendar => (227, 162),
            Kind::OpenFile | Kind::SaveFile | Kind::FolderDialog | Kind::ColorDialog | Kind::FontDialog | Kind::ErrorProvider | Kind::NotifyIcon | Kind::PrintDocument | Kind::BindingSource => (32, 32),
            Kind::Split => (300, 150),
            Kind::UserControl => (300, 150),
        }
    }

    /// The handler a control of this kind has, if any.
    pub fn event(self) -> Option<&'static str> {
        match self {
            Kind::Button | Kind::Checkbox | Kind::Radio | Kind::Link | Kind::NotifyIcon => Some("on_click"),
            Kind::Edit | Kind::Textarea | Kind::Combo | Kind::Tabs | Kind::Date | Kind::Number | Kind::Slider | Kind::Rich | Kind::Grid | Kind::Masked | Kind::Calendar | Kind::CheckedList | Kind::Split | Kind::UserControl => Some("on_change"),
            Kind::List | Kind::Tree | Kind::ListBox => Some("on_select"),
            // A message from the page (window.chrome.webview.postMessage), read with message().
            Kind::Browser => Some("on_change"),
            Kind::Timer => Some("on_tick"),
            _ => None,
        }
    }

    pub fn has_text(self) -> bool {
        matches!(self, Kind::Label | Kind::Edit | Kind::Textarea | Kind::Rich | Kind::Button | Kind::Checkbox | Kind::Radio | Kind::Group | Kind::Link | Kind::NotifyIcon | Kind::Chart)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Control {
    pub kind: Kind,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[i32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<(String, i32)>,
    /// A grid's columns' own properties, by place - as DevExpress's GridColumn: shown, aligned,
    /// read only, how a cell is edited, sorting and sizing. Missing ones are the defaults.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub column_props: Vec<ColumnProps>,
    /// A chart's series' own settings, by place: `[[control.series_props]]` with `color`,
    /// `width`, `dash`, `marker`, `axis`... (phai-chart's `STYLE_NAMES`), each as words. A series
    /// with none set has an empty table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub series_props: Vec<std::collections::BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<usize>,
    /// With more than one tab control on the form: the one (its id) whose page `page` is - the
    /// first tab control when none is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_of: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_click: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_change: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_select: Option<String>,
    /// A picture's file, relative to the project (or the program) or absolute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// The context menu a right-click on this control opens: a contextmenu component's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_menu: Option<String>,
    /// A table panel's number of columns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cols: Option<i32>,
    /// A timer's method, every interval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_tick: Option<String>,
    /// Points for this control's words, over the form's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<i32>,
    /// Bold words - `#id { font-weight: bold }`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    /// Colours over the theme's, as CSS writes them (`#12855f`, `red`) - `#id { background }`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_color: Option<String>,
    /// `#id { color }`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fore_color: Option<String>,
    /// `#id { border-color }`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_color: Option<String>,
    /// Corner roundness, pixels - `#id { border-radius }`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<i32>,
    /// A number box's, slider's or progress bar's range and starting value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<i32>,
    /// Locked in the designer: not moved or sized by the mouse or the arrows. Design only - the
    /// program never sees it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    /// A grid bound to a database table: its rows read when the window opens, written back by a
    /// button with `bind_action` - as a WinForms DataGridView with its BindingSource.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind: Option<Bind>,
    /// A button that saves or reloads a bound grid: `"customers:save"`, `"customers:reload"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind_action: Option<String>,
    /// Its look in a state, over the theme's: `states = { hover = "background: #e0f2fe" }` -
    /// CSS declarations for `#id:hover`. States: hover, pressed, focus, disabled, checked.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub states: std::collections::BTreeMap<String, String>,
    /// Its events' methods beyond its one `on_...`, by the table's names (`events::CONTROL`):
    /// `events = { key_down = "name_key_down" }`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub events: std::collections::BTreeMap<String, String>,
    /// The rest of its properties, by the table's names (`props::CONTROL`): `read_only = true`.
    #[serde(flatten)]
    pub more: Props,
}

/// A grid column's properties ([`Control::column_props`]); `None` is the default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnProps {
    /// Shown (default) or hidden - its cells kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    /// `left` (default), `center`, `right`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    /// How a cell is edited: `text` (default), `number`, `date`, `check`, `combo`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor: Option<String>,
    /// A `combo` column's choices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    /// Sorted by it when filled: `asc` or `desc`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    /// A click on its heading sorts (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_sort: Option<bool>,
    /// Its edge can be dragged (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_size: Option<bool>,
    /// How its values are shown: `n2`, `c2`, `p0`, `d`, `dt`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// The footer's total under it: `sum`, `count`, `avg`, `min`, `max`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Format rules, a line each: `> 1000 back=#ffe4e4 fore=#b00020 row`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    /// The rows grouped by its values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<bool>,
}

impl ColumnProps {
    pub fn is_default(&self) -> bool {
        *self == ColumnProps::default()
    }

    /// The words of the call that gives a grid's column these properties, as the generated code
    /// writes it: `phai_ui::grid::Column { ... }`.
    pub fn rust(&self) -> String {
        let mut f = Vec::new();
        if self.visible == Some(false) {
            f.push("visible: false".to_string());
        }
        match self.align.as_deref() {
            Some("center") => f.push("align: phai_ui::grid::Align::Center".into()),
            Some("right") => f.push("align: phai_ui::grid::Align::Right".into()),
            _ => {}
        }
        if self.read_only == Some(true) {
            f.push("read_only: true".into());
        }
        match self.editor.as_deref() {
            Some("number") => f.push("editor: phai_ui::grid::Editor::Number".into()),
            Some("date") => f.push("editor: phai_ui::grid::Editor::Date".into()),
            Some("check") => f.push("editor: phai_ui::grid::Editor::Check".into()),
            Some("combo") => f.push(format!("editor: phai_ui::grid::Editor::Combo(vec![{}])", self.items.iter().map(|s| format!("{s:?}.to_string()")).collect::<Vec<_>>().join(", "))),
            _ => {}
        }
        if self.allow_sort == Some(false) {
            f.push("allow_sort: false".into());
        }
        if self.allow_size == Some(false) {
            f.push("allow_size: false".into());
        }
        match self.sort.as_deref() {
            Some("asc") => f.push("sort: Some(true)".into()),
            Some("desc") => f.push("sort: Some(false)".into()),
            _ => {}
        }
        if let Some(x) = self.format.as_deref().filter(|x| !x.is_empty()) {
            f.push(format!("format: {x:?}.to_string()"));
        }
        if let Some(x) = self.summary.as_deref().filter(|x| !x.is_empty()) {
            f.push(format!("summary: phai_ui::grid::Summary::from_word({x:?})"));
        }
        if self.group == Some(true) {
            f.push("group: true".into());
        }
        if !self.rules.is_empty() {
            f.push(format!("rules: phai_ui::grid::rules(&[{}])", self.rules.iter().map(|r| format!("{r:?}")).collect::<Vec<_>>().join(", ")));
        }
        if f.is_empty() {
            "phai_ui::grid::Column::new()".into()
        } else {
            format!("phai_ui::grid::Column {{ {}, ..phai_ui::grid::Column::new() }}", f.join(", "))
        }
    }

    /// The same as the grid takes it, for the designer's canvas.
    pub fn to_column(&self) -> phai_ui::grid::Column {
        use phai_ui::grid::{Align, Column, Editor};
        Column {
            visible: self.visible != Some(false),
            align: match self.align.as_deref() {
                Some("center") => Align::Center,
                Some("right") => Align::Right,
                _ => Align::Left,
            },
            read_only: self.read_only == Some(true),
            editor: match self.editor.as_deref() {
                Some("number") => Editor::Number,
                Some("date") => Editor::Date,
                Some("check") => Editor::Check,
                Some("combo") => Editor::Combo(self.items.clone()),
                _ => Editor::Text,
            },
            allow_sort: self.allow_sort != Some(false),
            allow_size: self.allow_size != Some(false),
            sort: match self.sort.as_deref() {
                Some("asc") => Some(true),
                Some("desc") => Some(false),
                _ => None,
            },
            format: self.format.clone().unwrap_or_default(),
            summary: phai_ui::grid::Summary::from_word(self.summary.as_deref().unwrap_or("")),
            rules: self.rules.iter().filter_map(|r| phai_ui::grid::Rule::parse(r)).collect(),
            group: self.group == Some(true),
        }
    }
}

/// Which table a grid shows: its database (`main` for SQLite), the table, the columns in the
/// grid's order, and the primary key that finds a row again to change or delete it. The server
/// itself is the project's, in `src/data_sources.rs`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bind {
    #[serde(default)]
    pub database: String,
    pub table: String,
    pub columns: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
}

impl Control {
    /// A grid's column by its heading or its bound column's name, case aside.
    pub fn grid_column(&self, name: &str) -> Option<usize> {
        let n = name.trim();
        if n.is_empty() {
            return None;
        }
        self.columns
            .iter()
            .position(|(h, _)| h.eq_ignore_ascii_case(n))
            .or_else(|| self.bind.as_ref().and_then(|b| b.columns.iter().position(|x| x.eq_ignore_ascii_case(n))))
            .filter(|i| *i < self.columns.len())
    }

    /// A binding source's columns: its table's when it is bound to one, its `fields` otherwise.
    pub fn data_columns(&self) -> Vec<String> {
        match &self.bind {
            Some(b) => b.columns.clone(),
            None => self.word("fields").unwrap_or("").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        }
    }

    /// A new control of `kind` at `bounds`, with nothing else set.
    pub fn new(kind: Kind, id: &str, bounds: [i32; 4]) -> Control {
        let text = match kind {
            Kind::Label => Some("Label".to_string()),
            Kind::Button => Some("Button".to_string()),
            Kind::Checkbox => Some("Check box".to_string()),
            Kind::Radio => Some("Option".to_string()),
            Kind::Group => Some("Group".to_string()),
            Kind::Link => Some("Link".to_string()),
            Kind::Chart => Some("Sales by month".to_string()),
            _ => None,
        };
        let mut c = Control {
            kind,
            id: id.to_string(),
            text,
            bounds: Some(bounds),
            anchor: None,
            dock: None,
            class: None,
            enabled: None,
            visible: None,
            checked: None,
            group: None,
            password: None,
            items: vec![],
            columns: vec![],
            column_props: vec![],
            series_props: vec![],
            tabs: vec![],
            page: None,
            page_of: None,
            parts: vec![],
            on_click: None,
            on_change: None,
            on_select: None,
            font_size: None,
            bold: None,
            back_color: None,
            fore_color: None,
            border_color: None,
            radius: None,
            min: None,
            max: None,
            value: None,
            locked: None,
            bind: None,
            bind_action: None,
            image: None,
            on_tick: None,
            cols: None,
            context_menu: None,
            states: Default::default(),
            events: Default::default(),
            more: Props::new(),
        };
        match kind {
            Kind::Combo => c.items = vec!["One".into(), "Two".into()],
            Kind::Tree => c.items = vec!["Root".into(), "  First".into(), "  Second".into()],
            Kind::Chart => c.items = vec!["Month, Sales, Cost".into(), "Jan, 120, 80".into(), "Feb, 150, 95".into(), "Mar, 135, 90".into(), "Apr, 180, 110".into(), "May, 210, 120".into(), "Jun, 195, 130".into()],
            Kind::Timer => c.value = Some(1000),
            Kind::Table => c.cols = Some(2),
            Kind::Grid => c.columns = vec![("Name".into(), 140), ("Value".into(), 120)],
            Kind::ContextMenu => c.items = vec!["copy_clicked | Copy".into(), "paste_clicked | Paste".into()],
            Kind::List => c.columns = vec![("Name".into(), 120), ("Value".into(), 100)],
            Kind::Tabs => c.tabs = vec!["General".into(), "Advanced".into()],
            Kind::Statusbar => {
                c.dock = Some("bottom".into());
                c.text = Some("Ready".into());
            }
            _ => {}
        }
        c
    }

    /// The CSS declarations this control's own properties make - `background: #12855f; color: white`
    /// - as a `#id { ... }` rule would say them, over the theme. Nothing when it sets none.
    pub fn own_css(&self) -> Option<String> {
        let mut decls = Vec::new();
        for (name, v) in [("background", &self.back_color), ("color", &self.fore_color), ("border-color", &self.border_color)] {
            if let Some(v) = v {
                decls.push(format!("{name}: {v}"));
            }
        }
        if let Some(r) = self.radius {
            decls.push(format!("border-radius: {r}px"));
        }
        if self.bold == Some(true) {
            decls.push("font-weight: bold".into());
        }
        for s in crate::props::of_kind(self.kind) {
            if let (crate::props::How::Css(d), Some(v)) = (s.how, self.prop(s.name)) {
                decls.push(d.replace("{}", &crate::props::text_of(v)));
            }
        }
        (!decls.is_empty()).then(|| decls.join("; "))
    }

    /// A split container's bar: whether its panes are side by side, and the first pane's size.
    pub fn split_bar(&self) -> (bool, i32) {
        let vertical = self.word("orientation") != Some("horizontal");
        let [_, _, w, h] = self.rect();
        let d = self.int("splitter_distance").filter(|d| *d > 0).unwrap_or(if vertical { w / 2 } else { h / 2 } - 2);
        (vertical, d)
    }

    pub fn rect(&self) -> [i32; 4] {
        self.bounds.unwrap_or([0, 0, 0, 0])
    }

    /// A context menu's items that can be chosen, those of its menus within it too, in order:
    /// (method, label).
    pub fn menu_items(&self) -> Vec<(String, String)> {
        let tree = self.context_items();
        tree.iter().flat_map(|it| it.all()).filter(|it| !it.separator && it.items.is_empty()).filter_map(|it| Some((it.id.clone()?, it.label.clone().unwrap_or_default()))).collect()
    }

    /// A context menu's items as a tree, from its lines - the menu bar's way (`bars`):
    /// `id | label`, then in any order `checked`, `check_on_click`, `disabled`, `hidden`, a
    /// glyph's name, a key's words; `-` a separator; a line with lines indented further under it
    /// a menu within the menu (`Language`, or `language | Language` to name it for the code).
    /// The id is the method a click runs - and the item's name for `set_menu_item_visible`.
    pub fn context_items(&self) -> Vec<MenuItem> {
        let indent = |l: &str| l.chars().take_while(|c| c.is_whitespace()).map(|c| if c == char::from(9) { 2 } else { 1 }).sum::<usize>();
        let lines: Vec<(usize, &str)> = self.items.iter().filter(|l| !l.trim().is_empty()).map(|l| (indent(l), l.trim())).collect();
        fn line(t: &str) -> (MenuItem, bool) {
            if t == "-" {
                return (MenuItem { separator: true, ..Default::default() }, false);
            }
            let parts: Vec<&str> = t.split('|').map(str::trim).collect();
            if parts.len() < 2 {
                return (MenuItem { id: Some(t.to_string()), label: Some(t.to_string()), ..Default::default() }, false);
            }
            let mut it = MenuItem { id: (!parts[0].is_empty()).then(|| parts[0].to_string()), label: Some(parts[1].to_string()), ..Default::default() };
            for p in parts[2..].iter().filter(|p| !p.is_empty()) {
                match *p {
                    "checked" => it.checked = true,
                    "check_on_click" => it.check_on_click = true,
                    "disabled" => it.disabled = true,
                    "hidden" => it.hidden = true,
                    c if c.starts_with("class:") => it.class = Some(c["class:".len()..].trim().to_string()),
                    g if phai_ui::glyph::by_name(g).is_some() => it.glyph = Some(g.to_string()),
                    k => it.key = Some(k.to_string()),
                }
            }
            (it, true)
        }
        fn level(lines: &[(usize, &str)], i: &mut usize, indent: usize) -> Vec<MenuItem> {
            let mut out = Vec::new();
            while *i < lines.len() && lines[*i].0 >= indent {
                let (at, t) = lines[*i];
                *i += 1;
                let (mut it, named) = line(t);
                if !it.separator && *i < lines.len() && lines[*i].0 > at {
                    it.items = level(lines, i, lines[*i].0);
                    // Words alone over a menu within the menu: a heading, no method.
                    if !named {
                        it.id = None;
                    }
                }
                out.push(it);
            }
            out
        }
        let mut i = 0;
        let mut out = Vec::new();
        while i < lines.len() {
            out.extend(level(&lines, &mut i, 0));
        }
        out
    }

    /// A context menu's lines from items as a tree - [`Self::context_items`] the other way.
    pub fn set_context_items(&mut self, items: &[MenuItem]) {
        fn lines(items: &[MenuItem], depth: usize, out: &mut Vec<String>) {
            let pad = "  ".repeat(depth);
            for it in items {
                if it.separator {
                    out.push(format!("{pad}-"));
                    continue;
                }
                let label = it.label.clone().unwrap_or_default();
                let mut line = match &it.id {
                    Some(id) => format!("{pad}{id} | {label}"),
                    // A heading's words alone, with nothing after them to say.
                    None if !it.items.is_empty() && !it.checked && !it.disabled && !it.hidden => format!("{pad}{label}"),
                    None => format!("{pad} | {label}"),
                };
                for extra in [it.key.clone(), it.glyph.clone(), it.class.as_ref().map(|c| format!("class: {c}")), it.checked.then(|| "checked".into()), it.check_on_click.then(|| "check_on_click".into()), it.disabled.then(|| "disabled".into()), it.hidden.then(|| "hidden".into())].into_iter().flatten() {
                    line.push_str(" | ");
                    line.push_str(&extra);
                }
                out.push(line);
                lines(&it.items, depth + 1, out);
            }
        }
        let mut out = Vec::new();
        lines(items, 0, &mut out);
        self.items = out;
    }

    /// The handler name of this control's one event, whichever field holds it.
    pub fn handler(&self) -> Option<&str> {
        match self.kind.event()? {
            "on_click" => self.on_click.as_deref(),
            "on_change" => self.on_change.as_deref(),
            "on_tick" => self.on_tick.as_deref(),
            _ => self.on_select.as_deref(),
        }
    }

    pub fn set_handler(&mut self, name: Option<String>) {
        match self.kind.event() {
            Some("on_click") => self.on_click = name,
            Some("on_change") => self.on_change = name,
            Some("on_tick") => self.on_tick = name,
            Some(_) => self.on_select = name,
            None => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Anchors {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

/// `"left top right"`, `"all"`, `"none"`; nothing is `left top`.
pub fn parse_anchor(s: Option<&str>) -> Result<Anchors, String> {
    let Some(s) = s else { return Ok(Anchors { left: true, top: true, ..Default::default() }) };
    let mut a = Anchors::default();
    for w in s.split_whitespace() {
        match w {
            "left" => a.left = true,
            "top" => a.top = true,
            "right" => a.right = true,
            "bottom" => a.bottom = true,
            "all" => a = Anchors { left: true, top: true, right: true, bottom: true },
            "none" => {}
            _ => return Err(format!("anchor {w:?}: left, top, right, bottom, all or none")),
        }
    }
    Ok(a)
}

pub fn anchor_text(a: Anchors) -> Option<String> {
    match (a.left, a.top, a.right, a.bottom) {
        (true, true, false, false) => None,
        (true, true, true, true) => Some("all".into()),
        (false, false, false, false) => Some("none".into()),
        _ => {
            let words: Vec<&str> = [(a.left, "left"), (a.top, "top"), (a.right, "right"), (a.bottom, "bottom")].iter().filter(|(on, _)| *on).map(|(_, w)| *w).collect();
            Some(words.join(" "))
        }
    }
}

/// The states a control's own look can be given for, as CSS pseudo-classes.
pub const STATES: [&str; 6] = ["hover", "pressed", "focus", "disabled", "checked", "selected"];

pub const DOCKS: [&str; 6] = ["none", "top", "bottom", "left", "right", "fill"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for FormError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for FormError {}

fn is_snake(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit())
}

fn is_pascal(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_uppercase()) && s.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Rust's keywords, which cannot be field or method names.
const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen",
];

/// The line in `src` where `needle` appears, for errors found after parsing - the last place when
/// it starts with [`LAST`], as a second control with a taken id is the one in the wrong.
fn line_of(src: &str, needle: &str) -> usize {
    let found = match needle.strip_prefix(LAST) {
        Some(n) => src.rfind(n),
        None => src.find(needle),
    };
    found.map(|i| src[..i].matches('\n').count() + 1).unwrap_or(0)
}

const LAST: &str = "\u{1}";

impl FormFile {
    /// A new empty form.
    pub fn new(name: &str) -> FormFile {
        FormFile { format: FORMAT, form: Form { name: name.to_string(), title: name.to_string(), size: [480, 320], theme: None, font_size: None, start: None, maximized: None, events: Default::default(), more: Props::new() }, menu: vec![], toolbar: vec![], control: vec![], dialog: vec![], sheet: vec![] }
    }

    pub fn parse(src: &str) -> Result<FormFile, FormError> {
        // a form checked out with Windows line ends (git's autocrlf, an editor): the same form, so a
        // ribbon's or a menu bar's lines carry no `\r` into its `_ui.rs` (a `\r` written as `"\r"` stays)
        let crlf = src.contains("\r\n").then(|| src.replace("\r\n", "\n"));
        let src = crlf.as_deref().unwrap_or(src);
        let mut f: FormFile = toml::from_str(src).map_err(|e| FormError { line: e.span().map(|s| src[..s.start.min(src.len())].matches('\n').count() + 1).unwrap_or(0), message: e.message().to_string() })?;
        // a chart's value axis before the axes had letters (ValueMin...): its Y axis' now
        for c in f.control.iter_mut().filter(|c| c.kind == Kind::Chart) {
            for (old, new) in [("value_min", "y_min"), ("value_max", "y_max"), ("value_step", "y_step")] {
                if let Some(v) = c.more.remove(old) {
                    c.more.entry(new.to_string()).or_insert(v);
                }
            }
        }
        let problems = f.check();
        if let Some(p) = problems.into_iter().next() {
            let line = p.1.as_deref().map(|n| line_of(src, n)).unwrap_or(0);
            return Err(FormError { line, message: p.0 });
        }
        Ok(f)
    }

    pub fn to_toml(&self) -> String {
        let body = toml::to_string(self).unwrap_or_default();
        format!("# Phai Studio form - docs/phaiform.md\n{body}")
    }

    /// Everything wrong with the form, each with text to find its line by. Empty when it is good.
    /// A grid's MasterDetail, resolved: the master grid's place in the form, its key column and
    /// this grid's column, by place - `None` when it does not name them.
    pub fn master_detail(&self, c: &Control) -> Option<(usize, usize, usize)> {
        let d = c.word("master_detail")?;
        let (left, right) = d.split_once('=').map(|(a, b)| (a.trim(), b.trim())).unwrap_or((d.trim(), ""));
        let (m, key) = left.split_once('.')?;
        let mi = self.control.iter().position(|x| x.id == m.trim() && x.kind == Kind::Grid && x.id != c.id)?;
        let master = &self.control[mi];
        let mc = master.grid_column(key.trim())?;
        let dc = c.grid_column(if right.is_empty() { key.trim() } else { right })?;
        Some((mi, mc, dc))
    }

    /// What the window's code made holds besides its controls, on Windows and on Linux: a control
    /// may not be called so.
    pub const UI_FIELDS: [&'static str; 4] = ["hwnd", "font", "layout", "area"];

    pub fn check(&self) -> Vec<(String, Option<String>)> {
        let mut out = Vec::new();
        out.extend(crate::surface::problems(self));
        // settings windows: names that make a function, parts of a kind there is
        let mut names: Vec<&str> = Vec::new();
        for d in &self.dialog {
            let ok = !d.name.is_empty() && d.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !d.name.starts_with(|c: char| c.is_ascii_digit());
            if !ok {
                out.push((format!("dialog {:?}: its name makes a function, dialog_<name>: small letters, digits and _", d.name), Some(format!("name = {:?}", d.name))));
            }
            if names.contains(&d.name.as_str()) {
                out.push((format!("two dialogs are called {:?}", d.name), Some(format!("name = {:?}", d.name))));
            }
            names.push(&d.name);
            if d.page.is_empty() {
                out.push((format!("dialog {:?} has no page", d.name), Some(format!("name = {:?}", d.name))));
            }
            for p in d.page.iter().flat_map(|p| p.rows.iter().flatten()) {
                if !DIALOG_PARTS.contains(&p.kind.as_str()) {
                    out.push((format!("dialog {:?}: a part of kind {:?}; the kinds are {}", d.name, p.kind, DIALOG_PARTS.join(", ")), Some(format!("kind = {:?}", p.kind))));
                }
            }
        }
        // Backstage pages: names that make a function, pieces of a kind there is, ids once each
        let mut sheet_names: Vec<&str> = Vec::new();
        for s in &self.sheet {
            let ok = !s.name.is_empty() && s.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !s.name.starts_with(|c: char| c.is_ascii_digit());
            if !ok {
                out.push((format!("sheet {:?}: its name makes a function, sheet_<name>: small letters, digits and _", s.name), Some(format!("name = {:?}", s.name))));
            }
            if sheet_names.contains(&s.name.as_str()) {
                out.push((format!("two sheets are called {:?}", s.name), Some(format!("name = {:?}", s.name))));
            }
            sheet_names.push(&s.name);
            let mut ids: Vec<&str> = Vec::new();
            for p in &s.pieces {
                if !SHEET_PIECES.contains(&p.kind.as_str()) {
                    out.push((format!("sheet {:?}: a piece of kind {:?}; the kinds are {}", s.name, p.kind, SHEET_PIECES.join(", ")), Some(format!("kind = {:?}", p.kind))));
                }
                let needs_id = !matches!(p.kind.as_str(), "heading" | "words");
                if needs_id && p.id.is_empty() {
                    out.push((format!("sheet {:?}: a {} needs an id (what the program hears)", s.name, p.kind), Some(format!("kind = {:?}", p.kind))));
                }
                if !p.id.is_empty() {
                    if ids.contains(&p.id.as_str()) {
                        out.push((format!("sheet {:?}: two pieces are called {:?}", s.name, p.id), Some(format!("id = {:?}", p.id))));
                    }
                    ids.push(&p.id);
                }
            }
        }
        // a nav row of a form for Phai OS has its icon
        let phai = crate::surface::is_phai(self);
        for c in &self.control {
            if let Some(t) = &c.page_of {
                if !self.control.iter().any(|x| x.kind == Kind::Tabs && &x.id == t) {
                    out.push((format!("{}: page_of {t:?} is not a tab control on the form", c.id), Some(t.clone())));
                }
            }
        }
        if self.format != FORMAT {
            out.push((format!("format {} - this Phai Studio reads format {FORMAT}", self.format), Some("format".into())));
        }
        if !is_pascal(&self.form.name) {
            out.push((format!("form name {:?} must be PascalCase, like MainWindow", self.form.name), Some("name".into())));
        }
        let font_ok = |f: Option<i32>| f.is_none_or(|n| FONT_POINTS.contains(&n));
        if !font_ok(self.form.font_size) {
            out.push((format!("font_size: {} to {} points", FONT_POINTS.start(), FONT_POINTS.end()), Some("font_size".into())));
        }
        if let Some(c) = self.control.iter().find(|c| !font_ok(c.font_size)) {
            out.push((format!("{}: font_size {} to {} points", c.id, FONT_POINTS.start(), FONT_POINTS.end()), Some(format!("id = \"{}\"", c.id))));
        }
        if let Some(st) = &self.form.start {
            if !["center", "windows"].contains(&st.as_str()) {
                out.push((format!("start {st:?}: center or windows"), Some("start".into())));
            }
        }
        for (name, v) in &self.form.more {
            match crate::props::find_form(name) {
                None => out.push((format!("unknown field `{name}` - not a property of a form"), Some(format!("{name} =")))),
                Some(s) => {
                    if let Some(e) = crate::props::check(s, v) {
                        out.push((e, Some(format!("{name} ="))));
                    }
                    if s.ty == crate::props::Ty::Button {
                        let id = v.as_str().unwrap_or_default();
                        if !self.control.iter().any(|c| c.kind == Kind::Button && c.id == id) {
                            out.push((format!("{name}: no button {id}"), Some(format!("{name} ="))));
                        }
                    }
                }
            }
        }
        // a window needs room for its title and a control; a form for Phai OS may be a bar (the
        // desktop's top bar, 28 high) or a strip, so it may be as thin as one row of small words
        let min_h = if crate::surface::is_phai(self) { 16 } else { 30 };
        if self.form.size[0] < 50 || self.form.size[1] < min_h {
            out.push(("form size is too small".into(), Some("size".into())));
        }
        for (e, h) in &self.form.events {
            if crate::events::find_form(e).is_none() {
                out.push((format!("a form has no event {e}"), Some(format!("{e} ="))));
            }
            if !is_snake(h) || KEYWORDS.contains(&h.as_str()) {
                out.push((format!("handler {h:?}: snake_case, not a Rust keyword"), Some(h.clone())));
            }
        }
        // One method, one signature: a name given to events with other arguments is a mistake.
        let mut sigs: std::collections::HashMap<String, crate::events::Args> = self.handlers().into_iter().map(|h| (h, crate::events::Args::None)).collect();
        for (h, a) in self.event_methods() {
            if let Some(was) = sigs.insert(h.clone(), a) {
                if was != a {
                    out.push((format!("{h} handles events with different arguments - give each its own method"), Some(h.clone())));
                }
            }
        }
        let mut ids = std::collections::HashSet::new();
        let mut handlers = std::collections::HashSet::new();
        for c in &self.control {
            let at = Some(format!("id = \"{}\"", c.id));
            if !is_snake(&c.id) || KEYWORDS.contains(&c.id.as_str()) {
                out.push((format!("id {:?}: snake_case letters, digits and _, not a Rust keyword", c.id), at.clone()));
            }
            if !ids.insert(c.id.clone()) {
                out.push((format!("two controls are called {:?}", c.id), Some(format!("{LAST}id = \"{}\"", c.id))));
            }
            // the window's own fields in the code made (Windows' and Linux'): a control by that name would be a second field
            if Self::UI_FIELDS.contains(&c.id.as_str()) {
                out.push((format!("id {:?} is the window's own ({}): give the control another name", c.id, Self::UI_FIELDS.join(", ")), at.clone()));
            }
            if let Err(e) = parse_anchor(c.anchor.as_deref()) {
                out.push((e, at.clone()));
            }
            if let Some(d) = &c.dock {
                if !DOCKS.contains(&d.as_str()) {
                    out.push((format!("dock {d:?}: none, top, bottom, left, right or fill"), at.clone()));
                }
            }
            let docked = c.dock.as_deref().is_some_and(|d| d != "none");
            if !docked && c.bounds.is_none() && !c.kind.is_component() {
                out.push((format!("{} has no bounds", c.id), at.clone()));
            }
            if let Some([_, _, w, h]) = c.bounds {
                if w < 0 || h < 0 {
                    out.push((format!("{} has a negative size", c.id), at.clone()));
                }
            }
            for h in [&c.on_click, &c.on_change, &c.on_select].into_iter().flatten() {
                if !is_snake(h) || KEYWORDS.contains(&h.as_str()) {
                    out.push((format!("handler {h:?}: snake_case, not a Rust keyword"), Some(h.clone())));
                }
                handlers.insert(h.clone());
            }
            let wrong = |field: &str, ok: bool| (!ok).then(|| (format!("{field} does not belong on a {}", c.kind.name()), at.clone()));
            out.extend(wrong("items", c.items.is_empty() || matches!(c.kind, Kind::Combo | Kind::Tree | Kind::ContextMenu | Kind::ListBox | Kind::CheckedList | Kind::Chart)));
            for (st, decls) in &c.states {
                if !STATES.contains(&st.as_str()) {
                    out.push((format!("{}: no state {st} - {}", c.id, STATES.join(", ")), at.clone()));
                } else if let Err(e) = phai_ui::theme::declarations_style(decls) {
                    out.push((format!("{} {st}: {}", c.id, e.message), at.clone()));
                }
            }
            for (e, h) in &c.events {
                if crate::events::find(c.kind, e).is_none() {
                    out.push((format!("a {} has no event {e}", c.kind.name()), at.clone()));
                }
                if !is_snake(h) || KEYWORDS.contains(&h.as_str()) {
                    out.push((format!("handler {h:?}: snake_case, not a Rust keyword"), Some(h.clone())));
                }
            }
            for (name, v) in &c.more {
                match crate::props::find(c.kind, name) {
                    None => out.push((format!("unknown field `{name}` - not a property of a {}", c.kind.name()), Some(format!("{LAST}{name} =")))),
                    Some(s) => {
                        if let Some(e) = crate::props::check(s, v) {
                            out.push((format!("{}: {e}", c.id), at.clone()));
                        }
                    }
                }
            }
            if c.kind == Kind::ContextMenu {
                let items = c.context_items();
                for id in items.iter().flat_map(|it| it.all()).filter_map(|it| it.id.as_ref()) {
                    if !is_snake(id) || KEYWORDS.contains(&id.as_str()) {
                        out.push((format!("{}: item {id:?} - its name and method: snake_case, not a Rust keyword", c.id), Some(id.clone())));
                    }
                }
            }
            if let Some(m) = &c.context_menu {
                if !self.control.iter().any(|x| x.kind == Kind::ContextMenu && &x.id == m) {
                    out.push((format!("{}: no context menu {m}", c.id), at.clone()));
                }
            }
            // on Phai OS a slider shows its icon at its left too (Look 2)
            out.extend(wrong("image", c.image.is_none() || c.kind == Kind::Picture || (phai && matches!(c.kind, Kind::Button | Kind::Tabs | Kind::Slider | Kind::Label))));
            out.extend(wrong("cols", c.cols.is_none() || c.kind == Kind::Table));
            out.extend(wrong("columns", c.columns.is_empty() || matches!(c.kind, Kind::List | Kind::Grid)));
            out.extend(wrong("column_props", c.column_props.is_empty() || c.kind == Kind::Grid));
            out.extend(wrong("series_props", c.series_props.is_empty() || c.kind == Kind::Chart));
            for (k, p) in c.series_props.iter().enumerate() {
                for name in p.keys() {
                    if !phai_chart::style::STYLE_NAMES.iter().any(|(n, _)| n == name) {
                        out.push((format!("{}: series {} has no setting {name} - {}", c.id, k + 1, phai_chart::style::STYLE_NAMES.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")), Some(format!("{name} ="))));
                    }
                }
            }
            out.extend(wrong("tabs", c.tabs.is_empty() || c.kind == Kind::Tabs));
            out.extend(wrong("bind", c.bind.is_none() || matches!(c.kind, Kind::Grid | Kind::BindingSource)));
            out.extend(wrong("bind_action", c.bind_action.is_none() || c.kind == Kind::Button));
            if let Some(b) = &c.bind {
                if b.table.is_empty() || b.columns.is_empty() {
                    out.push((format!("{}: bind needs a table and its columns", c.id), at.clone()));
                }
                if c.kind == Kind::Grid && b.columns.len() != c.columns.len() {
                    out.push((format!("{}: bind has {} columns, the grid {}", c.id, b.columns.len(), c.columns.len()), at.clone()));
                }
                if let Some(k) = b.keys.iter().find(|k| !b.columns.contains(k)) {
                    out.push((format!("{}: the key {k} is not among the bound columns", c.id), at.clone()));
                }
            }
            if c.kind == Kind::UserControl && !c.word("control_type").is_some_and(is_pascal) {
                out.push((format!("{}: control_type - the user control's name, PascalCase, like AddressBox", c.id), Some("control_type".into())));
            }
            if let Some(d) = c.word("data_binding") {
                // `source.column`: a binding source on this form, a column it has.
                let source = d.split_once('.').and_then(|(s, col)| self.control.iter().find(|x| x.id == s && x.kind == Kind::BindingSource).map(|x| (x, col)));
                match source {
                    None => out.push((format!("{}: data_binding {d:?} - a binding source's id, a dot, then a column", c.id), at.clone())),
                    Some((s, col)) => {
                        let cols = s.data_columns();
                        if col.is_empty() || (s.bind.is_some() && !cols.iter().any(|x| x == col)) {
                            out.push((format!("{}: {} has no column {col:?}", c.id, s.id), at.clone()));
                        }
                    }
                }
            }
            if let Some(d) = c.word("master_detail") {
                if self.master_detail(c).is_none() {
                    out.push((format!("{}: master_detail {d:?} - another grid's id, a dot, its key column, then = and this grid's column (orders.id = order_id)", c.id), at.clone()));
                }
            }
            if let Some(a) = &c.bind_action {
                let ok = a.split_once(':').is_some_and(|(g, what)| matches!(what, "save" | "reload") && self.control.iter().any(|x| x.id == g && x.bind.is_some()));
                if !ok {
                    out.push((format!("{}: bind_action {a:?} - a bound grid's id, then :save or :reload", c.id), at.clone()));
                }
            }
            out.extend(wrong("parts", c.parts.is_empty() || c.kind == Kind::Statusbar));
            out.extend(wrong("password", c.password.is_none() || c.kind == Kind::Edit));
            out.extend(wrong("checked", c.checked.is_none() || matches!(c.kind, Kind::Checkbox | Kind::Radio)));
            out.extend(wrong("group", c.group.is_none() || c.kind == Kind::Radio));
            let ranged = matches!(c.kind, Kind::Number | Kind::Progress | Kind::Slider);
            out.extend(wrong("min", c.min.is_none() || ranged));
            out.extend(wrong("max", c.max.is_none() || ranged));
            out.extend(wrong("value", c.value.is_none() || ranged || c.kind == Kind::Timer));
            if ranged && c.min.unwrap_or(0) > c.max.unwrap_or(100) {
                out.push((format!("{}: min is more than max", c.id), at.clone()));
            }
            for (field, v) in [("back_color", &c.back_color), ("fore_color", &c.fore_color), ("border_color", &c.border_color)] {
                if let Some(v) = v {
                    if phai_ui::theme::parse_color(v).is_none() && !phai_ui::theme::is_var_color(v) {
                        out.push((format!("{field} {v:?} is not a colour - #rrggbb, rgb(...), a CSS name or var(--name)"), at.clone()));
                    }
                }
            }
            if c.radius.is_some_and(|r| !(0..=50).contains(&r)) {
                out.push((format!("{}: radius 0 to 50", c.id), at.clone()));
            }
            if let Some(e) = c.kind.event() {
                for (name, v) in [("on_click", &c.on_click), ("on_change", &c.on_change), ("on_select", &c.on_select), ("on_tick", &c.on_tick)] {
                    if v.is_some() && name != e {
                        out.push((format!("a {} has {e}, not {name}", c.kind.name()), at.clone()));
                    }
                }
            } else if c.kind == Kind::Label && crate::surface::is_phai(self) && c.on_change.is_none() && c.on_select.is_none() {
                // a label of a form for Phai may have a Click (Word's status bar's word count opens จำนวนคำ); a Windows
                // label has none yet (its STATIC would need SS_NOTIFY)
            } else if c.on_click.is_some() || c.on_change.is_some() || c.on_select.is_some() {
                out.push((format!("a {} has no events", c.kind.name()), at.clone()));
            }
        }
        // a command may be in several menus (the menu bar's ตอบกลับ and a right-click menu's): one id,
        // one method; twice in one menu, or the id of a control that is not a handler, is still refused
        let mut menu_ids = std::collections::HashSet::new();
        for m in &self.menu {
            let mut in_this = std::collections::HashSet::new();
            for it in m.all_items() {
                if it.separator || !it.items.is_empty() {
                    continue;
                }
                // a form for Phai OS names Phai's icons (phai-os assets/icons), not phai-ui's glyphs
                if let (Some(g), false) = (&it.glyph, crate::surface::is_phai(self)) {
                    if phai_ui::glyph::by_name(g).is_none() {
                        out.push((format!("glyph {g:?} is not one phai-ui knows (its names: phai_ui::glyph::NAMES)"), Some(g.clone())));
                    }
                }
                match (&it.id, &it.label) {
                    (Some(id), Some(_)) => {
                        if !is_snake(id) || KEYWORDS.contains(&id.as_str()) {
                            out.push((format!("menu id {id:?}: snake_case, not a Rust keyword"), Some(format!("id = \"{id}\""))));
                        }
                        let again = !in_this.insert(id.clone());
                        let other = !menu_ids.contains(id) && !ids.insert(id.clone()) && !handlers.contains(id);
                        if again || other {
                            out.push((format!("two things are called {id:?}"), Some(format!("id = \"{id}\""))));
                        }
                        menu_ids.insert(id.clone());
                    }
                    // words alone: a heading over the items that follow (Word's ตัวแบ่ง: ตัวแบ่งหน้า, ตัวแบ่งส่วน)
                    (None, Some(l)) if !l.trim().is_empty() => {}
                    _ => out.push((format!("a menu item in {:?} needs an id and a label (or a label alone: a heading)", m.label), Some(m.label.clone()))),
                }
            }
        }
        for t in self.toolbar.iter().filter(|t| !t.separator) {
            if phai_ui::glyph::by_name(&t.glyph).is_none() {
                out.push((format!("glyph {:?} is not one phai-ui knows (its names: phai_ui::glyph::NAMES)", t.glyph), Some(t.glyph.clone())));
            }
            if !is_snake(&t.id) {
                out.push((format!("toolbar id {:?}: snake_case", t.id), Some(t.id.clone())));
            }
        }
        out
    }

    /// An id for a new control of `kind`: `button1`, `button2`...
    pub fn next_id(&self, kind: Kind) -> String {
        (1..).map(|n| format!("{}{n}", kind.name())).find(|id| self.control.iter().all(|c| &c.id != id)).unwrap()
    }

    /// Every handler the form names, in order, once each: menu and toolbar ids, then controls'.
    pub fn handlers(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut add = |s: &str| {
            if !out.iter().any(|x| x == s) {
                out.push(s.to_string());
            }
        };
        for m in &self.menu {
            for it in m.all_items() {
                if let Some(id) = &it.id {
                    add(id);
                }
            }
        }
        for t in self.toolbar.iter().filter(|t| !t.separator) {
            add(&t.id);
        }
        for c in &self.control {
            if let Some(h) = c.handler() {
                add(h);
            }
            if c.kind == Kind::ContextMenu {
                for (id, _) in c.menu_items().into_iter().filter(|(id, _)| !id.is_empty()) {
                    add(&id);
                }
            }
        }
        out
    }

    /// The controls' looks in their states as CSS - `#ok:hover { background: #e0f2fe; }` - for
    /// `phai_ui::theme::set_state_rules`.
    pub fn state_css(&self) -> String {
        let mut out = String::new();
        for c in &self.control {
            for (st, decls) in &c.states {
                if !decls.trim().is_empty() {
                    out.push_str(&format!("#{}:{st} {{ {} }}\n", c.id, decls.trim()));
                }
            }
        }
        out
    }

    /// The methods the events table's events name - the controls' and the form's - each once, with
    /// what it is given; in form order.
    pub fn event_methods(&self) -> Vec<(String, crate::events::Args)> {
        let mut out: Vec<(String, crate::events::Args)> = Vec::new();
        let mut add = |h: &str, a| {
            if !out.iter().any(|(x, _)| x == h) {
                out.push((h.to_string(), a));
            }
        };
        for (e, h) in &self.form.events {
            if let Some(s) = crate::events::find_form(e) {
                add(h, s.args);
            }
        }
        for c in &self.control {
            for (e, h) in &c.events {
                if let Some(s) = crate::events::find(c.kind, e) {
                    add(h, s.args);
                }
            }
        }
        // The menus' and their items', the toolbar's buttons'.
        for m in &self.menu {
            for (e, h) in &m.events {
                if let Some(s) = crate::events::find_in(crate::events::MENU, e) {
                    add(h, s.args);
                }
            }
            for it in m.all_items() {
                for (e, h) in &it.events {
                    if let Some(s) = crate::events::find_in(crate::events::MENU_ITEM, e) {
                        add(h, s.args);
                    }
                }
            }
        }
        for t in &self.toolbar {
            for (e, h) in &t.events {
                if let Some(s) = crate::events::find_in(crate::events::TOOL, e) {
                    add(h, s.args);
                }
            }
        }
        out
    }

    /// The container a control lies in: the smallest group, tabs, flow or table, not docked,
    /// whose rectangle holds the control's - if any.
    pub fn container_of(&self, i: usize) -> Option<usize> {
        let c = self.control.get(i)?;
        if c.dock.as_deref().is_some_and(|d| d != "none") || c.kind.is_component() {
            return None;
        }
        let [x, y, w, h] = c.rect();
        self.control
            .iter()
            .enumerate()
            .filter(|(j, p)| *j != i && matches!(p.kind, Kind::Group | Kind::Tabs | Kind::Flow | Kind::Table | Kind::Panel | Kind::Split) && p.dock.as_deref().is_none_or(|d| d == "none"))
            .filter(|(_, p)| {
                let [px, py, pw, ph] = p.rect();
                x >= px && y >= py && x + w <= px + pw && y + h <= py + ph && (pw, ph) != (w, h)
            })
            .min_by_key(|(_, p)| {
                let [_, _, pw, ph] = p.rect();
                pw as i64 * ph as i64
            })
            .map(|(j, _)| j)
    }

    /// The controls a flow or table panel lays out: those it directly holds, in the form's order.
    pub fn arranged_in(&self, panel: usize) -> Vec<usize> {
        (0..self.control.len()).filter(|i| self.container_of(*i) == Some(panel)).collect()
    }

    /// Every English sentence the form shows, for the project's Thai table and its test.
    pub fn texts(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut add = |s: &str| {
            if !s.is_empty() && !out.iter().any(|x| x == s) {
                out.push(s.to_string());
            }
        };
        add(&self.form.title);
        for m in &self.menu {
            add(&m.label);
            for it in m.all_items() {
                if let Some(l) = &it.label {
                    add(l);
                }
            }
        }
        for t in self.toolbar.iter().filter(|t| !t.label.is_empty()) {
            add(&t.label);
        }
        for c in &self.control {
            if !matches!(c.kind, Kind::Edit | Kind::Masked) {
                if let Some(t) = &c.text {
                    add(t);
                }
            }
            // A context menu's items are `method | label`: the label is the words.
            if c.kind == Kind::Chart {
                // a chart's headings, one name at a time; its rows are values
                phai_chart::Data::parse(&c.items.join("\n")).headers.iter().for_each(|s| add(s));
            } else if c.kind == Kind::ContextMenu {
                c.context_items().iter().flat_map(|it| it.all()).filter_map(|it| it.label.as_deref()).for_each(&mut add);
            } else {
                c.items.iter().for_each(|s| add(s));
            }
            // A bound grid's headings that are its table's own column names are shown as they are,
            // not translated; one renamed in the form is a sentence like any other.
            c.columns.iter().enumerate().filter(|(i, (s, _))| c.bind.as_ref().is_none_or(|b| b.columns.get(*i) != Some(s))).for_each(|(_, (s, _))| add(s));
            c.tabs.iter().for_each(|s| add(s));
            for s in crate::props::of_kind(c.kind).filter(|s| s.ty == crate::props::Ty::Words) {
                if let Some(w) = c.word(s.name) {
                    add(w);
                }
            }
            // a chart's series' own names in its legend
            c.series_props.iter().filter_map(|p| p.get("legend_text")).for_each(|s| add(s));
        }
        out
    }
}

/// `MainWindow` -> `main_window`.
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// A form with Windows line ends reads as the same form: no `\r` in a many-line text.
    #[test]
    fn a_form_with_windows_line_ends_is_the_same_form() {
        let src = "format = 1\n[form]\nname = \"Main\"\ntitle = \"T\"\nsize = [480, 320]\n\n[[control]]\nkind = \"label\"\nid = \"l\"\nbounds = [1, 1, 100, 40]\ntext = \"\"\"a\nb\\r\"\"\"\n";
        let lf = super::FormFile::parse(src).unwrap();
        let crlf = super::FormFile::parse(&src.replace('\n', "\r\n")).unwrap();
        assert_eq!(crlf.control[0].text.as_deref(), Some("a\nb\r"), "a written \\r stays");
        assert_eq!(lf.control[0].text, crlf.control[0].text);
    }

    #[test]
    fn trees_pictures_and_timers_are_read_and_written() {
        let src = "format = 1
[form]
name = \"Main\"
title = \"T\"
size = [480, 320]

[[control]]
kind = \"tree\"
id = \"places\"
bounds = [11, 45, 200, 200]
items = [\"Thailand\", \"  Bangkok\"]
on_select = \"place_chosen\"

[[control]]
kind = \"picture\"
id = \"logo\"
bounds = [230, 45, 160, 120]
image = \"logo.png\"

[[control]]
kind = \"timer\"
id = \"clock\"
value = 1000
on_tick = \"clock_ticked\"
";
        let f = FormFile::parse(src).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(f.control[0].items, ["Thailand", "  Bangkok"], "a tree keeps its indent");
        assert_eq!(f.control[2].handler(), Some("clock_ticked"));
        assert_eq!(FormFile::parse(&f.to_toml()).unwrap_or_else(|e| panic!("{e:?}")), f);
    }

    use super::*;

    pub const EXAMPLE: &str = include_str!("../../../apps/sample/src/main_window.phf");

    #[test]
    fn the_example_form_reads_and_writes_back_the_same() {
        let f = FormFile::parse(EXAMPLE).unwrap();
        assert_eq!(f.form.name, "MainWindow");
        assert!(f.control.iter().any(|c| c.kind == Kind::List));
        let again = FormFile::parse(&f.to_toml()).unwrap();
        assert_eq!(again, f, "saving loses nothing");
    }

    #[test]
    fn mistakes_are_errors_on_their_line() {
        let base = "format = 1\n[form]\nname = \"Main\"\ntitle = \"x\"\nsize = [300, 200]\n";
        let err = |extra: &str| FormFile::parse(&format!("{base}{extra}")).unwrap_err();
        let e = err("[[control]]\nkind = \"button\"\nid = \"ok\"\nbounds = [1, 2, 3, 4]\ncolour = \"red\"\n");
        assert_eq!(e.line, 10, "{e}");
        assert!(e.message.contains("colour"), "{e}");
        let e = err("[[control]]\nkind = \"knob\"\nid = \"k\"\nbounds = [1, 2, 3, 4]\n");
        assert!(e.message.contains("knob"), "{e}");
        let e = err("[[control]]\nkind = \"label\"\nid = \"a\"\nbounds = [1, 2, 3, 4]\n[[control]]\nkind = \"label\"\nid = \"a\"\nbounds = [1, 2, 3, 4]\n");
        assert!(e.message.contains("two controls"), "{e}");
        assert_eq!(e.line, 12, "the second one is the mistake");
        let e = err("[[control]]\nkind = \"label\"\nid = \"fn\"\nbounds = [1, 2, 3, 4]\n");
        assert!(e.message.contains("keyword"), "{e}");
        let e = err("[[control]]\nkind = \"label\"\nid = \"a\"\nbounds = [1, 2, 3, 4]\non_click = \"go\"\n");
        assert!(e.message.contains("no events"), "{e}");
        let e = err("[[control]]\nkind = \"edit\"\nid = \"a\"\nbounds = [1, 2, 3, 4]\nanchor = \"middle\"\n");
        assert!(e.message.contains("middle"), "{e}");
        let e = err("[[control]]\nkind = \"edit\"\nid = \"a\"\n");
        assert!(e.message.contains("bounds"), "{e}");
    }

    #[test]
    fn anchors_read_and_write() {
        assert_eq!(parse_anchor(None).unwrap(), Anchors { left: true, top: true, right: false, bottom: false });
        let a = parse_anchor(Some("right bottom")).unwrap();
        assert_eq!(anchor_text(a).as_deref(), Some("right bottom"));
        assert_eq!(anchor_text(parse_anchor(Some("left top")).unwrap()), None, "the default is not written");
        assert_eq!(anchor_text(parse_anchor(Some("all")).unwrap()).as_deref(), Some("all"));
    }

    #[test]
    fn names_ids_handlers_and_texts() {
        assert_eq!(snake("MainWindow"), "main_window");
        assert_eq!(snake("Form2"), "form2");
        let mut f = FormFile::new("Main");
        f.control.push(Control::new(Kind::Button, "button1", [0, 0, 75, 23]));
        assert_eq!(f.next_id(Kind::Button), "button2");
        assert_eq!(f.next_id(Kind::Edit), "edit1");
        f.control[0].set_handler(Some("go".into()));
        assert_eq!(f.handlers(), vec!["go".to_string()]);
        assert!(f.texts().contains(&"Button".to_string()));
    }

    #[test]
    fn big_fonts_for_wall_screens() {
        let form = |pt: i32| format!("format = 1
[form]
name = \"Main\"
title = \"T\"
size = [480, 320]

[[control]]
kind = \"label\"
id = \"big\"
text = \"270\"
bounds = [0, 0, 400, 200]
font_size = {pt}
");
        // A wrong size is refused when the form is read, with its line.
        let read = |pt: i32| crate::FormFile::parse(&form(pt)).map(|_| ()).map_err(|e| e.message);
        assert_eq!(read(110), Ok(()));
        assert_eq!(read(200), Ok(()));
        assert_eq!(read(201), Err("big: font_size 6 to 200 points".to_string()));
        assert!(read(5).is_err());
    }

    #[test]
    fn a_controls_own_colours_are_css_and_checked() {
        let mut c = Control::new(Kind::Button, "ok", [0, 0, 75, 23]);
        assert_eq!(c.own_css(), None);
        c.back_color = Some("#12855f".into());
        c.fore_color = Some("white".into());
        c.radius = Some(6);
        c.bold = Some(true);
        assert_eq!(c.own_css().as_deref(), Some("background: #12855f; color: white; border-radius: 6px; font-weight: bold"));
        let mut f = FormFile::new("Main");
        f.control.push(c.clone());
        assert!(f.check().is_empty(), "{:?}", f.check());
        f.control[0].back_color = Some("blurple".into());
        assert!(f.check()[0].0.contains("blurple"));
        f.control[0].back_color = None;
        f.control[0].min = Some(1);
        assert!(f.check()[0].0.contains("min"), "a button has no range");
        let mut n = Control::new(Kind::Number, "count", [0, 0, 80, 23]);
        n.min = Some(10);
        n.max = Some(5);
        f.control = vec![n];
        assert!(f.check()[0].0.contains("more than max"));
    }

    /// A control called as the window's own field (`font`: Windows' font, `area`: Linux' drawing
    /// area) is refused before its code is made with two fields of one name.
    #[test]
    fn a_control_is_not_called_as_the_window_s_own() {
        let src = |id: &str| format!("format = 1\n\n[form]\nname = \"Main\"\ntitle = \"Main\"\nsize = [400, 300]\n\n[[control]]\nkind = \"combo\"\nid = \"{id}\"\nbounds = [0, 0, 80, 24]\n");
        assert!(FormFile::parse(&src("font_name")).unwrap().check().is_empty());
        for id in FormFile::UI_FIELDS {
            let e = FormFile::parse(&src(id)).err().map(|e| e.message).unwrap_or_default();
            assert!(e.contains("window's own"), "{id}: {e:?}");
        }
    }

    /// A form for Phai OS may be a bar, as thin as the desktop's top bar (28); a window may not,
    /// and nothing is thinner than one row of small words.
    /// One command in two menus (the menu bar's and a right-click menu's, as Outlook's ตอบกลับ) is one id;
    /// twice in one menu, or a control's id, is still refused; the code made matches it once.
    #[test]
    fn a_command_may_be_in_two_menus() {
        let src = |second: &str| {
            format!(
                "format = 1\n\n[form]\nname = \"Main\"\ntitle = \"Main\"\nsize = [400, 300]\n\n[[menu]]\nlabel = \"edit\"\nitems = [\n  {{ id = \"reply\", label = \"ตอบกลับ\", key = \"Ctrl+R\" }},\n]\n\n[[menu]]\nlabel = \"mail_context\"\nitems = [\n{second}]\n\n[[control]]\nkind = \"button\"\nid = \"send\"\ntext = \"ส่ง\"\nbounds = [0, 0, 80, 24]\n"
            )
        };
        let two = FormFile::parse(&src("  { id = \"reply\", label = \"ตอบกลับ\" },\n  { id = \"copy_mail\", label = \"คัดลอก\" },\n")).unwrap();
        assert!(two.check().is_empty(), "{:?}", two.check());
        let code = crate::codegen::generate(&two, &crate::codegen::Options::default());
        assert_eq!(code.matches("\"reply\" => ").count(), 1, "matched once in the code made");
        let twice = FormFile::parse(&src("  { id = \"copy_mail\", label = \"คัดลอก\" },\n  { id = \"copy_mail\", label = \"คัดลอกอีก\" },\n"));
        assert_eq!(twice.map(|_| ()).map_err(|e| e.message), Err("two things are called \"copy_mail\"".to_string()), "twice in one menu");
        let control = FormFile::parse(&src("  { id = \"send\", label = \"ส่ง\" },\n"));
        assert_eq!(control.map(|_| ()).map_err(|e| e.message), Err("two things are called \"send\"".to_string()), "a control's id");
    }

    #[test]
    fn a_phai_form_may_be_a_bar() {
        let src = |platform: &str, h: i32| format!("format = 1\n\n[form]\nname = \"Topbar\"\ntitle = \"แถบบนสุด\"\nsize = [1280, {h}]\n{platform}\n");
        let phai = FormFile::parse(&src("platform = \"phai\"", 28)).unwrap();
        assert!(phai.check().iter().all(|(e, _)| !e.contains("too small")), "{:?}", phai.check());
        assert!(FormFile::parse(&src("", 28)).is_err_and(|e| e.message.contains("too small")), "a window");
        assert!(FormFile::parse(&src("platform = \"phai\"", 10)).is_err_and(|e| e.message.contains("too small")));
    }
}
