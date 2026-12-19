//! The properties a form and its controls have beyond the few the model names itself - WinForms'
//! ReadOnly, MaxLength, AcceptButton, FormBorderStyle and the rest - in one table. The file keeps
//! them as plain `name = value` lines; the Properties pane shows a row for each that a control's
//! kind has, in its category, with its default when it is not set; the checker knows which
//! belong where; the generated code and the designer's canvas call the same `phai_ui::props`
//! function for each, so what is designed is what runs.

use crate::model::Kind;

/// What a value is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ty {
    Bool,
    /// A whole number in this range.
    Int(i32, i32),
    /// Words as they are: a file, a format.
    Text,
    /// A sentence the program shows: translated, in the Thai table.
    Words,
    /// One of these.
    Choice(&'static [&'static str]),
    /// A colour as CSS writes it.
    Color,
    /// A button of this form, by its id.
    Button,
    /// Two numbers, "w, h" - kept as `[w, h]`.
    Size,
    /// A day, `2026-11-19`.
    Date,
}

/// Where a value goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// `phai_ui::props::<name>(control, value)` after the control is made.
    Call,
    /// A declaration of the control's own CSS, `{}` the value.
    Css(&'static str),
    /// The generator itself does what it says (a constructor's argument, a window style).
    Code,
    /// A chart's setting: `phai_ui::chart::set(control, "<name>", "<value>")` - the same call on
    /// Windows and the web, the name and its words as Properties has them (phai-chart's `set`).
    Chart,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Its name in the file and in `phai_ui::props`.
    pub name: &'static str,
    /// Its name in the Properties pane, as WinForms calls it.
    pub label: &'static str,
    pub category: &'static str,
    pub ty: Ty,
    /// What it is when not set, as the pane shows it; empty: nothing.
    pub default: &'static str,
    pub help: &'static str,
    /// The kinds that have it; empty: every control on the form (not components).
    pub kinds: &'static [Kind],
    pub how: How,
    /// The designer's canvas shows it too (a tooltip or a cursor would only get in the way).
    pub canvas: bool,
}

/// The controls `data_binding` can bind (`codegen::bound_as`).
const BINDABLE: &[Kind] = &[Kind::Edit, Kind::Textarea, Kind::Rich, Kind::Label, Kind::Button, Kind::Masked, Kind::Link, Kind::Group, Kind::Checkbox, Kind::Radio, Kind::Number, Kind::Slider, Kind::Progress, Kind::Date, Kind::Calendar, Kind::Combo, Kind::ListBox];

#[allow(clippy::too_many_arguments)]
const fn spec(name: &'static str, label: &'static str, category: &'static str, ty: Ty, default: &'static str, kinds: &'static [Kind], how: How, help: &'static str) -> Spec {
    Spec { name, label, category, ty, default, help, kinds, how, canvas: true }
}

const fn runtime_only(mut s: Spec) -> Spec {
    s.canvas = false;
    s
}

const ALIGN: &[&str] = &["left", "center", "right"];
const EDIT_ON: &[&str] = &["double_click", "click", "f2"];
const FIND: &[&str] = &["ctrl_f", "always", "off"];
const FOCUSABLE: &[Kind] = &[Kind::Edit, Kind::Textarea, Kind::Rich, Kind::Button, Kind::Checkbox, Kind::Radio, Kind::Combo, Kind::List, Kind::Grid, Kind::Tree, Kind::Date, Kind::Number, Kind::Slider, Kind::Tabs, Kind::ListBox, Kind::CheckedList, Kind::Link, Kind::Masked, Kind::Calendar];
const TEXTS: &[Kind] = &[Kind::Edit, Kind::Textarea, Kind::Rich, Kind::Number];
// The Windows forms' words first, then CSS's `cursor` keywords (a Phai form's, and Phai's own
// cursors are named so: phai-os's request 8).
const CURSORS: &[&str] = &[
    "default", "hand", "ibeam", "wait", "cross", "help", "no", "size_all", "size_we", "size_ns", "none", "pointer", "context-menu", "progress", "cell", "crosshair",
    "text", "vertical-text", "alias", "copy", "move", "no-drop", "not-allowed", "grab", "grabbing", "e-resize", "n-resize", "ne-resize", "nw-resize", "s-resize",
    "se-resize", "sw-resize", "w-resize", "ew-resize", "ns-resize", "nesw-resize", "nwse-resize", "col-resize", "row-resize", "all-scroll", "zoom-in", "zoom-out",
];

pub const CONTROL: &[Spec] = &[
    // Every control.
    spec("tab_index", "TabIndex", "Behavior", Ty::Int(0, 999), "", FOCUSABLE, How::Code, "Its place in the order Tab moves through; unset, the form's order."),
    spec("phone_place", "PhoneOrder", "Layout", Ty::Choice(&["read", "first", "last"]), "read", &[], How::Code, "Where it goes when the form stacks on a narrow screen (PhoneLayout = stack): read keeps the order the page reads in; first puts it before the others, last after them, as a side panel goes under the page on a phone. A panel's, group's or frame's controls go with it."),
    spec("tab_stop", "TabStop", "Behavior", Ty::Bool, "true", FOCUSABLE, How::Call, "Whether Tab stops on it."),
    spec("text_en", "Text (English)", "Appearance", Ty::Words, "", &[], How::Code, "Its words in English, for a form for Phai OS shown in English (`set_language(&mut live, \"en\")`); a table beside the form (`<form>.en.phs`) over it; none: its Thai words."),
    runtime_only(spec("tooltip", "ToolTip", "Appearance", Ty::Words, "", &[], How::Call, "Words shown when the mouse rests on it.")),
    runtime_only(spec("cursor", "Cursor", "Appearance", Ty::Choice(CURSORS), "default", &[], How::Call, "The mouse pointer over it.")),
    spec("border_width", "Border width", "Appearance", Ty::Int(0, 8), "", &[], How::Css("border-width: {}px"), "Its border's thickness, pixels - #id { border-width }."),
    spec("accent_color", "Accent colour", "Appearance", Ty::Color, "", &[Kind::Checkbox, Kind::Radio, Kind::Tabs, Kind::Progress, Kind::Slider, Kind::Button], How::Css("accent-color: {}"), "The tick, the dot, the bar or the chosen tab's line - #id { accent-color }."),
    spec("animation", "Animation", "Appearance", Ty::Text, "", &[], How::Css("animation: {}"), "Its colours move on their own: blink 1s infinite, pulse 1.5s infinite, fade-in 400ms, or a @keyframes of the theme - #id { animation }."),
    spec("font_family", "FontFamily", "Appearance", Ty::Text, "", &[], How::Css("font-family: {}"), "Its words' typeface - Consolas for a log, Segoe UI is Windows' own."),
    spec("transition", "Transition", "Appearance", Ty::Text, "", &[], How::Css("transition: {}"), "Its colours change over time when its state does: 150ms, 0.3s ease-out (a chart's marks grow in over it) - #id { transition }."),
    spec("gradient", "Background gradient", "Appearance", Ty::Text, "", &[Kind::Button, Kind::Checkbox, Kind::Radio, Kind::Statusbar], How::Css("background-image: {}"), "Colours that blend across it: linear-gradient(to bottom, #ffffff, #dde3ea) - #id { background-image }."),
    spec("shadow", "Shadow", "Appearance", Ty::Text, "", &[Kind::Button, Kind::Checkbox, Kind::Radio], How::Css("box-shadow: {}"), "A soft shadow: 0 2px 6px rgba(0, 0, 0, 0.25) - across, down, blur, colour - #id { box-shadow }."),
    spec("icon_color", "Icon colour", "Appearance", Ty::Color, "", &[Kind::Tree], How::Css("icon-color: {}"), "Its icons' colour - #id { icon-color }."),
    // Words.
    spec("text_align", "TextAlign", "Appearance", Ty::Choice(ALIGN), "center", &[Kind::Button], How::Call, "Where its words sit."),
    spec("glyph", "Image", "Appearance", Ty::Text, "", &[Kind::Button], How::Call, "An icon before its words, by its glyph's name - NEW, DELETE, UP, DOWN, REFRESH (phai_ui::glyph); on Linux Phai's icon of that meaning."),
    spec("text_align", "TextAlign", "Appearance", Ty::Choice(ALIGN), "left", &[Kind::Label, Kind::Edit, Kind::Number], How::Call, "Where its words sit."),
    spec("border", "BorderStyle", "Appearance", Ty::Choice(&["none", "fixed"]), "none", &[Kind::Label, Kind::Picture, Kind::Panel], How::Call, "A thin line round it, or none."),
    spec("dialog_result", "DialogResult", "Behavior", Ty::Choice(&["none", "ok", "cancel", "yes", "no", "retry", "abort", "ignore"]), "none", &[Kind::Button], How::Code, "Clicked, it closes the window, and show_dialog returns this."),
    spec("read_only", "ReadOnly", "Behavior", Ty::Bool, "false", &[Kind::Edit, Kind::Textarea, Kind::Rich, Kind::Number, Kind::Grid], How::Call, "Its words can be read and copied, not changed."),
    spec("max_length", "MaxLength", "Behavior", Ty::Int(0, 1_000_000), "", TEXTS, How::Call, "The most letters it takes; unset, no limit but Windows' own."),
    spec("placeholder", "PlaceholderText", "Appearance", Ty::Words, "", &[Kind::Edit], How::Call, "Grey words shown while it is empty."),
    spec("char_casing", "CharacterCasing", "Behavior", Ty::Choice(&["normal", "upper", "lower"]), "normal", &[Kind::Edit, Kind::Textarea], How::Call, "What is typed in, made capitals or small letters."),
    spec("word_wrap", "WordWrap", "Behavior", Ty::Bool, "true", &[Kind::Rich], How::Call, "Long lines wrap at the edge; off, it scrolls sideways."),
    spec("detect_urls", "DetectUrls", "Behavior", Ty::Bool, "true", &[Kind::Rich], How::Call, "Web addresses show as links."),
    spec("auto_size", "AutoSize", "Layout", Ty::Bool, "false", &[Kind::Label], How::Call, "As wide as its words, whatever they are."),
    spec("three_state", "ThreeState", "Behavior", Ty::Bool, "false", &[Kind::Checkbox], How::Call, "A click goes unticked, ticked, then neither."),
    spec("indeterminate", "CheckState = Indeterminate", "Behavior", Ty::Bool, "false", &[Kind::Checkbox], How::Call, "Neither ticked nor unticked when the window opens."),
    spec("appearance", "Appearance", "Appearance", Ty::Choice(&["normal", "button"]), "normal", &[Kind::Checkbox, Kind::Radio], How::Call, "A box to tick, or a button that stays pressed while ticked."),
    spec("word_wrap", "WordWrap", "Behavior", Ty::Bool, "true", &[Kind::Textarea], How::Code, "Long lines wrap at the edge; off, it scrolls sideways."),
    spec("scroll_bars", "ScrollBars", "Appearance", Ty::Choice(&["none", "vertical", "horizontal", "both"]), "vertical", &[Kind::Textarea], How::Code, "Which scroll bars it has."),
    spec("language", "Language", "Behavior", Ty::Choice(&["text", "sql", "rust", "css", "toml"]), "text", &[Kind::Textarea], How::Code, "A code language makes it a code editor: colours for the language, line numbers, completion (phai-editor, named in Cargo.toml for it); text, a plain box."),
    runtime_only(spec("allow_drop", "AllowDrop", "Behavior", Ty::Bool, "false", &[], How::Call, "Files dragged from Explorer can be dropped on it - its DragDrop event.")),
    // Numbers and ranges.
    spec("increment", "Increment", "Behavior", Ty::Int(1, 1_000_000), "1", &[Kind::Number], How::Call, "How much an arrow adds or takes away."),
    spec("hexadecimal", "Hexadecimal", "Appearance", Ty::Bool, "false", &[Kind::Number], How::Call, "Shows the number in base 16."),
    spec("thousands", "ThousandsSeparator", "Appearance", Ty::Bool, "false", &[Kind::Number], How::Call, "Commas between thousands: 1,000."),
    spec("small_change", "SmallChange", "Behavior", Ty::Int(1, 1_000_000), "1", &[Kind::Slider], How::Call, "How far an arrow key moves it."),
    spec("large_change", "LargeChange", "Behavior", Ty::Int(1, 1_000_000), "", &[Kind::Slider], How::Call, "How far Page Up and Page Down move it; unset, a tenth of the range."),
    spec("tick_frequency", "TickFrequency", "Appearance", Ty::Int(0, 1_000_000), "", &[Kind::Slider], How::Call, "A tick mark every so many; unset, none."),
    spec("orientation", "Orientation", "Layout", Ty::Choice(&["vertical", "horizontal"]), "vertical", &[Kind::Split], How::Code, "Vertical: the panes side by side, the bar standing up. Horizontal: one over the other."),
    spec("splitter_distance", "SplitterDistance", "Layout", Ty::Int(0, 10_000), "0", &[Kind::Split], How::Code, "The first pane's width (or height); 0 is half."),
    spec("fixed_panel", "FixedPanel", "Layout", Ty::Choice(&["panel1", "panel2"]), "panel1", &[Kind::Split], How::Call, "Which pane keeps its size when the window is sized, the other taking the change: panel2 for a pane at the right or a list of messages at the bottom."),
    spec("orientation", "Orientation", "Appearance", Ty::Choice(&["horizontal", "vertical"]), "horizontal", &[Kind::Slider], How::Call, "Lying down, or standing up with its least at the bottom."),
    spec("step", "Step", "Behavior", Ty::Int(1, 1_000_000), "10", &[Kind::Progress], How::Call, "How much perform_step adds."),
    spec("marquee", "Style = Marquee", "Appearance", Ty::Bool, "false", &[Kind::Progress], How::Call, "A block that runs along, for work of unknown length."),
    // Lists.
    spec("editable", "DropDownStyle = DropDown", "Behavior", Ty::Bool, "false", &[Kind::Combo], How::Code, "Words can be typed in as well as chosen."),
    spec("sorted", "Sorted", "Behavior", Ty::Bool, "false", &[Kind::Combo, Kind::ListBox], How::Code, "Its items in alphabetical order."),
    spec("selection_mode", "SelectionMode", "Behavior", Ty::Choice(&["one", "multi"]), "one", &[Kind::ListBox], How::Code, "One line chosen at a time, or several with Ctrl and Shift."),
    spec("control_type", "Type", "Design", Ty::Text, "", &[Kind::UserControl], How::Code, "The user control's name - a form of this project with UserControl on: AddressBox."),
    spec("fields", "DataMember", "Data", Ty::Text, "", &[Kind::BindingSource], How::Code, "Its rows' columns, with commas: name, phone - its table's when it is bound to one."),
    spec("data_binding", "DataBindings", "Data", Ty::Text, "", BINDABLE, How::Code, "A binding source's id and a column - people.name: the control shows that column of the current row, and what is changed goes back."),
    spec("document_name", "DocumentName", "Behavior", Ty::Words, "document", &[Kind::PrintDocument], How::Code, "The name in the printer's queue and on the preview's title bar."),
    spec("landscape", "Landscape", "Behavior", Ty::Bool, "false", &[Kind::PrintDocument], How::Code, "The paper turned sideways - DefaultPageSettings.Landscape."),
    spec("title", "Title", "Appearance", Ty::Words, "", &[Kind::OpenFile, Kind::SaveFile, Kind::FolderDialog], How::Code, "The words in the dialog's title bar."),
    spec("filter", "Filter", "Behavior", Ty::Words, "", &[Kind::OpenFile, Kind::SaveFile], How::Code, "The kinds of file it shows: Text files|*.txt|All files|*.*"),
    spec("initial_directory", "InitialDirectory", "Behavior", Ty::Text, "", &[Kind::OpenFile, Kind::SaveFile, Kind::FolderDialog], How::Code, "The folder it opens in; empty: the one used last."),
    spec("default_ext", "DefaultExt", "Behavior", Ty::Text, "", &[Kind::OpenFile, Kind::SaveFile], How::Code, "Added to a name typed without one: txt."),
    spec("multiselect", "Multiselect", "Behavior", Ty::Bool, "false", &[Kind::OpenFile], How::Code, "Several files can be chosen: show_dialog_multi()."),
    spec("url", "Source", "Behavior", Ty::Text, "", &[Kind::Browser], How::Code, "The page it opens - https://... - or empty for a blank page."),
    spec("chart_type", "ChartType", "Appearance", Ty::Choice(&["column", "bar", "line", "area", "pie", "doughnut", "candlestick", "compass", "windrose", "windsock", "scatter", "bubble", "gauge", "radar", "heatmap", "states"]), "column", &[Kind::Chart], How::Call, "What it draws: upright columns, bars across, a line, an area, a pie or doughnut of the first series, candlesticks (Open, High, Low, Close), a compass (a needle for each series from the last row), a wind rose (each row a direction and a speed), a helideck's wind sock (the last row's direction and speed), points at X and Y (scatter), circles as big as the column after each series (bubble), a dial with coloured bands (gauge), shapes round the categories (radar) a table of colours (heatmap) or what something was over time as coloured stretches with a cursor to look back (states: rows `time, state`, a colour of the palette for each state)."),
    spec("sectors", "Sectors", "Appearance", Ty::Text, "", &[Kind::Chart], How::Call, "A compass's shaded bearings, clockwise: 120-200 (more after commas; 350-10 crosses north) - where no helicopter may land."),
    spec("speed_bins", "SpeedBins", "Appearance", Ty::Text, "", &[Kind::Chart], How::Call, "A wind rose's speed bands: 5, 10, 20 gives 0-5, 5-10, 10-20 and above 20 (those unless set); beaufort: the Beaufort scale in knots (1-4, 4-7 ... above 64)."),
    spec("calm", "Calm", "Appearance", Ty::Text, "", &[Kind::Chart], How::Call, "A wind rose's calm: below this speed (1 unless set; 0 never) the wind is calm, its share in the middle."),
    spec("heading", "Heading", "Appearance", Ty::Text, "", &[Kind::Chart], How::Call, "A wind sock chart's helideck: how its H is turned, degrees clockwise (the platform's heading)."),
    spec("directions", "Directions", "Appearance", Ty::Choice(&["16", "36"]), "16", &[Kind::Chart], How::Call, "A wind rose's sectors: 16 (N, NNE...) or 36 (every 10 degrees)."),
    spec("legend", "Legend", "Legend", Ty::Bool, "true", &[Kind::Chart], How::Call, "Each series' colour and name over it - each slice's beside a pie."),
    spec("legend_docking", "LegendDocking", "Legend", Ty::Choice(&["top", "right", "bottom"]), "top", &[Kind::Chart], How::Call, "Where the legend is: over the chart, beside it on the right, or under it."),
    spec("markers", "Markers", "Appearance", Ty::Bool, "false", &[Kind::Chart], How::Call, "Each point of a line or an area marked, each series its own shape: circle, triangle, square, triangle down, diamond."),
    spec("wrap", "Wrap", "Appearance", Ty::Text, "", &[Kind::Chart], How::Call, "Values that go round, as directions do: 360 - a line crossing north leaves at one edge and comes back at the other, not a spike across the chart; its axis 0 to 360 unless set."),
    spec("max_points", "MaxPoints", "Behavior", Ty::Int(0, 1_000_000), "0", &[Kind::Chart], How::Call, "How many points it keeps as add_point adds them, the oldest dropped; 0 keeps them all."),
    // A chart's own: each goes through phai_ui::chart::set by its name (How::Chart).
    spec("subtitle", "Subtitle", "Appearance", Ty::Words, "", &[Kind::Chart], How::Chart, "A second line under the title, smaller."),
    spec("title_align", "TitleAlign", "Appearance", Ty::Choice(ALIGN), "left", &[Kind::Chart], How::Chart, "Where the title and the subtitle stand: left, center or right."),
    spec("palette", "Palette", "Appearance", Ty::Text, "", &[Kind::Chart], How::Chart, "The series' colours: bright, pastel, earth or gray, or colours after commas (#12855f, #3b82f6); empty: from the theme's accent."),
    spec("plot_back_color", "PlotBackColor", "Appearance", Ty::Color, "", &[Kind::Chart], How::Chart, "The colour inside the drawing, behind the lines and columns; empty: the chart's own."),
    spec("empty_text", "EmptyText", "Appearance", Ty::Words, "", &[Kind::Chart], How::Chart, "The words shown while it has no data; empty: No data yet."),
    spec("legend_title", "LegendTitle", "Legend", Ty::Words, "", &[Kind::Chart], How::Chart, "Words over the names in the legend."),
    spec("legend_align", "LegendAlign", "Legend", Ty::Choice(&["start", "center", "end"]), "start", &[Kind::Chart], How::Chart, "Where the names stand in the legend: at its start (left, or the top on the right), in the middle, or at its end."),
    spec("legend_columns", "LegendColumns", "Legend", Ty::Int(0, 12), "0", &[Kind::Chart], How::Chart, "The legend's names in this many columns of one width; 0: one after another, on as many rows as they need (one column on the right)."),
    spec("legend_values", "LegendValues", "Legend", Ty::Bool, "false", &[Kind::Chart], How::Chart, "Each series' last value after its name in the legend: Wind 1  8.6 kn."),
    spec("tooltip_format", "TooltipFormat", "Chart", Ty::Text, "", &[Kind::Chart], How::Chart, "How the values in the box under the mouse are written, as YFormat: 0.0 kg, #,##0, ฿#,##0; empty: as the Y axis writes them."),
    spec("padding", "Padding", "Appearance", Ty::Int(0, 100), "", &[Kind::Chart], How::Css("padding: {}px"), "Room between its edge and what it draws, pixels; empty or 0: 12 - #id { padding }."),
    spec("stacked", "Stacked", "Chart", Ty::Choice(&["none", "stacked", "percent"]), "none", &[Kind::Chart], How::Chart, "Columns, bars and areas side by side (none), one on another (stacked), or as shares of 100% (percent)."),
    spec("bar_width", "BarWidth", "Chart", Ty::Text, "", &[Kind::Chart], How::Chart, "How much of its place a column fills: 0.1 to 1 (or 10 to 100); empty: 0.72."),
    spec("bar_corner", "BarCorner", "Chart", Ty::Text, "", &[Kind::Chart], How::Chart, "How round columns' corners are, pixels; empty: a little; 0: square."),
    spec("pie_start", "PieStartAngle", "Chart", Ty::Text, "", &[Kind::Chart], How::Chart, "Where a pie's first slice starts, degrees clockwise from the top."),
    spec("pie_clockwise", "PieClockwise", "Chart", Ty::Bool, "true", &[Kind::Chart], How::Chart, "A pie's slices go round clockwise; off, the other way."),
    spec("hole_size", "HoleSize", "Chart", Ty::Text, "", &[Kind::Chart], How::Chart, "A doughnut's hole: 0 to 0.95 of its width (or a percent); empty: 0.58."),
    spec("pie_labels", "PieLabels", "Chart", Ty::Choice(&["none", "inside", "outside"]), "none", &[Kind::Chart], How::Chart, "Words on each slice (inside), beside it with a line (outside), or none."),
    spec("pie_format", "PieLabelFormat", "Chart", Ty::Choice(&["percent", "value", "name", "name_percent", "name_value"]), "percent", &[Kind::Chart], How::Chart, "What a slice's words say: its percent, its value, its name, or its name with either."),
    spec("explode", "Explode", "Chart", Ty::Text, "", &[Kind::Chart], How::Chart, "Slices pulled out of the pie, by name, commas between: Durian, Mango."),
    spec("others_below", "OthersBelow", "Chart", Ty::Text, "", &[Kind::Chart], How::Chart, "Slices smaller than this share gathered as one slice, Others: 5%."),
    spec("center_text", "CenterText", "Chart", Ty::Words, "", &[Kind::Chart], How::Chart, "Words in a doughnut's hole; empty: its total."),
    spec("up_color", "UpColor", "Chart", Ty::Color, "", &[Kind::Chart], How::Chart, "A candle's colour when it closed higher than it opened; empty: green."),
    spec("down_color", "DownColor", "Chart", Ty::Color, "", &[Kind::Chart], How::Chart, "A candle's colour when it closed lower than it opened; empty: red."),
    spec("hollow", "Hollow", "Chart", Ty::Bool, "false", &[Kind::Chart], How::Chart, "Candles that closed higher drawn hollow."),
    spec("volume", "Volume", "Chart", Ty::Bool, "false", &[Kind::Chart], How::Chart, "The table's fifth column (Volume) as bars under the candles."),
    spec("reference_lines", "ReferenceLines", "Chart", Ty::Text, "", &[Kind::Chart], How::Chart, "Lines and bands across at set values, ; between: 30 red No flying; 20-30 #fde68a Watch; y2 50; x 11:00-12:00 Meeting."),
    spec("zoom", "Zoom", "Behavior", Ty::Choice(&["x", "y", "xy", "none"]), "x", &[Kind::Chart], How::Chart, "What dragging across it and the mouse wheel zoom into at run time: along the categories (x), the values (y), both, or none. A double-click shows all again; the middle button or Ctrl with a drag moves along."),
    spec("hover_grow", "HoverGrow", "Behavior", Ty::Text, "", &[Kind::Chart], How::Chart, "Pixels it grows down by while the mouse is over it, drawn over what is under it, and back when the mouse leaves: a thin strip opened up to read and drag. Empty or 0: it stays."),
    spec("crosshair", "Crosshair", "Behavior", Ty::Bool, "false", &[Kind::Chart], How::Chart, "Lines across and down following the mouse, with their values on the axes."),
    spec("data_table", "DataTable", "Chart", Ty::Choice(&["none", "show", "keys"]), "none", &[Kind::Chart], How::Chart, "A table of the values under the plot, a column a category, a row a series: show; keys: with each series' colour before its name."),
    spec("chart_menu", "ContextMenu", "Behavior", Ty::Bool, "true", &[Kind::Chart], How::Chart, "A right-click opens its menu: copy the picture or the data, save as PNG, SVG or CSV, print, show all."),
    spec("x_min", "XMin", "X axis", Ty::Text, "", &[Kind::Chart], How::Chart, "The axis' lowest: 0; empty: from the values. A value past it is drawn at its edge."),
    spec("x_max", "XMax", "X axis", Ty::Text, "", &[Kind::Chart], How::Chart, "The axis' highest: 360; empty: from the values."),
    spec("x_step", "XStep", "X axis", Ty::Text, "", &[Kind::Chart], How::Chart, "The step between the axis' numbers and lines: 90; empty: as many as fit."),
    spec("x_minor_step", "XMinorStep", "X axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Small marks between the numbers, this far apart; empty: none."),
    spec("x_title", "XTitle", "X axis", Ty::Words, "", &[Kind::Chart], How::Chart, "The axis' name: knots, degrees (the Y axes' written upward)."),
    spec("x_format", "XFormat", "X axis", Ty::Text, "", &[Kind::Chart], How::Chart, "How its numbers are written: 0.0, #,##0, 0%, ฿#,##0, 0.0 kn, 000°, HH:mm."),
    spec("x_labels", "XLabels", "X axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Words in place of numbers: 0=N, 90=E, 180=S, 270=W."),
    spec("x_reversed", "XReversed", "X axis", Ty::Bool, "false", &[Kind::Chart], How::Chart, "The axis turned round: the most at the bottom (a depth) or at the left."),
    spec("x_log", "XLogarithmic", "X axis", Ty::Bool, "false", &[Kind::Chart], How::Chart, "A logarithmic axis: 1, 10, 100, 1000 equally far apart."),
    spec("x_grid", "XGrid", "X axis", Ty::Choice(&["solid", "dash", "dot", "none"]), "none", &[Kind::Chart], How::Chart, "Lines across the drawing at its numbers: solid, dashed, dotted or none."),
    spec("x_minor_grid", "XMinorGrid", "X axis", Ty::Choice(&["none", "solid", "dash", "dot"]), "none", &[Kind::Chart], How::Chart, "Fainter lines at the small marks."),
    spec("x_visible", "XVisible", "X axis", Ty::Bool, "true", &[Kind::Chart], How::Chart, "The axis and its numbers shown."),
    spec("x_crossing", "XCrossing", "X axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Where the other axis crosses it: 0 puts the categories' line at zero; empty: at the edge."),
    spec("x_label_angle", "XLabelAngle", "X axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Its words turned when they are long: 45 or 90 degrees; empty: level."),
    spec("x_between", "XBetween", "X axis", Ty::Bool, "false", &[Kind::Chart], How::Chart, "Its gridlines and ticks between the categories, not on them, as Office draws a column chart's."),
    spec("y_min", "YMin", "Y axis", Ty::Text, "", &[Kind::Chart], How::Chart, "The axis' lowest: 0; empty: from the values. A value past it is drawn at its edge."),
    spec("y_max", "YMax", "Y axis", Ty::Text, "", &[Kind::Chart], How::Chart, "The axis' highest: 360; empty: from the values."),
    spec("y_step", "YStep", "Y axis", Ty::Text, "", &[Kind::Chart], How::Chart, "The step between the axis' numbers and lines: 90; empty: as many as fit."),
    spec("y_minor_step", "YMinorStep", "Y axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Small marks between the numbers, this far apart; empty: none."),
    spec("y_title", "YTitle", "Y axis", Ty::Words, "", &[Kind::Chart], How::Chart, "The axis' name: knots, degrees (the Y axes' written upward)."),
    spec("y_format", "YFormat", "Y axis", Ty::Text, "", &[Kind::Chart], How::Chart, "How its numbers are written: 0.0, #,##0, 0%, ฿#,##0, 0.0 kn, 000°, HH:mm."),
    spec("y_labels", "YLabels", "Y axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Words in place of numbers: 0=N, 90=E, 180=S, 270=W."),
    spec("y_reversed", "YReversed", "Y axis", Ty::Bool, "false", &[Kind::Chart], How::Chart, "The axis turned round: the most at the bottom (a depth) or at the left."),
    spec("y_log", "YLogarithmic", "Y axis", Ty::Bool, "false", &[Kind::Chart], How::Chart, "A logarithmic axis: 1, 10, 100, 1000 equally far apart."),
    spec("y_grid", "YGrid", "Y axis", Ty::Choice(&["solid", "dash", "dot", "none"]), "solid", &[Kind::Chart], How::Chart, "Lines across the drawing at its numbers: solid, dashed, dotted or none."),
    spec("y_minor_grid", "YMinorGrid", "Y axis", Ty::Choice(&["none", "solid", "dash", "dot"]), "none", &[Kind::Chart], How::Chart, "Fainter lines at the small marks."),
    spec("y_visible", "YVisible", "Y axis", Ty::Bool, "true", &[Kind::Chart], How::Chart, "The axis and its numbers shown."),
    spec("y_crossing", "YCrossing", "Y axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Where the other axis crosses it: 0 puts the categories' line at zero; empty: at the edge."),
    spec("y_label_angle", "YLabelAngle", "Y axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Its words turned when they are long: 45 or 90 degrees; empty: level."),
    spec("y_between", "YBetween", "Y axis", Ty::Bool, "false", &[Kind::Chart], How::Chart, "Its gridlines and ticks between the categories, not on them, as Office draws a column chart's."),
    spec("y2_min", "Y2Min", "Y2 axis", Ty::Text, "", &[Kind::Chart], How::Chart, "The axis' lowest: 0; empty: from the values. A value past it is drawn at its edge."),
    spec("y2_max", "Y2Max", "Y2 axis", Ty::Text, "", &[Kind::Chart], How::Chart, "The axis' highest: 360; empty: from the values."),
    spec("y2_step", "Y2Step", "Y2 axis", Ty::Text, "", &[Kind::Chart], How::Chart, "The step between the axis' numbers and lines: 90; empty: as many as fit."),
    spec("y2_minor_step", "Y2MinorStep", "Y2 axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Small marks between the numbers, this far apart; empty: none."),
    spec("y2_title", "Y2Title", "Y2 axis", Ty::Words, "", &[Kind::Chart], How::Chart, "The axis' name: knots, degrees (the Y axes' written upward)."),
    spec("y2_format", "Y2Format", "Y2 axis", Ty::Text, "", &[Kind::Chart], How::Chart, "How its numbers are written: 0.0, #,##0, 0%, ฿#,##0, 0.0 kn, 000°, HH:mm."),
    spec("y2_labels", "Y2Labels", "Y2 axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Words in place of numbers: 0=N, 90=E, 180=S, 270=W."),
    spec("y2_reversed", "Y2Reversed", "Y2 axis", Ty::Bool, "false", &[Kind::Chart], How::Chart, "The axis turned round: the most at the bottom (a depth) or at the left."),
    spec("y2_log", "Y2Logarithmic", "Y2 axis", Ty::Bool, "false", &[Kind::Chart], How::Chart, "A logarithmic axis: 1, 10, 100, 1000 equally far apart."),
    spec("y2_grid", "Y2Grid", "Y2 axis", Ty::Choice(&["solid", "dash", "dot", "none"]), "solid", &[Kind::Chart], How::Chart, "Lines across the drawing at its numbers: solid, dashed, dotted or none."),
    spec("y2_minor_grid", "Y2MinorGrid", "Y2 axis", Ty::Choice(&["none", "solid", "dash", "dot"]), "none", &[Kind::Chart], How::Chart, "Fainter lines at the small marks."),
    spec("y2_visible", "Y2Visible", "Y2 axis", Ty::Bool, "true", &[Kind::Chart], How::Chart, "The axis and its numbers shown."),
    spec("y2_crossing", "Y2Crossing", "Y2 axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Where the other axis crosses it: 0 puts the categories' line at zero; empty: at the edge."),
    spec("y2_label_angle", "Y2LabelAngle", "Y2 axis", Ty::Text, "", &[Kind::Chart], How::Chart, "Its words turned when they are long: 45 or 90 degrees; empty: level."),
    spec("y2_between", "Y2Between", "Y2 axis", Ty::Bool, "false", &[Kind::Chart], How::Chart, "Its gridlines and ticks between the categories, not on them, as Office draws a column chart's."),
    spec("mask", "Mask", "Behavior", Ty::Text, "", &[Kind::Masked], How::Code, "What it takes: 0 a digit, 9 a digit or none, L a letter, A a letter or digit, & anything; the rest stays as written - 000-000-0000."),
    spec("selected_index", "SelectedIndex", "Behavior", Ty::Int(-1, 9999), "0", &[Kind::Combo], How::Call, "The item chosen when the window opens, from 0; -1 none."),
    spec("max_drop_down_items", "MaxDropDownItems", "Behavior", Ty::Int(1, 100), "8", &[Kind::Combo], How::Call, "How many items the open list shows before it scrolls."),
    spec("view", "View", "Appearance", Ty::Choice(&["details", "list", "small_icons", "large_icons"]), "details", &[Kind::List], How::Call, "Rows with columns, or the items alone."),
    spec("icons", "Icons", "Appearance", Ty::Text, "", &[Kind::List, Kind::Tree], How::Call, "The pictures its rows show (LargeImageList, SmallImageList): glyph names, each with a colour - MONITOR #12855f, MONITOR #8a9a90. A row's is chosen in code by its place: items_add_with_icon."),
    spec("column_align", "ColumnAlign", "Appearance", Ty::Text, "", &[Kind::List], How::Call, "Each column's words left, center or right, in order - left, right, left for a size on the right (ColumnHeader.TextAlign)."),
    spec("icon_spacing", "IconSpacing", "Appearance", Ty::Size, "", &[Kind::List], How::Call, "The room each item takes in the icons views, wide enough for a long name under its icon - 120, 76."),
    spec("grid_lines", "GridLines", "Appearance", Ty::Bool, "false", &[Kind::List], How::Call, "Lines between rows and columns."),
    spec("grid_lines", "GridLines", "Appearance", Ty::Bool, "true", &[Kind::Grid], How::Call, "Lines between rows and columns."),
    spec("full_row_select", "FullRowSelect", "Behavior", Ty::Bool, "true", &[Kind::List, Kind::Tree], How::Call, "A click chooses the whole row."),
    spec("multi_select", "MultiSelect", "Behavior", Ty::Bool, "true", &[Kind::List, Kind::Grid], How::Call, "Several rows can be chosen at once."),
    // A grid's own, as DevExpress's GridView has them (OptionsView, OptionsBehavior).
    spec("show_column_headers", "ShowColumnHeaders", "Appearance", Ty::Bool, "true", &[Kind::Grid], How::Call, "The row of headings over the columns."),
    spec("column_auto_width", "ColumnAutoWidth", "Layout", Ty::Bool, "false", &[Kind::Grid], How::Call, "The columns share the grid's width - no scrolling sideways."),
    spec("allow_add_rows", "AllowAddRows", "Behavior", Ty::Bool, "true", &[Kind::Grid], How::Call, "A double-click under the last row adds one."),
    spec("allow_delete_rows", "AllowDeleteRows", "Behavior", Ty::Bool, "true", &[Kind::Grid], How::Call, "Delete takes the chosen row out."),
    spec("editor_show_mode", "EditorShowMode", "Behavior", Ty::Choice(EDIT_ON), "double_click", &[Kind::Grid], How::Call, "What opens a cell for typing: a double-click, a click, or F2 only."),
    spec("enter_moves_next", "EnterMoveNextColumn", "Behavior", Ty::Bool, "false", &[Kind::Grid], How::Call, "Enter keeps the cell and opens the next one."),
    spec("alternate_row_color", "AlternateRowColor", "Appearance", Ty::Color, "", &[Kind::Grid], How::Call, "Every other row's background, for rows easier to follow."),
    spec("header_back_color", "HeaderBackColor", "Appearance", Ty::Color, "", &[Kind::Grid], How::Call, "The headings' background (and the footer's)."),
    spec("header_fore_color", "HeaderForeColor", "Appearance", Ty::Color, "", &[Kind::Grid], How::Call, "The headings' words (and the footer's)."),
    spec("row_height", "RowHeight", "Appearance", Ty::Int(0, 80), "0", &[Kind::Grid], How::Call, "The rows this tall, pixels; 0 - as the font makes them."),
    spec("page_size", "PageSize", "Behavior", Ty::Int(0, 100_000), "0", &[Kind::Grid], How::Call, "Rows a page, with a paging bar under the rows (first, previous, rows a-b of n, next, last, rows a page); 0, every row. With PageChanged heard, the program fills each page itself."),
    spec("page_buttons", "PageButtons", "Behavior", Ty::Int(0, 15), "7", &[Kind::Grid], How::Call, "Page number buttons on the paging bar: the first, the last and the pages around the one shown, ... between (1 ... 4 5 [6] 7 8 ... 40); 0, only the arrows."),
    spec("show_footer", "ShowFooter", "Appearance", Ty::Bool, "false", &[Kind::Grid], How::Call, "A row under the rows with each column's total (a column's Summary)."),
    spec("find_panel", "FindPanel", "Behavior", Ty::Choice(FIND), "ctrl_f", &[Kind::Grid], How::Call, "The find box: Ctrl+F opens it, always there, or none."),
    spec("find_filter", "FindFilter", "Behavior", Ty::Bool, "true", &[Kind::Grid], How::Call, "The find box leaves only the rows it finds; off - it marks them."),
    spec("allow_filter", "AllowFilter", "Behavior", Ty::Bool, "true", &[Kind::Grid], How::Call, "A drop-down on each heading filters the rows by that column's values, as Excel's."),
    spec("master_detail", "MasterDetail", "Data", Ty::Text, "", &[Kind::Grid], How::Code, "This grid shows the rows of another grid's chosen row: orders.id = order_id - the master grid, its key column, then this grid's column that holds it (the same name when left out)."),
    spec("header_menu", "HeaderMenu", "Behavior", Ty::Bool, "true", &[Kind::Grid], How::Call, "A right-click on a heading offers sorting, filters, grouping and exporting to Excel or PDF."),
    spec("copy_headers", "CopyColumnHeaders", "Behavior", Ty::Bool, "true", &[Kind::Grid], How::Call, "Ctrl+C copies the headings with the rows."),
    spec("allow_column_moving", "AllowColumnMoving", "Behavior", Ty::Bool, "false", &[Kind::Grid], How::Call, "Columns can be dragged by their headings into another order."),
    spec("check_boxes", "CheckBoxes", "Appearance", Ty::Bool, "false", &[Kind::List, Kind::Tree], How::Call, "A box to tick before each item."),
    spec("header", "HeaderStyle", "Appearance", Ty::Choice(&["clickable", "none"]), "clickable", &[Kind::List], How::Call, "The column headings shown, or none."),
    spec("hide_selection", "HideSelection", "Behavior", Ty::Bool, "false", &[Kind::List, Kind::Tree], How::Call, "The chosen row stops showing when it loses the focus."),
    spec("show_lines", "ShowLines", "Appearance", Ty::Bool, "false", &[Kind::Tree], How::Call, "Dotted lines join items to their parents."),
    spec("show_plus_minus", "ShowPlusMinus", "Appearance", Ty::Bool, "true", &[Kind::Tree], How::Call, "A button to open and close items that hold others."),
    spec("show_root_lines", "ShowRootLines", "Appearance", Ty::Bool, "true", &[Kind::Tree], How::Call, "The top items have their buttons too."),
    spec("label_edit", "LabelEdit", "Behavior", Ty::Bool, "false", &[Kind::Tree], How::Call, "Its items can be renamed in place: a second, slow click, or F2."),
    spec("expand_all", "ExpandAll", "Behavior", Ty::Bool, "false", &[Kind::Tree], How::Call, "Every item open when the window opens."),
    spec("selected_index", "SelectedIndex", "Behavior", Ty::Int(0, 999), "0", &[Kind::Tabs], How::Code, "The page shown when the window opens, from 0."),
    spec("tab_strip", "TabStrip", "Appearance", Ty::Bool, "true", &[Kind::Tabs], How::Call, "Off: the tabs are not shown when it runs - the program chooses the page (a tree beside it, as an Options window's: ui.<id>.select_tab(i) and show_page). The designer still shows them."),
    // Dates.
    spec("format", "Format", "Appearance", Ty::Choice(&["short", "long", "time", "custom"]), "short", &[Kind::Date], How::Call, "How the date shows: Windows' short or long date, the time, or CustomFormat."),
    spec("custom_format", "CustomFormat", "Appearance", Ty::Text, "", &[Kind::Date], How::Call, "With Format custom: dd MMM yyyy, HH:mm and the like."),
    spec("date", "Value", "Data", Ty::Date, "", &[Kind::Date], How::Call, "The date when the window opens, 2026-11-19; unset, today."),
    spec("show_check_box", "ShowCheckBox", "Appearance", Ty::Bool, "false", &[Kind::Date], How::Code, "A tick before the date: unticked, no date is given."),
    spec("show_up_down", "ShowUpDown", "Appearance", Ty::Bool, "false", &[Kind::Date], How::Code, "Arrows to change it, in place of the calendar."),
    spec("min_date", "MinDate", "Data", Ty::Date, "", &[Kind::Date], How::Call, "The earliest date it takes."),
    spec("max_date", "MaxDate", "Data", Ty::Date, "", &[Kind::Date], How::Call, "The latest date it takes."),
    // Pictures and panels.
    spec("size_mode", "SizeMode", "Appearance", Ty::Choice(&["zoom", "normal", "stretch", "center"]), "zoom", &[Kind::Picture], How::Call, "Zoom: as large as fits, its shape kept. Normal: its own size, top left. Stretch: filling the box. Center: its own size, in the middle."),
    spec("direction", "FlowDirection", "Layout", Ty::Choice(&["left_to_right", "top_down"]), "left_to_right", &[Kind::Flow], How::Code, "Across, then the next row - or down, then the next column."),
    spec("wrap", "WrapContents", "Layout", Ty::Bool, "true", &[Kind::Flow], How::Code, "On to the next row when one is full; off, one row."),
    spec("gap", "Padding", "Layout", Ty::Int(0, 50), "6", &[Kind::Flow, Kind::Table], How::Code, "Pixels between the controls in it, and round its edge."),
];

const BORDERS: &[&str] = &["sizable", "fixed_single", "fixed_dialog", "fixed_tool", "sizable_tool", "none"];

/// The form's own, all made by the generator.
pub const FORM: &[Spec] = &[
    spec("platform", "Platform", "Misc", Ty::Choice(&["windows", "phai", "phs"]), "windows", &[], How::Code, "Where the form runs: Windows (its own controls), Phai OS (drawn by Phai itself in water-drop glass, with phai-surface), or the web as a page of ภาษาไผ่ (phs: plain HTML from the server, phs-form)."),
    spec("toolbar_text", "ToolbarText", "Appearance", Ty::Choice(&["none", "below"]), "none", &[], How::Code, "The toolbar's words: only as tooltips, or under each icon too."),
    spec("accept_button", "AcceptButton", "Misc", Ty::Button, "", &[], How::Code, "The button Enter clicks, wherever the focus is."),
    spec("cancel_button", "CancelButton", "Misc", Ty::Button, "", &[], How::Code, "The button Escape clicks."),
    spec("key_preview", "KeyPreview", "Misc", Ty::Bool, "false", &[], How::Code, "The window's KeyDown, KeyUp and KeyPress hear keys meant for its controls, first."),
    spec("border", "FormBorderStyle", "Appearance", Ty::Choice(BORDERS), "sizable", &[], How::Code, "Sizable: its edges drag. Fixed: they do not. Dialog: a dialog's frame. Tool: a small title bar. None: no frame at all."),
    spec("phone", "PhoneLayout", "Layout", Ty::Choice(&["stack", "zoom"]), "stack", &[], How::Code, "On a screen narrower than the form - a phone, on the web: stack puts its controls one under another, as wide as the screen, in the order they read, big enough for a finger; zoom shrinks the whole form to fit."),
    spec("maximize_box", "MaximizeBox", "Window Style", Ty::Bool, "true", &[], How::Code, "The title bar's Maximize button."),
    spec("minimize_box", "MinimizeBox", "Window Style", Ty::Bool, "true", &[], How::Code, "The title bar's Minimize button."),
    spec("control_box", "ControlBox", "Window Style", Ty::Bool, "true", &[], How::Code, "The title bar's buttons and its menu; off, none of them."),
    spec("user_control", "UserControl", "Design", Ty::Bool, "false", &[], How::Code, "Not a window but a control other forms of the project put on themselves (kind usercontrol)."),
    spec("is_mdi_container", "IsMdiContainer", "Window Style", Ty::Bool, "false", &[], How::Code, "Other forms open inside it (show_mdi_child), cascaded or tiled."),
    spec("top_most", "TopMost", "Window Style", Ty::Bool, "false", &[], How::Code, "It stays over every other window."),
    spec("show_in_taskbar", "ShowInTaskbar", "Window Style", Ty::Bool, "true", &[], How::Code, "It has a button on the taskbar."),
    spec("start_hidden", "StartHidden", "Window Style", Ty::Bool, "false", &[], How::Code, "Made, its Loaded raised, but not shown - a program that lives in its icon in the corner (NotifyIcon); ui.show_window() brings it up."),
    spec("opacity", "Opacity", "Window Style", Ty::Int(10, 100), "100", &[], How::Code, "How solid it is, percent; less shows what is behind."),
    spec("icon", "Icon", "Window Style", Ty::Text, "", &[], How::Code, "An .ico file of the project for its title bar and taskbar button."),
    spec("min_size", "MinimumSize", "Layout", Ty::Size, "", &[], How::Code, "The smallest its inside can be dragged, at 100% scale."),
    spec("max_size", "MaximumSize", "Layout", Ty::Size, "", &[], How::Code, "The largest its inside can be dragged, at 100% scale."),
    spec("back_color", "BackColor", "Appearance", Ty::Color, "", &[], How::Code, "This window's background over the theme's; its controls stand on it."),
    spec("fore_color", "ForeColor", "Appearance", Ty::Color, "", &[], How::Code, "This window's words' colour over the theme's."),
    spec("background_image", "BackgroundImage", "Appearance", Ty::Text, "", &[], How::Code, "A picture file of the project under the window's controls."),
    spec("background_image_layout", "BackgroundImageLayout", "Appearance", Ty::Choice(&["tile", "none", "center", "stretch", "zoom"]), "tile", &[], How::Code, "Tile: repeated. None: its size, top left. Center. Stretch: filling the window. Zoom: as large as fits."),
    spec("auto_scroll", "AutoScroll", "Layout", Ty::Bool, "false", &[], How::Code, "Smaller than designed, the window shows scroll bars and its controls scroll."),
    spec("padding", "Padding", "Layout", Ty::Int(0, 100), "0", &[], How::Code, "Pixels kept clear round the window's edge for docked controls."),
    spec("allow_drop", "AllowDrop", "Behavior", Ty::Bool, "false", &[], How::Code, "Files dragged from Explorer can be dropped on the window - its DragDrop event."),
];

/// Whether controls of `kind` have `s`.
pub fn applies(s: &Spec, kind: Kind) -> bool {
    if s.kinds.is_empty() {
        !kind.is_component()
    } else {
        s.kinds.contains(&kind)
    }
}

/// The properties a control of `kind` has from the table, in the table's order.
pub fn of_kind(kind: Kind) -> impl Iterator<Item = &'static Spec> {
    CONTROL.iter().filter(move |s| applies(s, kind))
}

/// Property `name` of a control of `kind`.
pub fn find(kind: Kind, name: &str) -> Option<&'static Spec> {
    of_kind(kind).find(|s| s.name == name)
}

pub fn find_form(name: &str) -> Option<&'static Spec> {
    FORM.iter().find(|s| s.name == name)
}

/// A value as the pane shows it and as `phai_ui::props::apply` takes it: `true`, `12`, `left`,
/// `640, 480`.
pub fn text_of(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.clone(),
        toml::Value::Integer(n) => n.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        toml::Value::Array(a) => a.iter().map(text_of).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

/// What is wrong with value `v` for `s`, if anything.
pub fn check(s: &Spec, v: &toml::Value) -> Option<String> {
    let bad = |what: &str| Some(format!("{} {}: {what}", s.name, text_of(v)));
    match (s.ty, v) {
        (Ty::Bool, toml::Value::Boolean(_)) => None,
        (Ty::Int(lo, hi), toml::Value::Integer(n)) => (!(lo as i64..=hi as i64).contains(n)).then(|| format!("{} {n}: {lo} to {hi}", s.name)),
        (Ty::Text | Ty::Words | Ty::Button, toml::Value::String(_)) => None,
        (Ty::Choice(c), toml::Value::String(x)) => (!c.contains(&x.as_str())).then(|| format!("{} {x:?}: {}", s.name, c.join(", "))),
        (Ty::Color, toml::Value::String(x)) => (phai_ui::theme::parse_color(x).is_none() && !phai_ui::theme::is_var_color(x)).then(|| format!("{} {x:?} is not a colour - #rrggbb, rgb(...), a CSS name or var(--name)", s.name)),
        (Ty::Date, toml::Value::String(x)) => parse_date(x).is_none().then(|| format!("{} {x:?}: a day as 2026-11-19", s.name)),
        (Ty::Size, toml::Value::Array(a)) if a.len() == 2 && a.iter().all(|n| n.as_integer().is_some_and(|n| n > 0)) => None,
        (Ty::Bool, _) => bad("true or false"),
        (Ty::Int(..), _) => bad("a whole number"),
        (Ty::Size, _) => bad("[width, height]"),
        _ => bad("words in quotes"),
    }
}

/// `2026-11-19` as (year, month, day).
pub fn parse_date(s: &str) -> Option<(i32, i32, i32)> {
    let mut it = s.trim().split('-').map(|p| p.parse::<i32>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    (it.next().is_none() && (1601..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then_some((y, m, d))
}

/// What the pane's words become in the file: `None` when they are the default or empty (the
/// line is left out), an error when they are not a value of its kind.
#[allow(clippy::result_unit_err)]
pub fn parse(s: &Spec, text: &str) -> Result<Option<toml::Value>, ()> {
    let t = text.trim();
    if t.is_empty() || (t.eq_ignore_ascii_case(s.default) && !s.default.is_empty()) {
        return Ok(None);
    }
    let v = match s.ty {
        Ty::Bool => match t.to_ascii_lowercase().as_str() {
            "true" | "yes" => toml::Value::Boolean(true),
            "false" | "no" => toml::Value::Boolean(false),
            _ => return Err(()),
        },
        Ty::Int(..) => toml::Value::Integer(t.parse::<i64>().map_err(|_| ())?),
        Ty::Size => {
            let mut n = t.split([',', ';', 'x', '×', ' ']).map(str::trim).filter(|p| !p.is_empty()).map(|p| p.parse::<i64>());
            match (n.next(), n.next(), n.next()) {
                (Some(Ok(a)), Some(Ok(b)), None) => toml::Value::Array(vec![toml::Value::Integer(a), toml::Value::Integer(b)]),
                _ => return Err(()),
            }
        }
        Ty::Words => toml::Value::String(text.to_string()),
        _ => toml::Value::String(t.to_string()),
    };
    // A value equal to the default is no value: `true` for a default of "true".
    if text_of(&v) == s.default {
        return Ok(None);
    }
    match check(s, &v) {
        None => Ok(Some(v)),
        Some(_) => Err(()),
    }
}

/// The value as the words a chart's `set` takes, as Rust: `"true"`, `"12"`, `"left"`, `t("Name")`.
pub fn chart_literal(s: &Spec, v: &toml::Value) -> String {
    match (s.ty, v) {
        (Ty::Words, toml::Value::String(x)) => format!("t({x:?})"),
        _ => format!("{:?}", text_of(v)),
    }
}

/// The value as Rust, for the generated code: `true`, `12`, `"left"`, `t("Name")`.
pub fn rust_literal(s: &Spec, v: &toml::Value) -> String {
    match (s.ty, v) {
        (Ty::Words, toml::Value::String(x)) => format!("t({x:?})"),
        // A size goes to phai-ui as its words, "w, h".
        (Ty::Size, toml::Value::Array(_)) => format!("{:?}", text_of(v)),
        (_, toml::Value::String(x)) => format!("{x:?}"),
        _ => text_of(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Live Inspector (in phai-ui, which cannot read this table) writes a look of the normal
    /// state as the property this table has for it - for exactly the kinds that have it - and a
    /// property with the type this table gives it.
    #[test]
    fn the_live_inspector_writes_what_this_table_has() {
        const FIELDS: [&str; 5] = ["back_color", "fore_color", "border_color", "radius", "bold"];
        // A timer or a context menu has no window to inspect.
        for kind in Kind::ALL.into_iter().filter(|k| !k.is_component()) {
            for look in phai_ui::inspect::LOOKS {
                let css = CONTROL.iter().find(|s| matches!(s.how, How::Css(d) if d.starts_with(&format!("{look}:"))));
                match (phai_ui::inspect::form_key(kind.name(), look), css) {
                    (Some((key, _)), _) if FIELDS.contains(&key) => {}
                    (Some((key, _)), Some(s)) => assert!(s.name == key && applies(s, kind), "{} {look}", kind.name()),
                    (None, Some(s)) => assert!(!applies(s, kind), "{} {look} could be saved as {}", kind.name(), s.name),
                    (got, None) => assert!(got.is_none(), "{look}"),
                }
            }
        }
        for (name, ty) in phai_ui::props::NAMES {
            let s = CONTROL.iter().find(|s| s.name == *name).unwrap_or_else(|| panic!("{name}"));
            let want = match s.ty {
                Ty::Bool => 'b',
                Ty::Int(..) => 'n',
                _ => 't',
            };
            assert_eq!(*ty, want, "{name}");
        }
    }

    #[test]
    fn values_parse_check_and_print() {
        let ro = find(Kind::Edit, "read_only").unwrap();
        assert_eq!(parse(ro, "True"), Ok(Some(toml::Value::Boolean(true))));
        assert_eq!(parse(ro, "false"), Ok(None), "the default is no line");
        assert_eq!(parse(ro, "maybe"), Err(()));
        let ml = find(Kind::Edit, "max_length").unwrap();
        assert_eq!(parse(ml, "-3"), Err(()), "out of range");
        assert_eq!(rust_literal(ml, &parse(ml, "40").unwrap().unwrap()), "40");
        let ph = find(Kind::Edit, "placeholder").unwrap();
        assert_eq!(rust_literal(ph, &toml::Value::String("Name".into())), "t(\"Name\")");
        assert!(find(Kind::Button, "read_only").is_none(), "a button has no ReadOnly");
        assert_eq!(find(Kind::Button, "text_align").unwrap().default, "center");
        assert_eq!(find(Kind::Label, "text_align").unwrap().default, "left");
        let ms = find_form("max_size").unwrap();
        assert_eq!(text_of(&parse(ms, "800 x 600").unwrap().unwrap()), "800, 600");
        assert_eq!(parse_date("2026-11-19"), Some((2026, 11, 19)));
        assert_eq!(parse_date("19/11/2026"), None);
        assert!(find(Kind::Timer, "tooltip").is_none(), "a component has none of the controls' own");
    }

    #[test]
    fn every_name_is_once_per_kind() {
        for k in Kind::ALL {
            let names: Vec<&str> = of_kind(k).map(|s| s.name).collect();
            for (i, n) in names.iter().enumerate() {
                assert!(!names[i + 1..].contains(n), "{n} twice for {k:?}");
            }
        }
    }
}
