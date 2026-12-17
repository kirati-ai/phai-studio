//! The Toolbox's tools, the same on every system: what each kind is called (Thai first where Studio shows
//! Thai, through `t`), the groups Visual Studio has them in and which group a kind is in. Windows' Toolbox
//! pane (toolbox.rs) and the Form Designer's Toolbox on Linux (form_designer.rs) both show these.

use phai_form::Kind;
use phai_ui::text::t;

/// What the toolbox and the properties call a kind.
pub fn kind_label(k: Kind) -> &'static str {
    match k {
        Kind::Label => t("Label"),
        Kind::Edit => t("Text box"),
        Kind::Button => t("Button"),
        Kind::Checkbox => t("Check box"),
        Kind::Radio => t("Option"),
        Kind::Combo => t("Drop-down"),
        Kind::List => t("List"),
        Kind::Group => t("Group"),
        Kind::Tabs => t("Tabs"),
        Kind::Statusbar => t("Status bar"),
        Kind::Textarea => t("Text area"),
        Kind::Date => t("Date"),
        Kind::Number => t("Number"),
        Kind::Progress => t("Progress bar"),
        Kind::Slider => t("Slider"),
        Kind::Tree => t("Tree view"),
        Kind::Picture => t("Picture"),
        Kind::Browser => t("Web page"),
        Kind::Chart => t("Chart"),
        Kind::Timer => t("Timer"),
        Kind::Flow => t("Flow layout"),
        Kind::Table => t("Table layout"),
        Kind::Rich => t("Rich text box"),
        Kind::Grid => t("Data grid"),
        Kind::ContextMenu => t("Context menu"),
        Kind::Panel => t("Panel"),
        Kind::ListBox => t("List box"),
        Kind::CheckedList => t("Checked list box"),
        Kind::Link => t("Link label"),
        Kind::Masked => t("Masked text box"),
        Kind::Calendar => t("Month calendar"),
        Kind::OpenFile => t("Open file dialog"),
        Kind::SaveFile => t("Save file dialog"),
        Kind::FolderDialog => t("Folder dialog"),
        Kind::ColorDialog => t("Colour dialog"),
        Kind::FontDialog => t("Font dialog"),
        Kind::PrintDocument => t("Print document"),
        Kind::BindingSource => t("Binding source"),
        Kind::UserControl => t("User control"),
        Kind::ErrorProvider => t("Error provider"),
        Kind::NotifyIcon => t("Notify icon"),
        Kind::Split => t("Split container"),
    }
}

/// The groups, in Visual Studio's order: every tool, then by kind. A kind's own group is where
/// [`group_of`] puts it; every tool is in the first one too.
pub fn groups() -> [&'static str; 9] {
    [t("All controls"), t("Common controls"), t("Containers"), t("Menus and toolbars"), t("Data"), t("Components"), t("Printing"), t("Dialogs"), t("Surface and 3D")]
}

/// The group a kind is in (each is in the first, All controls, too).
pub fn group_of(k: Kind) -> usize {
    match k {
        Kind::Group | Kind::Tabs | Kind::Flow | Kind::Table | Kind::Panel | Kind::Split | Kind::UserControl => 2,
        Kind::Statusbar | Kind::ContextMenu => 3,
        Kind::Grid | Kind::BindingSource => 4,
        Kind::Timer | Kind::ErrorProvider => 5,
        Kind::PrintDocument => 6,
        Kind::OpenFile | Kind::SaveFile | Kind::FolderDialog | Kind::ColorDialog | Kind::FontDialog => 7,
        // Notify icon is with the common controls in Visual Studio too.
        _ => 1,
    }
}

