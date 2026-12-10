//! What the designer knows about Slint elements: palette entries, where they come from
//! (`std-widgets.slint` or built in), defaults for a new one, editable properties and
//! callbacks. Anything not listed still works: it's shown with its properties as source.

use std::borrow::Cow;

use perox_icons::Icon;

pub const STD_WIDGETS: &str = "std-widgets.slint";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PropKind {
    /// `string`
    Text,
    /// `length` (written with `px`)
    Length,
    /// `int`
    Int,
    /// `float`
    Float,
    Bool,
    Color,
    /// `[string]` model, edited one per line.
    Items,
    /// An enum; values written as-is.
    Choice(&'static [&'static str]),
    /// Anything else, edited as a `.slint` expression.
    Source,
    /// Data of a known Slint type (`[[StandardListViewItem]]`), edited as an expression;
    /// the type lets it be used from code.
    Data(&'static str),
    /// `duration` (`500ms`, `2s`), edited in milliseconds.
    Duration,
    /// `keys`: a shortcut, `@keys(Control + O)`; recorded from a key press.
    Keys,
    /// `image`: `@image-url("images/x.png")`, picked from the project's images.
    Image,
    /// A font family name (`string`), from the fonts the file imports.
    Font,
}

#[derive(Debug, Clone)]
pub struct PropSpec {
    pub name: Cow<'static, str>,
    pub kind: PropKind,
    pub help: &'static str,
}

const fn p(name: &'static str, kind: PropKind, help: &'static str) -> PropSpec {
    PropSpec {
        name: Cow::Borrowed(name),
        kind,
        help,
    }
}

/// A callback an element offers: `edited(text: string)`.
#[derive(Debug, Clone, Copy)]
pub struct Event {
    pub name: &'static str,
    /// `(name, type)`.
    pub params: &'static [(&'static str, &'static str)],
    /// It answers (a FocusScope's `key-pressed` returns `accept` or `reject`), so it's
    /// written as code that calls callbacks, not wired to one.
    pub code_only: bool,
}

const fn e(name: &'static str, params: &'static [(&'static str, &'static str)]) -> Event {
    Event {
        name,
        params,
        code_only: false,
    }
}

/// An event that answers: see [`Event::code_only`].
const fn answers(name: &'static str, params: &'static [(&'static str, &'static str)]) -> Event {
    Event {
        name,
        params,
        code_only: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Layout,
    Container,
    Widget,
    /// Menu bar, menus, items, context menus.
    Menu,
    /// Not drawn on the form (Timer): shown in the component tray under it.
    NonVisual,
}

#[derive(Debug, Clone, Copy)]
pub struct Kind {
    pub name: &'static str,
    pub icon: Icon,
    pub group: Group,
    /// Import it from `std-widgets.slint` (else it's built in).
    pub std: bool,
    pub props: &'static [PropSpec],
    pub events: &'static [Event],
}

use PropKind::*;

const BOX: &[PropSpec] = &[
    p("spacing", Length, "Gap between children"),
    p("padding", Length, "Space inside the edges"),
    p("padding-left", Length, "Overrides padding on that side"),
    p("padding-right", Length, ""),
    p("padding-top", Length, ""),
    p("padding-bottom", Length, ""),
    p(
        "alignment",
        Choice(&[
            "stretch",
            "start",
            "center",
            "end",
            "space-between",
            "space-around",
        ]),
        "Where spare space goes along the axis",
    ),
];

/// A row (or column) that wraps onto more lines when it runs out of room: cards that
/// sit side by side on a wide window and stack on a phone.
const FLEX: &[PropSpec] = &[
    p(
        "flex-direction",
        Choice(&["row", "column", "row-reverse", "column-reverse"]),
        "The way items flow (row: left to right, wrapping downwards)",
    ),
    p(
        "flex-wrap",
        Choice(&["wrap", "no-wrap", "wrap-reverse"]),
        "Wrap onto more lines when items don't fit (wrap)",
    ),
    p("spacing", Length, "Gap between items and lines"),
    p("spacing-horizontal", Length, "Overrides spacing across"),
    p("spacing-vertical", Length, "Overrides spacing down"),
    p("padding", Length, "Space inside the edges"),
    p("padding-left", Length, "Overrides padding on that side"),
    p("padding-right", Length, ""),
    p("padding-top", Length, ""),
    p("padding-bottom", Length, ""),
    p(
        "alignment",
        Choice(&[
            "start",
            "center",
            "end",
            "stretch",
            "space-between",
            "space-around",
            "space-evenly",
        ]),
        "Where spare space on a line goes (stretch: items grow by their stretch)",
    ),
    p(
        "cross-axis-alignment",
        Choice(&["stretch", "start", "center", "end"]),
        "How items sit within their line",
    ),
];

/// Extra properties for an item of a `FlexboxLayout`.
pub const FLEX_CHILD: &[PropSpec] = &[
    p(
        "layout-order",
        Int,
        "Shown in this order (lower first), whatever the order in the file",
    ),
    p(
        "cross-axis-self-alignment",
        Choice(&["auto", "stretch", "start", "center", "end"]),
        "How it sits within its line (auto: as the layout says)",
    ),
];

const GRID: &[PropSpec] = &[
    p("spacing", Length, "Gap between cells"),
    p(
        "spacing-horizontal",
        Length,
        "Gap between columns (overrides spacing)",
    ),
    p(
        "spacing-vertical",
        Length,
        "Gap between rows (overrides spacing)",
    ),
    p("padding", Length, "Space inside the edges"),
    p("padding-left", Length, "Overrides padding on that side"),
    p("padding-right", Length, ""),
    p("padding-top", Length, ""),
    p("padding-bottom", Length, ""),
];

/// Text with Markdown styling (bold, italics, code, links) and clickable links.
const STYLED: &[PropSpec] = &[
    p(
        "text",
        Source,
        "Markdown: **bold**, *italic*, `code`, [a link](https://…); from code, a slint::StyledText",
    ),
    p(
        "default-color",
        Color,
        "The colour of text without one of its own",
    ),
    p(
        "default-font-size",
        Length,
        "The size of text without one of its own",
    ),
    p("default-font-family", Font, ""),
    p("link-color", Color, "The colour of links"),
    p(
        "horizontal-alignment",
        Choice(&["left", "center", "right"]),
        "",
    ),
    p("max-lines", Int, "Lines at most (0: no limit)"),
    p("selectable", Bool, "Text can be selected and copied"),
];

const FONT: &[PropSpec] = &[
    p("text", Text, ""),
    p(
        "font-family",
        Font,
        "An imported font, or the window's default",
    ),
    p("font-size", Length, ""),
    p("font-weight", Int, "100–900 (400 normal, 700 bold)"),
    p("letter-spacing", Length, "Extra space between letters"),
    p("color", Color, ""),
    p(
        "horizontal-alignment",
        Choice(&["left", "center", "right"]),
        "",
    ),
    p(
        "vertical-alignment",
        Choice(&["top", "center", "bottom"]),
        "",
    ),
    p("wrap", Choice(&["no-wrap", "word-wrap", "char-wrap"]), ""),
    p("overflow", Choice(&["clip", "elide"]), ""),
];

pub const KINDS: &[Kind] = &[
    Kind {
        name: "VerticalBox",
        icon: Icon::Rows3,
        group: Group::Layout,
        std: true,
        props: BOX,
        events: &[],
    },
    Kind {
        name: "HorizontalBox",
        icon: Icon::Columns3,
        group: Group::Layout,
        std: true,
        props: BOX,
        events: &[],
    },
    Kind {
        name: "GridBox",
        icon: Icon::Grid3x3,
        group: Group::Layout,
        std: true,
        props: GRID,
        events: &[],
    },
    // The plain layouts: like the boxes, without the style's padding and spacing (for
    // layouts inside cards and rows that set their own).
    Kind {
        name: "VerticalLayout",
        icon: Icon::Rows3,
        group: Group::Layout,
        std: false,
        props: BOX,
        events: &[],
    },
    Kind {
        name: "HorizontalLayout",
        icon: Icon::Columns3,
        group: Group::Layout,
        std: false,
        props: BOX,
        events: &[],
    },
    Kind {
        name: "GridLayout",
        icon: Icon::Grid3x3,
        group: Group::Layout,
        std: false,
        props: GRID,
        events: &[],
    },
    Kind {
        name: "FlexboxLayout",
        icon: Icon::WrapText,
        group: Group::Layout,
        std: false,
        props: FLEX,
        events: &[],
    },
    Kind {
        name: "Rectangle",
        icon: Icon::SquareDashed,
        group: Group::Container,
        std: false,
        props: &[
            p("background", Color, "A colour, theme colour or gradient"),
            p("border-width", Length, ""),
            p("border-color", Color, ""),
            p("border-radius", Length, "Rounded corners"),
            p(
                "drop-shadow-blur",
                Length,
                "A soft shadow: how far it spreads",
            ),
            p("drop-shadow-color", Color, ""),
            p("drop-shadow-offset-x", Length, ""),
            p("drop-shadow-offset-y", Length, ""),
            p("clip", Bool, "Hide what children draw outside it"),
        ],
        events: &[],
    },
    Kind {
        name: "GroupBox",
        icon: Icon::Group,
        group: Group::Container,
        std: true,
        props: &[p("title", Text, "Shown in the frame")],
        events: &[],
    },
    Kind {
        name: "TabWidget",
        icon: Icon::PanelTop,
        group: Group::Container,
        std: true,
        props: &[p("current-index", Int, "The page shown")],
        events: &[],
    },
    Kind {
        name: "Tab",
        icon: Icon::AppWindow,
        group: Group::Container,
        std: false,
        props: &[p("title", Text, "The tab's label")],
        events: &[],
    },
    Kind {
        name: "ScrollView",
        icon: Icon::ScrollText,
        group: Group::Container,
        std: true,
        props: &[
            p("content-width", Length, "Width of the scrolled content"),
            p("content-height", Length, "Height of the scrolled content"),
        ],
        events: &[],
    },
    Kind {
        // A scrolling list of rows (a `for` repeater inside), drawn only as far as seen.
        name: "ListView",
        icon: Icon::List,
        group: Group::Container,
        std: true,
        props: &[],
        events: &[],
    },
    Kind {
        // A scrolled area without a frame or scroll bars: the viewport is moved in code
        // or by dragging.
        name: "Flickable",
        icon: Icon::ScrollText,
        group: Group::Container,
        std: false,
        props: &[
            p("viewport-width", Length, "Width of the scrolled content"),
            p("viewport-height", Length, "Height of the scrolled content"),
            p("interactive", Bool, "(true) Dragging scrolls it"),
        ],
        events: &[],
    },
    Kind {
        name: "Text",
        icon: Icon::Type,
        group: Group::Widget,
        std: false,
        props: FONT,
        events: &[],
    },
    Kind {
        name: "StyledText",
        icon: Icon::LetterText,
        group: Group::Widget,
        std: false,
        props: STYLED,
        events: &[e("link-clicked", &[("link", "string")])],
    },
    Kind {
        name: "Button",
        icon: Icon::RectangleHorizontal,
        group: Group::Widget,
        std: true,
        props: &[
            p("text", Text, ""),
            p("primary", Bool, "The default action's look"),
            p("checkable", Bool, "Stays down when clicked"),
            p("checked", Bool, ""),
            p("icon", Image, "Shown before the text"),
            p(
                "colorize-icon",
                Bool,
                "Tints the icon with the text's colour",
            ),
        ],
        events: &[e("clicked", &[])],
    },
    Kind {
        name: "LineEdit",
        icon: Icon::TextCursorInput,
        group: Group::Widget,
        std: true,
        props: &[
            p("text", Text, ""),
            p("placeholder-text", Text, "Shown while empty"),
            p(
                "input-type",
                Choice(&["text", "password", "number", "decimal"]),
                "",
            ),
            p("read-only", Bool, ""),
            p("font-size", Length, ""),
            p(
                "horizontal-alignment",
                Choice(&["left", "center", "right"]),
                "",
            ),
        ],
        events: &[
            e("edited", &[("text", "string")]),
            e("accepted", &[("text", "string")]),
        ],
    },
    Kind {
        // The plain editable text under LineEdit and TextEdit: no frame, no scrolling,
        // every colour yours (an editor over its own highlighting, say).
        name: "TextInput",
        icon: Icon::TextCursorInput,
        group: Group::Widget,
        std: false,
        props: &[
            p("text", Text, ""),
            p(
                "font-family",
                Font,
                "An imported font, or the window's default",
            ),
            p("font-size", Length, ""),
            p(
                "color",
                Color,
                "Of the text (and, on most systems, the caret)",
            ),
            p("single-line", Bool, "One line (Return accepts), or many"),
            p("read-only", Bool, ""),
            p("wrap", Choice(&["no-wrap", "word-wrap", "char-wrap"]), ""),
            p("selection-background-color", Color, ""),
            p("selection-foreground-color", Color, ""),
            p("text-cursor-width", Length, ""),
        ],
        events: &[
            e("edited", &[]),
            e("accepted", &[]),
            e("cursor-position-changed", &[("position", "Point")]),
        ],
    },
    Kind {
        name: "TextEdit",
        icon: Icon::LetterText,
        group: Group::Widget,
        std: true,
        props: &[
            p("text", Text, ""),
            p("placeholder-text", Text, "Shown while empty"),
            p("read-only", Bool, ""),
            p("wrap", Choice(&["no-wrap", "word-wrap", "char-wrap"]), ""),
            p("font-size", Length, ""),
        ],
        events: &[e("edited", &[("text", "string")])],
    },
    Kind {
        name: "StandardButton",
        icon: Icon::RectangleHorizontal,
        group: Group::Widget,
        std: true,
        props: &[p(
            "kind",
            Choice(&[
                "ok", "cancel", "apply", "close", "reset", "help", "yes", "no", "abort", "retry",
                "ignore",
            ]),
            "Label, icon and role in a Dialog",
        )],
        events: &[e("clicked", &[])],
    },
    Kind {
        name: "CheckBox",
        icon: Icon::SquareCheck,
        group: Group::Widget,
        std: true,
        props: &[p("text", Text, ""), p("checked", Bool, "")],
        events: &[e("toggled", &[])],
    },
    Kind {
        name: "Switch",
        icon: Icon::ToggleLeft,
        group: Group::Widget,
        std: true,
        props: &[p("text", Text, ""), p("checked", Bool, "")],
        events: &[e("toggled", &[])],
    },
    Kind {
        name: "ComboBox",
        icon: Icon::SquareChevronDown,
        group: Group::Widget,
        std: true,
        props: &[
            p("model", Items, "One per line"),
            p("current-index", Int, ""),
        ],
        events: &[e("selected", &[("current-value", "string")])],
    },
    Kind {
        name: "SpinBox",
        icon: Icon::Hash,
        group: Group::Widget,
        std: true,
        props: &[
            p("value", Int, ""),
            p("minimum", Int, "(0)"),
            p("maximum", Int, "(100)"),
            p("step-size", Int, "(1)"),
        ],
        events: &[e("edited", &[("value", "int")])],
    },
    Kind {
        name: "Slider",
        icon: Icon::SlidersHorizontal,
        group: Group::Widget,
        std: true,
        props: &[
            p("value", Float, ""),
            p("minimum", Float, "(0)"),
            p("maximum", Float, "(100)"),
            p("step", Float, "(1)"),
            p("orientation", Choice(&["horizontal", "vertical"]), ""),
        ],
        events: &[
            e("changed", &[("value", "float")]),
            e("released", &[("value", "float")]),
        ],
    },
    Kind {
        name: "ProgressIndicator",
        icon: Icon::Gauge,
        group: Group::Widget,
        std: true,
        props: &[p("progress", Float, "0 to 1"), p("indeterminate", Bool, "")],
        events: &[],
    },
    Kind {
        // Slint's credit, which its royalty-free licence asks for in an About box.
        name: "AboutSlint",
        icon: Icon::Info,
        group: Group::Widget,
        std: true,
        props: &[],
        events: &[],
    },
    Kind {
        name: "Spinner",
        icon: Icon::LoaderCircle,
        group: Group::Widget,
        std: true,
        props: &[p("progress", Float, "0 to 1"), p("indeterminate", Bool, "")],
        events: &[],
    },
    Kind {
        name: "StandardListView",
        icon: Icon::List,
        group: Group::Widget,
        std: true,
        props: &[
            p(
                "model",
                Data("[StandardListViewItem]"),
                "[{ text: \"a\" }, …]",
            ),
            p("current-item", Int, "Selected row (-1: none)"),
        ],
        events: &[e("current-item-changed", &[("current-item", "int")])],
    },
    Kind {
        name: "StandardTableView",
        icon: Icon::Table,
        group: Group::Widget,
        std: true,
        props: &[
            p("columns", Data("[TableColumn]"), "[{ title: \"Name\" }, …]"),
            p(
                "rows",
                Data("[[StandardListViewItem]]"),
                "[[{ text: \"a\" }, …], …]",
            ),
            p("current-row", Int, "Selected row (-1: none)"),
        ],
        events: &[
            e("current-row-changed", &[("current-row", "int")]),
            e("sort-ascending", &[("column", "int")]),
            e("sort-descending", &[("column", "int")]),
        ],
    },
    Kind {
        name: "Path",
        icon: Icon::ChartSpline,
        group: Group::Widget,
        std: false,
        props: &[
            p("commands", Text, "SVG path data: M 0 80 L 50 20 …"),
            p("stroke", Color, ""),
            p("stroke-width", Length, ""),
            p("fill", Color, ""),
            p(
                "viewbox-width",
                Float,
                "Width of the commands' coordinate space",
            ),
            p(
                "viewbox-height",
                Float,
                "Height of the commands' coordinate space",
            ),
            p("viewbox-x", Float, ""),
            p("viewbox-y", Float, ""),
            p(
                "fit",
                Choice(&["contain", "cover", "fill", "preserve"]),
                "How the view box fits the element: contain keeps its shape, fill stretches it",
            ),
        ],
        events: &[],
    },
    Kind {
        name: "Image",
        icon: Icon::Image,
        group: Group::Widget,
        std: false,
        props: &[
            p("source", Image, "An image in the project"),
            p(
                "image-fit",
                Choice(&["fill", "contain", "cover", "preserve"]),
                "",
            ),
            p("colorize", Color, "Tint (for icons)"),
        ],
        events: &[],
    },
    Kind {
        name: "Canvas",
        icon: Icon::Paintbrush,
        group: Group::Widget,
        std: false,
        props: &[p(
            "image-fit",
            Choice(&["fill", "contain", "cover", "preserve"]),
            "",
        )],
        events: &[],
    },
    Kind {
        name: "View3D",
        icon: Icon::Cube,
        group: Group::Widget,
        std: false,
        props: &[],
        events: &[],
    },
    Kind {
        name: "TouchArea",
        icon: Icon::SquareMousePointer,
        group: Group::Container,
        std: false,
        props: &[p(
            "mouse-cursor",
            Choice(&["default", "pointer", "text", "move"]),
            "",
        )],
        events: &[
            e("clicked", &[]),
            e("double-clicked", &[]),
            e("moved", &[]),
            e("pointer-event", &[("event", "PointerEvent")]),
            // The mouse wheel or a trackpad's scroll: answers accept or reject.
            answers("scroll-event", &[("event", "PointerScrollEvent")]),
        ],
    },
    Kind {
        name: "FocusScope",
        icon: Icon::Keyboard,
        group: Group::Container,
        std: false,
        props: &[
            p("enabled", Bool, "Takes keys at all"),
            p("focus-on-click", Bool, "A click inside gives it the keys"),
            p("focus-on-tab-navigation", Bool, "Tab can give it the keys"),
        ],
        events: &[
            answers("key-pressed", &[("event", "KeyEvent")]),
            answers("key-released", &[("event", "KeyEvent")]),
        ],
    },
    Kind {
        name: "ToolBar",
        icon: Icon::LayoutDashboard,
        group: Group::Menu,
        std: true,
        props: BOX,
        events: &[],
    },
    Kind {
        name: "MenuBar",
        icon: Icon::PanelTop,
        group: Group::Menu,
        std: false,
        props: &[],
        events: &[],
    },
    Kind {
        name: "Menu",
        icon: Icon::SquareMenu,
        group: Group::Menu,
        std: false,
        props: &[
            p("title", Text, ""),
            p("enabled", Bool, "(true)"),
            p("icon", Image, ""),
        ],
        events: &[],
    },
    Kind {
        name: "MenuItem",
        icon: Icon::Menu,
        group: Group::Menu,
        std: false,
        props: &[
            p("title", Text, ""),
            p("shortcut", Keys, "Menu bar items only"),
            p("enabled", Bool, "(true)"),
            p("checkable", Bool, "Toggles `checked` when chosen"),
            p("checked", Bool, ""),
            p("icon", Image, ""),
        ],
        events: &[e("activated", &[])],
    },
    Kind {
        name: "MenuSeparator",
        icon: Icon::SeparatorHorizontal,
        group: Group::Menu,
        std: false,
        props: &[],
        events: &[],
    },
    Kind {
        name: "ContextMenuArea",
        icon: Icon::MousePointerClick,
        group: Group::Menu,
        std: false,
        props: &[p("enabled", Bool, "(true)")],
        events: &[],
    },
    Kind {
        name: "Timer",
        icon: Icon::Timer,
        group: Group::NonVisual,
        std: false,
        props: &[
            p("interval", Duration, "Time between triggers"),
            p("running", Bool, "(true)"),
        ],
        events: &[e("triggered", &[])],
    },
    // Slint's date and time pickers: popups, drawn only while open (`picker.show()`),
    // so they sit in the tray with Timer; x and y place them when they open.
    Kind {
        name: "DatePickerPopup",
        icon: Icon::Calendar,
        group: Group::NonVisual,
        std: true,
        props: &[
            p("title", Text, "Above the calendar"),
            p("x", Length, "Where it opens, from the left"),
            p("y", Length, "Where it opens, from the top"),
        ],
        events: &[e("accepted", &[("date", "Date")]), e("canceled", &[])],
    },
    Kind {
        name: "TimePickerPopup",
        icon: Icon::Clock,
        group: Group::NonVisual,
        std: true,
        props: &[
            p("title", Text, "Above the clock"),
            p("use-24-hour-format", Bool, ""),
            p("x", Length, "Where it opens, from the left"),
            p("y", Length, "Where it opens, from the top"),
        ],
        events: &[e("accepted", &[("time", "Time")]), e("canceled", &[])],
    },
];

pub const WINDOW: Kind = Kind {
    name: "Window",
    icon: Icon::AppWindow,
    group: Group::Container,
    std: false,
    props: &[
        p("title", Text, "Title bar text"),
        p("preferred-width", Length, "Initial width"),
        p("preferred-height", Length, "Initial height"),
        p("min-width", Length, ""),
        p("min-height", Length, ""),
        p("background", Color, ""),
        p("icon", Image, ""),
        p(
            "default-font-family",
            Font,
            "Font for all text in the window",
        ),
        p("default-font-size", Length, ""),
    ],
    events: &[],
};

pub const DIALOG: Kind = Kind {
    name: "Dialog",
    icon: Icon::MessageSquareWarning,
    group: Group::Container,
    std: false,
    props: WINDOW.props,
    events: &[],
};

/// The Slint type to expose a property as, or `None` if the inspector can't yet.
pub fn slint_type(spec: &PropSpec) -> Option<&'static str> {
    Some(match spec.kind {
        Text => "string",
        Length => "length",
        Int => "int",
        Float => "float",
        Bool => "bool",
        // Colors on elements are brushes (`color`, `background`, `border-color`…).
        Color => "brush",
        Items => "[string]",
        Data(ty) => ty,
        Duration => "duration",
        Image => "image",
        Font => "string",
        Choice(_) | Source | Keys => return None,
    })
}

/// The Slint enum a choice property takes (`input-type` → `InputType`), for writing a
/// value qualified when a bare one would name an element instead.
pub fn enum_type(prop: &str) -> Option<&'static str> {
    Some(match prop {
        "input-type" => "InputType",
        "horizontal-alignment" => "TextHorizontalAlignment",
        "vertical-alignment" => "TextVerticalAlignment",
        "wrap" => "TextWrap",
        "overflow" => "TextOverflow",
        "image-fit" | "fit" => "ImageFit",
        "alignment" => "LayoutAlignment",
        "accessible-role" => "AccessibleRole",
        "mouse-cursor" => "MouseCursor",
        "kind" => "StandardButtonKind",
        "flex-direction" => "FlexboxLayoutDirection",
        "flex-wrap" => "FlexboxLayoutWrap",
        "cross-axis-alignment" | "cross-axis-self-alignment" => "CrossAxisAlignment",
        _ => return None,
    })
}

/// Properties Slint lets you bind but not alias with `<=>` (`Path.commands`): using them
/// from code means binding them to a root property instead.
pub fn binding_only(kind: &str, prop: &str) -> bool {
    matches!((kind, prop), ("Path", "commands"))
}

/// Size properties every element accepts.
pub const COMMON: &[PropSpec] = &[
    p("width", Length, "Fixed width"),
    p("height", Length, "Fixed height"),
    p("min-width", Length, ""),
    p("max-width", Length, ""),
    p("min-height", Length, ""),
    p("max-height", Length, ""),
    p("preferred-width", Length, ""),
    p("preferred-height", Length, ""),
    p("visible", Bool, "(true)"),
    // Every element has one (a Path's steam, a Text that fades), not only rectangles.
    p("opacity", Float, "0 (invisible) to 1"),
    p("enabled", Bool, "(true) for widgets"),
];

/// What a screen reader says an element is (`accessible-role: button`) and calls it.
pub const ACCESSIBILITY: &[PropSpec] = &[
    p(
        "accessible-role",
        Choice(&[
            "none",
            "button",
            "checkbox",
            "combobox",
            "groupbox",
            "image",
            "list",
            "list-item",
            "slider",
            "spinbox",
            "switch",
            "radio-button",
            "radio-group",
            "tab",
            "tab-list",
            "tab-panel",
            "text",
            "text-input",
            "table",
            "tree",
            "progress-indicator",
            "navigation",
            "main",
            "search",
            "region",
        ]),
        "What it is to a screen reader",
    ),
    p("accessible-label", Text, "What a screen reader calls it"),
    p(
        "accessible-description",
        Text,
        "More about it, read after the label",
    ),
];

/// Position of a child of a container without a layout.
pub const FREE_CHILD: &[PropSpec] = &[
    p("x", Length, "From the parent's left"),
    p("y", Length, "From the parent's top"),
];

/// Properties of a child of a layout.
pub const LAYOUT_CHILD: &[PropSpec] = &[
    p("horizontal-stretch", Float, "Share of spare width"),
    p("vertical-stretch", Float, "Share of spare height"),
];

/// Extra properties for a child of a `GridBox`.
pub const GRID_CHILD: &[PropSpec] = &[
    p("row", Int, "0-based"),
    p("col", Int, "0-based"),
    p("rowspan", Int, ""),
    p("colspan", Int, ""),
];

pub fn kind(name: &str) -> Option<&'static Kind> {
    match name {
        "Window" => Some(&WINDOW),
        "Dialog" => Some(&DIALOG),
        _ => KINDS.iter().find(|k| k.name == name),
    }
}

pub fn icon(name: &str) -> Icon {
    // The plain layouts (no style padding) look like their Box cousins.
    let name = match name {
        "VerticalLayout" => "VerticalBox",
        "HorizontalLayout" => "HorizontalBox",
        "GridLayout" => "GridBox",
        n => n,
    };
    kind(name).map_or(Icon::Puzzle, |k| k.icon)
}

thread_local! {
    /// The project's components that take children (`@children`), with the kind of the
    /// element holding the slot (a layout lays them out; anything else places them by
    /// `x`/`y`). Set by the designer as it lists the project's components.
    static CUSTOM_CONTAINERS: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Tells the catalog which project components take children (see `CUSTOM_CONTAINERS`).
pub fn set_custom_containers(list: Vec<(String, String)>) {
    CUSTOM_CONTAINERS.with(|c| *c.borrow_mut() = list);
}

/// For a project component that takes children: the kind of element its slot is in.
fn custom_slot(kind: &str) -> Option<String> {
    CUSTOM_CONTAINERS.with(|c| {
        c.borrow()
            .iter()
            .find(|(n, _)| n == kind)
            .map(|(_, k)| k.clone())
    })
}

/// Layouts place their children; everything else that takes children places them by
/// `x`/`y` (free placement).
pub fn is_layout(kind: &str) -> bool {
    if let Some(slot) = custom_slot(kind) {
        return is_layout(&slot);
    }
    matches!(
        kind,
        "VerticalBox"
            | "HorizontalBox"
            | "GridBox"
            | "VerticalLayout"
            | "HorizontalLayout"
            | "GridLayout"
            | "FlexboxLayout"
            | "GroupBox"
    )
}

/// `GroupBox` lays its children out in a single grid cell, so it takes one (usually a
/// layout).
pub fn takes_one_child(kind: &str) -> bool {
    matches!(kind, "GroupBox" | "ScrollView")
}

/// Kinds that accept children; `TabWidget` takes only `Tab`s, and `Tab` goes nowhere else.
pub fn accepts(parent: &str, child: &str) -> bool {
    match (parent, child) {
        ("MenuBar", _) => child == "Menu",
        ("Menu", _) => matches!(child, "Menu" | "MenuItem" | "MenuSeparator"),
        (_, "MenuBar") => parent == "Window",
        // A context menu's own menu goes in its area; elsewhere a Menu means nothing.
        ("ContextMenuArea", "Menu") => true,
        (_, "Menu" | "MenuItem" | "MenuSeparator") => false,
        ("TabWidget", _) => child == "Tab",
        (_, "Tab") => false,
        (
            "Window" | "Dialog" | "PopupWindow" | "Rectangle" | "Tab" | "TouchArea" | "GroupBox"
            | "ScrollView" | "Flickable" | "ListView" | "ContextMenuArea",
            _,
        ) => true,
        _ if custom_slot(parent).is_some() => true,
        _ => is_layout(parent),
    }
}

/// Elements that aren't drawn on the form, shown in the component tray instead: they
/// live at the top of the root, out of any layout.
pub fn is_non_visual(kind: &str) -> bool {
    matches!(
        kind,
        "Timer" | "MenuBar" | "DatePickerPopup" | "TimePickerPopup"
    )
}

/// Menus and their items: no place on the canvas of their own (the menu bar is drawn
/// by Slint above the content).
pub fn is_menu_part(kind: &str) -> bool {
    matches!(kind, "MenuBar" | "Menu" | "MenuItem" | "MenuSeparator")
}

/// Has no size or position of its own (no geometry properties in the inspector).
pub fn has_geometry(kind: &str) -> bool {
    !is_non_visual(kind) && !is_menu_part(kind)
}

/// Is a container that places children by `x`/`y`.
pub fn is_free(kind: &str) -> bool {
    !is_layout(kind) && accepts(kind, "Rectangle")
}

/// The axis children flow along in a layout.
pub fn is_horizontal(kind: &str) -> bool {
    if let Some(slot) = custom_slot(kind) {
        return is_horizontal(&slot);
    }
    // A FlexboxLayout flows across first (row), unless told otherwise.
    matches!(kind, "HorizontalBox" | "HorizontalLayout" | "FlexboxLayout")
}

pub fn is_grid(kind: &str) -> bool {
    if let Some(slot) = custom_slot(kind) {
        return is_grid(&slot);
    }
    matches!(kind, "GridBox" | "GridLayout")
}

/// Properties a freshly dropped element gets, as expressions.
pub fn defaults(kind: &str) -> Vec<(String, String)> {
    let s = |k: &str, v: &str| (k.to_owned(), perox_slint::syntax::quote(v));
    let n = |k: &str, v: &str| (k.to_owned(), v.to_owned());
    match kind {
        "Text" => vec![s("text", "Label")],
        "StyledText" => vec![n("text", "@markdown(\"Some **bold** and *italic* text\")")],
        "Button" => vec![s("text", "Button")],
        "StandardButton" => vec![n("kind", "ok")],
        "CheckBox" => vec![s("text", "Check box")],
        "Switch" => vec![s("text", "Switch")],
        "GroupBox" => vec![s("title", "Group")],
        "Tab" => vec![s("title", "Page")],
        "ComboBox" => vec![n("model", "[\"One\", \"Two\", \"Three\"]")],
        "StandardListView" => vec![n(
            "model",
            "[{ text: \"One\" }, { text: \"Two\" }, { text: \"Three\" }]",
        )],
        "StandardTableView" => vec![
            n("columns", "[{ title: \"Name\" }, { title: \"Value\" }]"),
            n(
                "rows",
                "[[{ text: \"One\" }, { text: \"1\" }], [{ text: \"Two\" }, { text: \"2\" }]]",
            ),
        ],
        "Path" => vec![
            s("commands", "M 0 80 L 25 45 L 50 60 L 75 25 L 100 35"),
            n("viewbox-width", "100"),
            n("viewbox-height", "100"),
            n("stroke", "#3b82f6"),
            n("stroke-width", "2px"),
        ],
        "Slider" => vec![n("value", "50")],
        "ProgressIndicator" => vec![n("progress", "0.5")],
        "Rectangle" => vec![n("border-width", "1px"), n("border-color", "#80808080")],
        "Menu" => vec![s("title", "Menu")],
        "MenuItem" => vec![s("title", "Item")],
        "Timer" => vec![n("interval", "1s")],
        "Canvas" | "View3D" => vec![n("image-fit", "fill")],
        "ToolBar" => vec![
            n("alignment", "start"),
            n("padding", "4px"),
            n("spacing", "4px"),
        ],
        _ => Vec::new(),
    }
}

/// Starting size for an element dropped into a free area, when it has no natural size.
pub fn free_default_size(kind: &str) -> Option<(f64, f64)> {
    match kind {
        "Rectangle" | "GroupBox" | "VerticalBox" | "HorizontalBox" | "GridBox" | "TouchArea"
        | "ScrollView" => Some((200.0, 120.0)),
        "TabWidget" => Some((280.0, 180.0)),
        "StandardListView" | "TextEdit" => Some((160.0, 120.0)),
        "StandardTableView" => Some((260.0, 140.0)),
        "Path" => Some((160.0, 100.0)),
        "View3D" => Some((320.0, 240.0)),
        _ => None,
    }
}

/// Starting size for an element dropped into a row or column (a box or layout), when it
/// has no natural size there: squeezed to nothing, it couldn't be seen or clicked. Only
/// the size along the layout is set (`preferred-height` in a column).
pub fn layout_default_size(kind: &str) -> Option<(f64, f64)> {
    match kind {
        "Rectangle" | "TouchArea" | "ContextMenuArea" | "Flickable" | "ListView" => {
            Some((200.0, 120.0))
        }
        // An empty plain layout has no size at all; children give it one.
        "VerticalLayout" | "HorizontalLayout" | "GridLayout" | "FlexboxLayout" => {
            Some((160.0, 60.0))
        }
        "TabWidget" => Some((280.0, 180.0)),
        "TextEdit" => Some((160.0, 120.0)),
        "Path" => Some((160.0, 100.0)),
        "Image" | "Canvas" => Some((200.0, 150.0)),
        "View3D" => Some((320.0, 240.0)),
        _ => None,
    }
}

/// Palette entries that are templates of a real element: `ToolBar` is a `HorizontalBox`
/// with toolbar spacing, named `toolbar`.
pub fn template(kind: &str) -> Option<(&'static str, &'static str)> {
    match kind {
        "ToolBar" => Some(("HorizontalBox", "toolbar")),
        // An Image the code draws into (see `canvas`).
        "Canvas" => Some(("Image", "canvas")),
        // An Image a 3D view draws into, with its pointer wired (see `canvas::wire_view3d`).
        "View3D" => Some(("Image", "viewport")),
        _ => None,
    }
}

/// `LineEdit` → `line-edit`, `TabWidget` → `tab-widget`.
pub fn kebab(kind: &str) -> String {
    let mut out = String::new();
    for (i, c) in kind.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `line-edit` → `line_edit`: Rust-friendly names for ids and handlers.
pub fn snake(kind: &str) -> String {
    kebab(kind).replace('-', "_")
}

/// Elements that usually need an id (code reads or handles them). Layouts, containers
/// and labels stay anonymous until you name them.
pub fn wants_id(kind: &str) -> bool {
    !matches!(
        kind,
        "VerticalBox"
            | "HorizontalBox"
            | "GridBox"
            | "VerticalLayout"
            | "HorizontalLayout"
            | "GridLayout"
            | "FlexboxLayout"
            | "Rectangle"
            | "GroupBox"
            | "Tab"
            | "Text"
            | "ScrollView"
            | "Spinner"
            | "StandardButton"
            | "MenuBar"
            | "Menu"
            | "MenuSeparator"
            | "ContextMenuArea"
    )
}

/// The events of a kind, falling back to nothing for unknown kinds.
pub fn events(kind: &str) -> &'static [Event] {
    self::kind(kind).map_or(&[], |k| k.events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containment_rules() {
        assert!(accepts("VerticalBox", "Button"));
        assert!(accepts("TabWidget", "Tab"));
        assert!(!accepts("TabWidget", "Button"));
        assert!(!accepts("VerticalBox", "Tab"));
        assert!(!accepts("Button", "Text"));
        assert!(is_free("Window") && is_free("Rectangle") && is_free("Tab"));
        assert!(!is_free("VerticalBox") && !is_free("Button"));
        assert_eq!(kebab("StandardListView"), "standard-list-view");
        assert_eq!(snake("LineEdit"), "line_edit");
        assert!(accepts("Window", "MenuBar") && !accepts("Dialog", "MenuBar"));
        assert!(!accepts("VerticalBox", "MenuBar") && !accepts("VerticalBox", "MenuItem"));
        assert!(accepts("MenuBar", "Menu") && !accepts("MenuBar", "MenuItem"));
        assert!(accepts("Menu", "MenuItem") && accepts("Menu", "Menu"));
        assert!(accepts("ContextMenuArea", "Menu") && accepts("ContextMenuArea", "VerticalBox"));
        assert!(!accepts("MenuItem", "Text"));
        assert!(is_non_visual("Timer") && !has_geometry("MenuItem") && has_geometry("Button"));
        // A project component with `@children` in a VerticalBox: a vertical container.
        assert!(!accepts("Card", "Text"));
        set_custom_containers(vec![("Card".into(), "VerticalBox".into())]);
        assert!(accepts("Card", "Text") && is_layout("Card") && !is_horizontal("Card"));
        set_custom_containers(vec![("Panel".into(), "Rectangle".into())]);
        assert!(accepts("Panel", "Text") && is_free("Panel"));
        set_custom_containers(Vec::new());
    }

    /// A Button's icon tint is set in the inspector (Expense Tracker's icon buttons;
    /// the usability suite found no field for it).
    #[test]
    fn a_button_offers_colorize_icon() {
        let b = kind("Button").unwrap();
        assert!(
            b.props
                .iter()
                .any(|p| p.name == "colorize-icon" && matches!(p.kind, PropKind::Bool))
        );
    }

    /// A StandardListView's rows can be set and used from code (Graphing Calculator's
    /// history; the usability suite found no way to expose them).
    #[test]
    fn a_standard_list_view_offers_its_model() {
        let k = kind("StandardListView").unwrap();
        let m = k.props.iter().find(|p| p.name == "model").expect("model");
        assert_eq!(slint_type(m), Some("[StandardListViewItem]"));
    }
}
