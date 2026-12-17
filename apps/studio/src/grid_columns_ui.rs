// Made by Phai Studio from grid_columns.phf - do not change this file; change the form.
// Everything here is written again on every save.

#![allow(dead_code, unused_imports, unused_variables, clippy::all)]

use phai_ui::controls;
use phai_ui::layout::{scale, unscale, Anchor, Dock, Item, Layout, Rect};
use phai_ui::text::t;
use phai_ui::theme;
use phai_ui::win::{self, wide};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{self, HFONT};
use windows::Win32::UI::WindowsAndMessaging as wm;

/// Every English sentence this window shows - for the project's Thai table and its test.
pub const TEXTS: &[&str] = &[
    "Grid Columns",
    "Column",
    "Field",
    "Add",
    "Remove",
    "Move Up",
    "Move Down",
    "Retrieve Fields",
    "Caption",
    "Field name",
    "Width",
    "Visible",
    "Alignment",
    "Left",
    "Center",
    "Right",
    "Read only",
    "Edited as",
    "Text",
    "Number",
    "Date",
    "Check box",
    "Drop-down",
    "Drop-down items",
    "Sorted",
    "No",
    "Ascending",
    "Descending",
    "A click on its heading sorts",
    "Its width can be dragged",
    "Display format",
    "Footer total",
    "None",
    "Sum",
    "Count",
    "Average",
    "Min",
    "Max",
    "Format rules",
    "Format Rules...",
    "Group the rows by this column",
    "OK",
    "Cancel",
];

const ID_COLUMN_CHOSEN: i32 = 1000;
const ID_ADD_CLICKED: i32 = 1001;
const ID_REMOVE_CLICKED: i32 = 1002;
const ID_MOVE_UP_CLICKED: i32 = 1003;
const ID_MOVE_DOWN_CLICKED: i32 = 1004;
const ID_RETRIEVE_CLICKED: i32 = 1005;
const ID_CHANGED: i32 = 1006;
const ID_FIELD_CHOSEN: i32 = 1007;
const ID_FORMAT_CHOSEN: i32 = 1008;
const ID_RULES_CLICKED: i32 = 1009;
const ID_OK_CLICKED: i32 = 1010;
const ID_CANCEL_CLICKED: i32 = 1011;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_COLUMNS: i32 = 2000;
const CONTROL_ADD: i32 = 2001;
const CONTROL_REMOVE: i32 = 2002;
const CONTROL_MOVE_UP: i32 = 2003;
const CONTROL_MOVE_DOWN: i32 = 2004;
const CONTROL_RETRIEVE: i32 = 2005;
const CONTROL_CAPTION_LABEL: i32 = 2006;
const CONTROL_CAPTION: i32 = 2007;
const CONTROL_FIELD_LABEL: i32 = 2008;
const CONTROL_FIELD: i32 = 2009;
const CONTROL_WIDTH_LABEL: i32 = 2010;
const CONTROL_WIDTH: i32 = 2011;
const CONTROL_SHOWN: i32 = 2012;
const CONTROL_ALIGN_LABEL: i32 = 2013;
const CONTROL_ALIGN: i32 = 2014;
const CONTROL_READ_ONLY: i32 = 2015;
const CONTROL_EDITOR_LABEL: i32 = 2016;
const CONTROL_EDITOR: i32 = 2017;
const CONTROL_ITEMS_LABEL: i32 = 2018;
const CONTROL_ITEMS: i32 = 2019;
const CONTROL_SORT_LABEL: i32 = 2020;
const CONTROL_SORT: i32 = 2021;
const CONTROL_ALLOW_SORT: i32 = 2022;
const CONTROL_ALLOW_SIZE: i32 = 2023;
const CONTROL_FORMAT_LABEL: i32 = 2024;
const CONTROL_FORMAT: i32 = 2025;
const CONTROL_SUMMARY_LABEL: i32 = 2026;
const CONTROL_SUMMARY: i32 = 2027;
const CONTROL_RULES_LABEL: i32 = 2028;
const CONTROL_RULES: i32 = 2029;
const CONTROL_GROUP: i32 = 2030;
const CONTROL_OK: i32 = 2031;
const CONTROL_CANCEL: i32 = 2032;

/// The window and every control in it, by the ids the form gives them.
pub struct GridColumnsUi {
    pub hwnd: HWND,
    pub font: HFONT,
    /// The ListView `columns` on this window: `ui.columns.` lists what it can do.
    /// ไทย: ListView ชื่อ columns บนหน้าต่างนี้ - พิมพ์ ui.columns. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub columns: phai_ui::ctl::ListView,
    /// The Button `add` on this window: `ui.add.` lists what it can do.
    /// ไทย: Button ชื่อ add บนหน้าต่างนี้ - พิมพ์ ui.add. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub add: phai_ui::ctl::Button,
    /// The Button `remove` on this window: `ui.remove.` lists what it can do.
    /// ไทย: Button ชื่อ remove บนหน้าต่างนี้ - พิมพ์ ui.remove. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub remove: phai_ui::ctl::Button,
    /// The Button `move_up` on this window: `ui.move_up.` lists what it can do.
    /// ไทย: Button ชื่อ move_up บนหน้าต่างนี้ - พิมพ์ ui.move_up. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub move_up: phai_ui::ctl::Button,
    /// The Button `move_down` on this window: `ui.move_down.` lists what it can do.
    /// ไทย: Button ชื่อ move_down บนหน้าต่างนี้ - พิมพ์ ui.move_down. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub move_down: phai_ui::ctl::Button,
    /// The Button `retrieve` on this window: `ui.retrieve.` lists what it can do.
    /// ไทย: Button ชื่อ retrieve บนหน้าต่างนี้ - พิมพ์ ui.retrieve. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub retrieve: phai_ui::ctl::Button,
    /// The Label `caption_label` on this window: `ui.caption_label.` lists what it can do.
    /// ไทย: Label ชื่อ caption_label บนหน้าต่างนี้ - พิมพ์ ui.caption_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub caption_label: phai_ui::ctl::Label,
    /// The TextBox `caption` on this window: `ui.caption.` lists what it can do.
    /// ไทย: TextBox ชื่อ caption บนหน้าต่างนี้ - พิมพ์ ui.caption. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub caption: phai_ui::ctl::TextBox,
    /// The Label `field_label` on this window: `ui.field_label.` lists what it can do.
    /// ไทย: Label ชื่อ field_label บนหน้าต่างนี้ - พิมพ์ ui.field_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub field_label: phai_ui::ctl::Label,
    /// The ComboBox `field` on this window: `ui.field.` lists what it can do.
    /// ไทย: ComboBox ชื่อ field บนหน้าต่างนี้ - พิมพ์ ui.field. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub field: phai_ui::ctl::ComboBox,
    /// The Label `width_label` on this window: `ui.width_label.` lists what it can do.
    /// ไทย: Label ชื่อ width_label บนหน้าต่างนี้ - พิมพ์ ui.width_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub width_label: phai_ui::ctl::Label,
    /// The TextBox `width` on this window: `ui.width.` lists what it can do.
    /// ไทย: TextBox ชื่อ width บนหน้าต่างนี้ - พิมพ์ ui.width. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub width: phai_ui::ctl::TextBox,
    /// The CheckBox `shown` on this window: `ui.shown.` lists what it can do.
    /// ไทย: CheckBox ชื่อ shown บนหน้าต่างนี้ - พิมพ์ ui.shown. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub shown: phai_ui::ctl::CheckBox,
    /// The Label `align_label` on this window: `ui.align_label.` lists what it can do.
    /// ไทย: Label ชื่อ align_label บนหน้าต่างนี้ - พิมพ์ ui.align_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub align_label: phai_ui::ctl::Label,
    /// The ComboBox `align` on this window: `ui.align.` lists what it can do.
    /// ไทย: ComboBox ชื่อ align บนหน้าต่างนี้ - พิมพ์ ui.align. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub align: phai_ui::ctl::ComboBox,
    /// The CheckBox `read_only` on this window: `ui.read_only.` lists what it can do.
    /// ไทย: CheckBox ชื่อ read_only บนหน้าต่างนี้ - พิมพ์ ui.read_only. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub read_only: phai_ui::ctl::CheckBox,
    /// The Label `editor_label` on this window: `ui.editor_label.` lists what it can do.
    /// ไทย: Label ชื่อ editor_label บนหน้าต่างนี้ - พิมพ์ ui.editor_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub editor_label: phai_ui::ctl::Label,
    /// The ComboBox `editor` on this window: `ui.editor.` lists what it can do.
    /// ไทย: ComboBox ชื่อ editor บนหน้าต่างนี้ - พิมพ์ ui.editor. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub editor: phai_ui::ctl::ComboBox,
    /// The Label `items_label` on this window: `ui.items_label.` lists what it can do.
    /// ไทย: Label ชื่อ items_label บนหน้าต่างนี้ - พิมพ์ ui.items_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub items_label: phai_ui::ctl::Label,
    /// The TextBox `items` on this window: `ui.items.` lists what it can do.
    /// ไทย: TextBox ชื่อ items บนหน้าต่างนี้ - พิมพ์ ui.items. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub items: phai_ui::ctl::TextBox,
    /// The Label `sort_label` on this window: `ui.sort_label.` lists what it can do.
    /// ไทย: Label ชื่อ sort_label บนหน้าต่างนี้ - พิมพ์ ui.sort_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub sort_label: phai_ui::ctl::Label,
    /// The ComboBox `sort` on this window: `ui.sort.` lists what it can do.
    /// ไทย: ComboBox ชื่อ sort บนหน้าต่างนี้ - พิมพ์ ui.sort. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub sort: phai_ui::ctl::ComboBox,
    /// The CheckBox `allow_sort` on this window: `ui.allow_sort.` lists what it can do.
    /// ไทย: CheckBox ชื่อ allow_sort บนหน้าต่างนี้ - พิมพ์ ui.allow_sort. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub allow_sort: phai_ui::ctl::CheckBox,
    /// The CheckBox `allow_size` on this window: `ui.allow_size.` lists what it can do.
    /// ไทย: CheckBox ชื่อ allow_size บนหน้าต่างนี้ - พิมพ์ ui.allow_size. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub allow_size: phai_ui::ctl::CheckBox,
    /// The Label `format_label` on this window: `ui.format_label.` lists what it can do.
    /// ไทย: Label ชื่อ format_label บนหน้าต่างนี้ - พิมพ์ ui.format_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub format_label: phai_ui::ctl::Label,
    /// The ComboBox `format` on this window: `ui.format.` lists what it can do.
    /// ไทย: ComboBox ชื่อ format บนหน้าต่างนี้ - พิมพ์ ui.format. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub format: phai_ui::ctl::ComboBox,
    /// The Label `summary_label` on this window: `ui.summary_label.` lists what it can do.
    /// ไทย: Label ชื่อ summary_label บนหน้าต่างนี้ - พิมพ์ ui.summary_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub summary_label: phai_ui::ctl::Label,
    /// The ComboBox `summary` on this window: `ui.summary.` lists what it can do.
    /// ไทย: ComboBox ชื่อ summary บนหน้าต่างนี้ - พิมพ์ ui.summary. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub summary: phai_ui::ctl::ComboBox,
    /// The Label `rules_label` on this window: `ui.rules_label.` lists what it can do.
    /// ไทย: Label ชื่อ rules_label บนหน้าต่างนี้ - พิมพ์ ui.rules_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub rules_label: phai_ui::ctl::Label,
    /// The Button `rules` on this window: `ui.rules.` lists what it can do.
    /// ไทย: Button ชื่อ rules บนหน้าต่างนี้ - พิมพ์ ui.rules. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub rules: phai_ui::ctl::Button,
    /// The CheckBox `group` on this window: `ui.group.` lists what it can do.
    /// ไทย: CheckBox ชื่อ group บนหน้าต่างนี้ - พิมพ์ ui.group. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub group: phai_ui::ctl::CheckBox,
    /// The Button `ok` on this window: `ui.ok.` lists what it can do.
    /// ไทย: Button ชื่อ ok บนหน้าต่างนี้ - พิมพ์ ui.ok. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub ok: phai_ui::ctl::Button,
    /// The Button `cancel` on this window: `ui.cancel.` lists what it can do.
    /// ไทย: Button ชื่อ cancel บนหน้าต่างนี้ - พิมพ์ ui.cancel. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub cancel: phai_ui::ctl::Button,
    layout: Layout,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait GridColumnsEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &GridColumnsUi) {}
    fn column_chosen(&mut self, ui: &GridColumnsUi) {}
    fn add_clicked(&mut self, ui: &GridColumnsUi) {}
    fn remove_clicked(&mut self, ui: &GridColumnsUi) {}
    fn move_up_clicked(&mut self, ui: &GridColumnsUi) {}
    fn move_down_clicked(&mut self, ui: &GridColumnsUi) {}
    fn retrieve_clicked(&mut self, ui: &GridColumnsUi) {}
    fn changed(&mut self, ui: &GridColumnsUi) {}
    fn field_chosen(&mut self, ui: &GridColumnsUi) {}
    fn format_chosen(&mut self, ui: &GridColumnsUi) {}
    fn rules_clicked(&mut self, ui: &GridColumnsUi) {}
    fn ok_clicked(&mut self, ui: &GridColumnsUi) {}
    fn cancel_clicked(&mut self, ui: &GridColumnsUi) {}
    fn closed(&mut self, ui: &GridColumnsUi) {}
    fn shown(&mut self, ui: &GridColumnsUi) {}
}

struct Host<E> {
    ui: GridColumnsUi,
    events: E,
    /// The program's main window: the program ends with it.
    main: bool,
}

impl GridColumnsUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: GridColumnsEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: GridColumnsEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: GridColumnsEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: GridColumnsEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: GridColumnsEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: GridColumnsEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: GridColumnsEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.GridColumns", Some(proc_::<E>), None);
        let title = wide(t("Grid Columns"));
        let (style, ex) = phai_ui::form::frame("sizable", false, false, true, false);
        let main = owner.is_none();
        let over = owner;
        // ShowInTaskbar = false: owned by a hidden window, which Windows gives no button.
        let owner = owner.or_else(|| Some(phai_ui::form::hidden_owner()));
        unsafe {
            // Inside an MDI container when show_mdi_child asked; a window of its own otherwise.
            let mdi_frame = phai_ui::mdi::take_next();
            let hwnd = match mdi_frame {
                Some(frame) => phai_ui::mdi::create_child(frame, &class, &title, style),
                None => wm::CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), style, wm::CW_USEDEFAULT, wm::CW_USEDEFAULT, 100, 100, owner, None, Some(win::instance()), None).unwrap_or_default(),
            };
            let ui = Self::build(hwnd);
            let mut host = Box::new(Host { ui, events, main });
            host.events.loaded(&host.ui);
            win::set_state(hwnd, host);
            win::theme_frame(hwnd);
            let style = wm::GetWindowLongW(hwnd, wm::GWL_STYLE) as u32;
            let ex = wm::GetWindowLongW(hwnd, wm::GWL_EXSTYLE) as u32;
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 924), bottom: win::px(hwnd, 520) };
            let _ = windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, wm::WINDOW_STYLE(style), false, wm::WINDOW_EX_STYLE(ex), win::dpi(hwnd) as u32);
            let _ = wm::SetWindowPos(hwnd, None, 0, 0, r.right - r.left, r.bottom - r.top, wm::SWP_NOMOVE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE);
            if mdi_frame.is_some() {
                // Windows places a child form inside its container.
            } else if let Some(o) = over {
                win::center_on(hwnd, o);
            } else {
                win::center_on_screen(hwnd);
            }
            if mdi_frame.is_some() {
                win::show(hwnd, true);
            } else {
                win::show_top(hwnd);
            }
            let _ = wm::PostMessageW(Some(hwnd), phai_ui::events::WM_SHOWN, WPARAM(0), LPARAM(0));
            // F12 in a debug build: the Live Inspector, which saves into the form.
            #[cfg(debug_assertions)]
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/grid_columns.phf")));
            hwnd
        }
    }

    fn build(hwnd: HWND) -> GridColumnsUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((924, 520));
        let columns = win::list(hwnd, CONTROL_COLUMNS, font, &[(t("Column"), 150), (t("Field"), 130)]);
        win::set_css(columns, "", "columns");
        phai_ui::props::grid_lines(columns, true);
        phai_ui::props::multi_select(columns, false);
        layout.add(columns, Item { bounds: Rect::new(12, 12, 300, 454), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: true } });
        let add = win::button(hwnd, t("Add"), CONTROL_ADD, font, false);
        win::set_css(add, "", "add");
        phai_ui::props::glyph(add, "NEW");
        layout.add(add, Item { bounds: Rect::new(318, 12, 150, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let remove = win::button(hwnd, t("Remove"), CONTROL_REMOVE, font, false);
        win::set_css(remove, "", "remove");
        phai_ui::props::glyph(remove, "DELETE");
        layout.add(remove, Item { bounds: Rect::new(318, 42, 150, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let move_up = win::button(hwnd, t("Move Up"), CONTROL_MOVE_UP, font, false);
        win::set_css(move_up, "", "move_up");
        phai_ui::props::glyph(move_up, "UP");
        layout.add(move_up, Item { bounds: Rect::new(318, 72, 150, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let move_down = win::button(hwnd, t("Move Down"), CONTROL_MOVE_DOWN, font, false);
        win::set_css(move_down, "", "move_down");
        phai_ui::props::glyph(move_down, "DOWN");
        layout.add(move_down, Item { bounds: Rect::new(318, 102, 150, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let retrieve = win::button(hwnd, t("Retrieve Fields"), CONTROL_RETRIEVE, font, false);
        win::set_css(retrieve, "", "retrieve");
        phai_ui::props::glyph(retrieve, "REFRESH");
        layout.add(retrieve, Item { bounds: Rect::new(318, 144, 150, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let caption_label = win::label(hwnd, t("Caption"), CONTROL_CAPTION_LABEL, font);
        win::set_css(caption_label, "", "caption_label");
        layout.add(caption_label, Item { bounds: Rect::new(484, 15, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let caption = win::edit(hwnd, "", CONTROL_CAPTION, font, false);
        win::set_css(caption, "", "caption");
        layout.add(caption, Item { bounds: Rect::new(620, 12, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let field_label = win::label(hwnd, t("Field name"), CONTROL_FIELD_LABEL, font);
        win::set_css(field_label, "", "field_label");
        layout.add(field_label, Item { bounds: Rect::new(484, 45, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let field = win::combo_with(hwnd, CONTROL_FIELD, font, &[], true);
        win::set_css(field, "", "field");
        layout.add(field, Item { bounds: Rect::new(620, 42, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let width_label = win::label(hwnd, t("Width"), CONTROL_WIDTH_LABEL, font);
        win::set_css(width_label, "", "width_label");
        layout.add(width_label, Item { bounds: Rect::new(484, 75, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let width = win::edit(hwnd, "", CONTROL_WIDTH, font, false);
        win::set_css(width, "", "width");
        layout.add(width, Item { bounds: Rect::new(620, 72, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let shown = win::checkbox(hwnd, t("Visible"), CONTROL_SHOWN, font, true);
        win::set_css(shown, "", "shown");
        layout.add(shown, Item { bounds: Rect::new(620, 102, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let align_label = win::label(hwnd, t("Alignment"), CONTROL_ALIGN_LABEL, font);
        win::set_css(align_label, "", "align_label");
        layout.add(align_label, Item { bounds: Rect::new(484, 135, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let align = win::combo_with(hwnd, CONTROL_ALIGN, font, &[t("Left"), t("Center"), t("Right")], false);
        win::set_css(align, "", "align");
        layout.add(align, Item { bounds: Rect::new(620, 132, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let read_only = win::checkbox(hwnd, t("Read only"), CONTROL_READ_ONLY, font, false);
        win::set_css(read_only, "", "read_only");
        layout.add(read_only, Item { bounds: Rect::new(620, 162, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let editor_label = win::label(hwnd, t("Edited as"), CONTROL_EDITOR_LABEL, font);
        win::set_css(editor_label, "", "editor_label");
        layout.add(editor_label, Item { bounds: Rect::new(484, 195, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let editor = win::combo_with(hwnd, CONTROL_EDITOR, font, &[t("Text"), t("Number"), t("Date"), t("Check box"), t("Drop-down")], false);
        win::set_css(editor, "", "editor");
        layout.add(editor, Item { bounds: Rect::new(620, 192, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let items_label = win::label(hwnd, t("Drop-down items"), CONTROL_ITEMS_LABEL, font);
        win::set_css(items_label, "", "items_label");
        layout.add(items_label, Item { bounds: Rect::new(484, 225, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let items = win::edit(hwnd, "", CONTROL_ITEMS, font, false);
        win::set_css(items, "", "items");
        layout.add(items, Item { bounds: Rect::new(620, 222, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let sort_label = win::label(hwnd, t("Sorted"), CONTROL_SORT_LABEL, font);
        win::set_css(sort_label, "", "sort_label");
        layout.add(sort_label, Item { bounds: Rect::new(484, 255, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let sort = win::combo_with(hwnd, CONTROL_SORT, font, &[t("No"), t("Ascending"), t("Descending")], false);
        win::set_css(sort, "", "sort");
        layout.add(sort, Item { bounds: Rect::new(620, 252, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let allow_sort = win::checkbox(hwnd, t("A click on its heading sorts"), CONTROL_ALLOW_SORT, font, true);
        win::set_css(allow_sort, "", "allow_sort");
        layout.add(allow_sort, Item { bounds: Rect::new(620, 282, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let allow_size = win::checkbox(hwnd, t("Its width can be dragged"), CONTROL_ALLOW_SIZE, font, true);
        win::set_css(allow_size, "", "allow_size");
        layout.add(allow_size, Item { bounds: Rect::new(620, 312, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let format_label = win::label(hwnd, t("Display format"), CONTROL_FORMAT_LABEL, font);
        win::set_css(format_label, "", "format_label");
        layout.add(format_label, Item { bounds: Rect::new(484, 345, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let format = win::combo_with(hwnd, CONTROL_FORMAT, font, &[], true);
        win::set_css(format, "", "format");
        layout.add(format, Item { bounds: Rect::new(620, 342, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let summary_label = win::label(hwnd, t("Footer total"), CONTROL_SUMMARY_LABEL, font);
        win::set_css(summary_label, "", "summary_label");
        layout.add(summary_label, Item { bounds: Rect::new(484, 375, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let summary = win::combo_with(hwnd, CONTROL_SUMMARY, font, &[t("None"), t("Sum"), t("Count"), t("Average"), t("Min"), t("Max")], false);
        win::set_css(summary, "", "summary");
        layout.add(summary, Item { bounds: Rect::new(620, 372, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let rules_label = win::label(hwnd, t("Format rules"), CONTROL_RULES_LABEL, font);
        win::set_css(rules_label, "", "rules_label");
        layout.add(rules_label, Item { bounds: Rect::new(484, 405, 130, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let rules = win::button(hwnd, t("Format Rules..."), CONTROL_RULES, font, false);
        win::set_css(rules, "", "rules");
        layout.add(rules, Item { bounds: Rect::new(620, 402, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let group = win::checkbox(hwnd, t("Group the rows by this column"), CONTROL_GROUP, font, false);
        win::set_css(group, "", "group");
        layout.add(group, Item { bounds: Rect::new(620, 432, 292, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let ok = win::button(hwnd, t("OK"), CONTROL_OK, font, false);
        win::set_css(ok, "primary", "ok");
        layout.add(ok, Item { bounds: Rect::new(726, 484, 90, 24), dock: Dock::None, anchor: Anchor { left: false, top: false, right: true, bottom: true } });
        let cancel = win::button(hwnd, t("Cancel"), CONTROL_CANCEL, font, false);
        win::set_css(cancel, "", "cancel");
        layout.add(cancel, Item { bounds: Rect::new(822, 484, 90, 24), dock: Dock::None, anchor: Anchor { left: false, top: false, right: true, bottom: true } });
        GridColumnsUi {
            hwnd,
            font,
            columns: phai_ui::ctl::ListView(columns),
            add: phai_ui::ctl::Button(add),
            remove: phai_ui::ctl::Button(remove),
            move_up: phai_ui::ctl::Button(move_up),
            move_down: phai_ui::ctl::Button(move_down),
            retrieve: phai_ui::ctl::Button(retrieve),
            caption_label: phai_ui::ctl::Label(caption_label),
            caption: phai_ui::ctl::TextBox(caption),
            field_label: phai_ui::ctl::Label(field_label),
            field: phai_ui::ctl::ComboBox(field),
            width_label: phai_ui::ctl::Label(width_label),
            width: phai_ui::ctl::TextBox(width),
            shown: phai_ui::ctl::CheckBox(shown),
            align_label: phai_ui::ctl::Label(align_label),
            align: phai_ui::ctl::ComboBox(align),
            read_only: phai_ui::ctl::CheckBox(read_only),
            editor_label: phai_ui::ctl::Label(editor_label),
            editor: phai_ui::ctl::ComboBox(editor),
            items_label: phai_ui::ctl::Label(items_label),
            items: phai_ui::ctl::TextBox(items),
            sort_label: phai_ui::ctl::Label(sort_label),
            sort: phai_ui::ctl::ComboBox(sort),
            allow_sort: phai_ui::ctl::CheckBox(allow_sort),
            allow_size: phai_ui::ctl::CheckBox(allow_size),
            format_label: phai_ui::ctl::Label(format_label),
            format: phai_ui::ctl::ComboBox(format),
            summary_label: phai_ui::ctl::Label(summary_label),
            summary: phai_ui::ctl::ComboBox(summary),
            rules_label: phai_ui::ctl::Label(rules_label),
            rules: phai_ui::ctl::Button(rules),
            group: phai_ui::ctl::CheckBox(group),
            ok: phai_ui::ctl::Button(ok),
            cancel: phai_ui::ctl::Button(cancel),
            layout,
        }
    }

    /// Closes the window, as its close box would - its FormClosing comes first.
    ///
    /// ไทย: ปิดหน้าต่าง เหมือนกดปุ่มปิด - FormClosing ทำงานก่อน
    /// Example: `ui.close();`
    pub fn close(&self) {
        unsafe {
            let _ = wm::PostMessageW(Some(self.hwnd), wm::WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }

    /// Hides the window; the program keeps running and `ui.show_window()` brings it back.
    ///
    /// ไทย: ซ่อนหน้าต่าง โปรแกรมยังทำงานอยู่ ui.show_window() เรียกกลับมาได้
    /// Example: `ui.hide();`
    pub fn hide(&self) {
        win::show(self.hwnd, false);
    }

    /// Shows the window again after `ui.hide()`.
    ///
    /// ไทย: แสดงหน้าต่างอีกครั้งหลัง ui.hide()
    /// Example: `ui.show_window();`
    pub fn show_window(&self) {
        win::show(self.hwnd, true);
    }

    /// Brings the window to the front, the keyboard on it.
    ///
    /// ไทย: ยกหน้าต่างขึ้นมาข้างหน้า ให้แป้นพิมพ์อยู่ที่มัน
    /// Example: `ui.activate();`
    pub fn activate(&self) {
        unsafe {
            let _ = wm::SetForegroundWindow(self.hwnd);
        }
    }

    /// A message box with the buttons and the icon you choose, its title `caption`; the button
    /// pressed comes back - DialogResult::Yes, No, Ok, Cancel... For a plain notice `ui.alert` is
    /// shorter, for Yes or No `ui.confirm`.
    ///
    /// ไทย: กล่องข้อความที่เลือกปุ่มและไอคอนเองได้ หัวเรื่องคือ caption ได้ปุ่มที่ถูกกดกลับมา (DialogResult::Yes, No, Ok, Cancel...) - แค่แจ้งเฉย ๆ ใช้ ui.alert สั้นกว่า ถามใช่/ไม่ใช่ใช้ ui.confirm
    /// Example: `if ui.message_box("Delete it?", "Files", MessageBoxButtons::YesNo, MessageBoxIcon::Question) == DialogResult::Yes { ... }`
    pub fn message_box(&self, text: &str, caption: &str, buttons: phai_ui::form::MessageBoxButtons, icon: phai_ui::form::MessageBoxIcon) -> phai_ui::form::DialogResult {
        phai_ui::form::message_box(self.hwnd, text, caption, buttons, icon)
    }

    /// Shows a message with an OK button and waits until it is pressed; the title is the
    /// window's - as JavaScript's alert.
    ///
    /// ไทย: แสดงข้อความพร้อมปุ่ม OK แล้วรอจนกด หัวเรื่องเป็นชื่อหน้าต่าง - เหมือน alert ของ JavaScript
    /// Example: `ui.alert("Saved");`
    pub fn alert(&self, text: &str) {
        phai_ui::form::message_box(self.hwnd, text, &self.title(), phai_ui::form::MessageBoxButtons::Ok, phai_ui::form::MessageBoxIcon::Information);
    }

    /// Asks a question with Yes and No buttons: `true` when Yes is pressed - as JavaScript's
    /// confirm.
    ///
    /// ไทย: ถามคำถามที่มีปุ่ม Yes กับ No ได้ true เมื่อกด Yes - เหมือน confirm ของ JavaScript
    /// Example: `if ui.confirm("Delete it?") { ... }`
    pub fn confirm(&self, text: &str) -> bool {
        phai_ui::form::message_box(self.hwnd, text, &self.title(), phai_ui::form::MessageBoxButtons::YesNo, phai_ui::form::MessageBoxIcon::Question) == phai_ui::form::DialogResult::Yes
    }

    /// Asks for words in a small window with a box to type in: what was typed, or `None` when
    /// Cancel is pressed; `default` is in the box at first - as JavaScript's prompt.
    ///
    /// ไทย: ถามให้พิมพ์ในหน้าต่างเล็ก ได้สิ่งที่พิมพ์ หรือ None เมื่อกด Cancel - default คือคำที่ใส่ไว้ให้ก่อน เหมือน prompt ของ JavaScript
    /// Example: `if let Some(name) = ui.prompt("Your name?", "") { ui.alert(&name); }`
    pub fn prompt(&self, prompt: &str, default: &str) -> Option<String> {
        phai_ui::dialogs::ask_fields(Some(self.hwnd), &self.title(), &[phai_ui::dialogs::Field::Text(prompt, default)]).and_then(|a| a.into_iter().next())
    }

    /// Lets the user choose a file to open: its path, or `None` when Cancel is pressed. The
    /// filter is name|pattern - empty for every file.
    ///
    /// ไทย: ให้ผู้ใช้เลือกไฟล์ที่จะเปิด ได้ที่อยู่ไฟล์ หรือ None เมื่อกด Cancel - filter เขียนแบบ ชื่อ|รูปแบบ ว่างไว้คือทุกไฟล์
    /// Example: `if let Some(path) = ui.open_file("Text files|*.txt") { ... }`
    pub fn open_file(&self, filter: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::OpenFileDialog::new(self.hwnd, "", filter, "", "", false).show_dialog()
    }

    /// Lets the user choose where to save a file: its path, or `None` when Cancel is pressed;
    /// `name` is the file name offered at first.
    ///
    /// ไทย: ให้ผู้ใช้เลือกว่าจะบันทึกไฟล์ที่ไหน ได้ที่อยู่ไฟล์ หรือ None เมื่อกด Cancel - name คือชื่อไฟล์ที่เสนอให้ก่อน
    /// Example: `if let Some(path) = ui.save_file("Text files|*.txt", "notes.txt") { ... }`
    pub fn save_file(&self, filter: &str, name: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::SaveFileDialog::new(self.hwnd, "", filter, "", "").show_dialog_named(name)
    }

    /// Lets the user choose a folder: its path, or `None` when Cancel is pressed.
    ///
    /// ไทย: ให้ผู้ใช้เลือกโฟลเดอร์ ได้ที่อยู่โฟลเดอร์ หรือ None เมื่อกด Cancel
    /// Example: `if let Some(folder) = ui.choose_folder() { ... }`
    pub fn choose_folder(&self) -> Option<std::path::PathBuf> {
        phai_ui::components::FolderBrowserDialog::new(self.hwnd, "", "").show_dialog()
    }

    /// Moves the window to the middle of the screen.
    ///
    /// ไทย: ย้ายหน้าต่างไปกลางจอ
    /// Example: `ui.center_to_screen();`
    pub fn center_to_screen(&self) {
        win::center_on_screen(self.hwnd);
    }

    /// The words in the window's title bar.
    ///
    /// ไทย: ข้อความบนแถบชื่อหน้าต่าง
    /// Example: `let t = ui.title();`
    pub fn title(&self) -> String {
        win::text_of(self.hwnd)
    }

    /// Changes the words in the window's title bar.
    ///
    /// ไทย: เปลี่ยนข้อความบนแถบชื่อหน้าต่าง
    /// Example: `ui.set_title("Score book - 2026");`
    pub fn set_title(&self, s: &str) {
        win::set_text(self.hwnd, s);
    }

    /// A handle other threads use to run work on this window's thread - [`Self::begin_invoke`].
    pub fn invoker(&self) -> phai_ui::invoke::Invoker {
        phai_ui::invoke::Invoker::new(self.hwnd)
    }

    /// From any thread: `f` runs on the window's thread with the program's GridColumns and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
    pub fn begin_invoke<E: GridColumnsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &GridColumnsUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<GridColumnsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: GridColumnsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &GridColumnsUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<GridColumnsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("Grid Columns"));
        win::set_text(self.add, t("Add"));
        win::set_text(self.remove, t("Remove"));
        win::set_text(self.move_up, t("Move Up"));
        win::set_text(self.move_down, t("Move Down"));
        win::set_text(self.retrieve, t("Retrieve Fields"));
        win::set_text(self.caption_label, t("Caption"));
        win::set_text(self.field_label, t("Field name"));
        win::set_text(self.width_label, t("Width"));
        win::set_text(self.shown, t("Visible"));
        win::set_text(self.align_label, t("Alignment"));
        win::set_text(self.read_only, t("Read only"));
        win::set_text(self.editor_label, t("Edited as"));
        win::set_text(self.items_label, t("Drop-down items"));
        win::set_text(self.sort_label, t("Sorted"));
        win::set_text(self.allow_sort, t("A click on its heading sorts"));
        win::set_text(self.allow_size, t("Its width can be dragged"));
        win::set_text(self.format_label, t("Display format"));
        win::set_text(self.summary_label, t("Footer total"));
        win::set_text(self.rules_label, t("Format rules"));
        win::set_text(self.rules, t("Format Rules..."));
        win::set_text(self.group, t("Group the rows by this column"));
        win::set_text(self.ok, t("OK"));
        win::set_text(self.cancel, t("Cancel"));
    }
}

extern "system" fn proc_<E: GridColumnsEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == wm::WM_GETMINMAXINFO {
        phai_ui::form::min_max(hwnd, l, Some((760, 520)), None, false);
        return LRESULT(0);
    }
    let Some(host) = (unsafe { win::state::<Host<E>>(hwnd) }) else { return win::def(hwnd, msg, w, l) };
    match msg {
        wm::WM_SIZE => {
            host.ui.layout.apply(hwnd);
            LRESULT(0)
        }
        wm::WM_COMMAND => {
            let (id, code) = (win::loword(w.0) as i32, win::hiword(w.0));
            let Host { ui, events, .. } = host;
            match id {
                1 => phai_ui::form::click(ui.ok.hwnd()), // Enter: AcceptButton
                2 => phai_ui::form::click(ui.cancel.hwnd()), // Escape: CancelButton
                CONTROL_ADD if code == 0 => events.add_clicked(ui),
                CONTROL_REMOVE if code == 0 => events.remove_clicked(ui),
                CONTROL_MOVE_UP if code == 0 => events.move_up_clicked(ui),
                CONTROL_MOVE_DOWN if code == 0 => events.move_down_clicked(ui),
                CONTROL_RETRIEVE if code == 0 => events.retrieve_clicked(ui),
                CONTROL_CAPTION if code == 0x0300 => events.changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_FIELD if code == 1 => events.field_chosen(ui), // CBN_SELCHANGE
                CONTROL_FIELD if code == 5 => events.changed(ui), // CBN_EDITCHANGE
                CONTROL_WIDTH if code == 0x0300 => events.changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_SHOWN if code == 0 => events.changed(ui),
                CONTROL_ALIGN if code == 1 => events.changed(ui), // CBN_SELCHANGE
                CONTROL_READ_ONLY if code == 0 => events.changed(ui),
                CONTROL_EDITOR if code == 1 => events.changed(ui), // CBN_SELCHANGE
                CONTROL_ITEMS if code == 0x0300 => events.changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_SORT if code == 1 => events.changed(ui), // CBN_SELCHANGE
                CONTROL_ALLOW_SORT if code == 0 => events.changed(ui),
                CONTROL_ALLOW_SIZE if code == 0 => events.changed(ui),
                CONTROL_FORMAT if code == 1 => events.format_chosen(ui), // CBN_SELCHANGE
                CONTROL_FORMAT if code == 5 => events.changed(ui), // CBN_EDITCHANGE
                CONTROL_SUMMARY if code == 1 => events.changed(ui), // CBN_SELCHANGE
                CONTROL_RULES if code == 0 => events.rules_clicked(ui),
                CONTROL_GROUP if code == 0 => events.changed(ui),
                CONTROL_OK if code == 0 => events.ok_clicked(ui),
                CONTROL_CANCEL if code == 0 => events.cancel_clicked(ui),
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_NOTIFY => {
            use windows::Win32::UI::Controls as cc;
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            let Host { ui, events, .. } = host;
            if hdr.idFrom == CONTROL_COLUMNS as usize && hdr.code == cc::LVN_ITEMCHANGED {
                let it = unsafe { &*(l.0 as *const cc::NMLISTVIEW) };
                if it.uNewState & cc::LVIS_SELECTED.0 != 0 && it.uOldState & cc::LVIS_SELECTED.0 == 0 {
                    events.column_chosen(ui);
                }
            }
            win::def(hwnd, msg, w, l)
        }
        phai_ui::events::WM_SHOWN => {
            host.events.shown(&host.ui);
            LRESULT(0)
        }
        phai_ui::invoke::WM_INVOKE => {
            // Work handed over from another thread (begin_invoke, invoke).
            LRESULT(unsafe { phai_ui::invoke::run(l, &mut host.events, &host.ui) })
        }
        0x02E0 => {
            // WM_DPICHANGED: the window, its font and its icons at the new scale.
            let r = unsafe { &*(l.0 as *const RECT) };
            unsafe {
                let _ = wm::SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, wm::SWP_NOZORDER | wm::SWP_NOACTIVATE);
                let _ = Gdi::DeleteObject(host.ui.font.into());
            }
            host.ui.font = win::font(hwnd, 0, false);
            win::set_font_all(hwnd, host.ui.font);
            win::retheme(hwnd);
            host.ui.layout.apply(hwnd);
            LRESULT(0)
        }
        wm::WM_DESTROY => {
            host.events.closed(&host.ui);
            // The program ends with its main window; a window shown over another only closes.
            if host.main {
                unsafe { wm::PostQuitMessage(0) };
            }
            LRESULT(0)
        }
        wm::WM_NCDESTROY => {
            if let Some(host) = unsafe { win::take_state::<Host<E>>(hwnd) } {
                unsafe {
                    let _ = Gdi::DeleteObject(host.ui.font.into());
                }
                // Given back to show_dialog_for, when it asked.
                phai_ui::form::keep(hwnd, Box::new(host.events));
            }
            win::def(hwnd, msg, w, l)
        }
        _ => win::def(hwnd, msg, w, l),
    }
}
