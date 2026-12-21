//! The designer driven headlessly with synthetic mouse and keyboard input. Each
//! gesture must turn into a minimal edit of the `.slint` text.

use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use perox_designer::{Action, Designer};

/// `(component, method, params)` of each "open handler" request.
type Opened = Vec<(String, String, Vec<(String, String)>)>;

struct Harness {
    ctx: egui::Context,
    designer: Designer,
    src: String,
    opened: Opened,
    path: std::path::PathBuf,
    /// The window, in points.
    size: egui::Vec2,
}

impl Harness {
    fn new(src: &str) -> Self {
        Self::at(src, std::path::Path::new("main.slint"))
    }

    fn at(src: &str, path: &std::path::Path) -> Self {
        let mut h = Self {
            ctx: egui::Context::default(),
            designer: Designer::new(),
            src: src.to_owned(),
            opened: Vec::new(),
            path: path.to_owned(),
            size: vec2(1400.0, 1200.0),
        };
        h.frame(vec![]);
        h.frame(vec![]);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events,
            ..Default::default()
        };
        let mut actions = Vec::new();
        let (designer, src, path) = (&mut self.designer, &self.src, &self.path);
        let mut out = self.ctx.run_ui(input, |ui| {
            actions = designer.show(ui, src, path);
        });
        out.textures_delta.clear();
        for a in actions {
            match a {
                Action::Edit(edits) => self.src = perox_slint::edit::apply(&self.src, &edits),
                Action::OpenHandler {
                    form,
                    method,
                    params,
                } => self.opened.push((form, method, params)),
                Action::Undo | Action::Redo | Action::Renamed { .. } => {}
            }
        }
    }

    fn rect(&self, path: &[usize]) -> Rect {
        self.designer
            .layout
            .elements
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, r)| *r)
            .unwrap_or_else(|| panic!("{path:?} not drawn"))
    }

    /// A palette entry, scrolled into sight first.
    fn palette(&mut self, kind: &str) -> Rect {
        let kind = kind.to_owned();
        self.in_palette(move |h| {
            h.designer
                .layout
                .palette
                .iter()
                .find(|(k, _)| *k == kind)
                .map(|(_, r)| *r)
        })
    }

    /// Scrolls the palette with the wheel, as a person does, until `find` gives a rect
    /// inside its visible part; that rect.
    fn in_palette(&mut self, find: impl Fn(&Harness) -> Option<Rect>) -> Rect {
        for _ in 0..40 {
            let seen = self
                .designer
                .layout
                .panels
                .iter()
                .find(|(k, _)| *k == "palette")
                .map(|(_, r)| *r)
                .expect("the palette is drawn");
            if let Some(r) = find(self)
                && seen.contains(r.center())
            {
                // Scrolling eases in over a few frames: only where it has settled.
                self.frame(vec![]);
                if find(self) == Some(r) {
                    return r;
                }
                continue;
            }
            let down = find(self).is_none_or(|r| r.center().y > seen.center().y);
            self.frame(vec![
                Event::PointerMoved(seen.center()),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, if down { -60.0 } else { 60.0 }),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                },
            ]);
        }
        panic!("not shown in the palette")
    }

    fn button(at: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Self::button(at, true)]);
        self.frame(vec![Self::button(at, false)]);
        // Settled: a selection widens the properties (a frame later), which re-centres
        // the form.
        self.frame(vec![]);
        self.frame(vec![]);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![Self::button(from, true)]);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            self.frame(vec![Event::PointerMoved(from + (to - from) * t)]);
        }
        self.frame(vec![Self::button(to, false)]);
        self.frame(vec![]);
        self.frame(vec![]);
    }

    /// A finger's drag: as `drag`, but lifting ends the pointer in the same frame (a
    /// touch has no hover after it lifts), as egui gets it on Android.
    fn touch_drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from), Self::button(from, true)]);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            self.frame(vec![Event::PointerMoved(from + (to - from) * t)]);
        }
        self.frame(vec![Self::button(to, false), Event::PointerGone]);
        self.frame(vec![]);
        self.frame(vec![]);
    }

    fn key(&mut self, key: egui::Key) {
        let ev = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![ev(true)]);
        self.frame(vec![ev(false)]);
    }
}

const FORM: &str = "// keep this comment\nimport { Button, VerticalBox } from \"std-widgets.slint\";\nexport component Main inherits Window {\n    title: \"T\";\n    width: 400px;\n    height: 300px;\n\n    VerticalBox {\n        a := Button { text: \"A\"; }\n        b := Button { text: \"B\"; }\n    }\n}\n";

fn parse(src: &str) -> perox_slint::Component {
    let d = perox_slint::parse(src);
    assert!(d.errors.is_empty(), "{src}\n{:?}", d.errors);
    d.components.into_iter().next().unwrap()
}

#[test]
fn the_canvas_shows_slint_and_knows_where_elements_are() {
    let h = Harness::new(FORM);
    assert!(
        h.designer.preview.diagnostics.is_empty(),
        "{:?}",
        h.designer.preview.diagnostics
    );
    let w = h.rect(&[]);
    assert_eq!(w.size(), vec2(400.0, 300.0));
    let (a, b) = (h.rect(&[0, 0]), h.rect(&[0, 1]));
    assert!(w.contains_rect(a) && w.contains_rect(b));
    assert!(a.bottom() <= b.top(), "a above b: {a:?} {b:?}");
}

#[test]
fn drag_from_the_palette_inserts_between_widgets() {
    let mut h = Harness::new(FORM);
    let a = h.rect(&[0, 0]);
    let from = h.palette("Text").center();
    // Lower half of `a`: lands between a and b.
    h.drag(from, a.center() + vec2(0.0, a.height() * 0.3));
    let c = parse(&h.src);
    let kinds: Vec<_> = c
        .at(&[0])
        .unwrap()
        .children
        .iter()
        .map(|c| c.kind.as_str())
        .collect();
    assert_eq!(kinds, ["Button", "Text", "Button"], "{}", h.src);
    assert!(h.src.starts_with("// keep this comment\n"));
    assert_eq!(h.designer.selected, Some(vec![0, 1]));
}

#[test]
fn dropping_a_std_widget_imports_it() {
    let mut h = Harness::new(FORM);
    let a = h.rect(&[0, 0]);
    let from = h.palette("LineEdit").center();
    h.drag(from, a.center() + vec2(0.0, a.height() * 0.3));
    assert!(
        h.src
            .contains("import { Button, VerticalBox, LineEdit } from"),
        "{}",
        h.src
    );
    assert!(h.src.contains("line_edit1 := LineEdit { }"), "{}", h.src);
    assert!(
        h.designer.preview.diagnostics.is_empty(),
        "{:?}",
        h.designer.preview.diagnostics
    );
}

#[test]
fn double_click_opens_the_handler() {
    let mut h = Harness::new(FORM);
    let b = h.rect(&[0, 1]).center();
    h.frame(vec![Event::PointerMoved(b)]);
    h.frame(vec![Harness::button(b, true)]);
    h.frame(vec![Harness::button(b, false)]);
    h.frame(vec![Harness::button(b, true)]);
    h.frame(vec![Harness::button(b, false)]);
    h.frame(vec![]);
    // The button's `clicked` is wired to a root callback, and its Rust method opens.
    assert!(h.src.contains("callback b_clicked();"), "{}", h.src);
    assert!(
        h.src.contains("clicked => { root.b_clicked(); }"),
        "{}",
        h.src
    );
    assert_eq!(h.opened.first().map(|o| o.1.as_str()), Some("b_clicked"));
}

#[test]
fn click_selects_and_delete_removes() {
    let mut h = Harness::new(FORM);
    let b = h.rect(&[0, 1]);
    h.click(b.center());
    assert_eq!(h.designer.selected, Some(vec![0, 1]));
    h.key(egui::Key::Delete);
    assert!(!h.src.contains("b := Button"), "{}", h.src);
    assert!(h.src.contains("a := Button"));
    assert_eq!(h.designer.selected, Some(vec![0]));
}

#[test]
fn dragging_a_widget_moves_it() {
    let mut h = Harness::new(FORM);
    let a = h.rect(&[0, 0]);
    let b = h.rect(&[0, 1]);
    h.drag(a.center(), b.center() + vec2(0.0, b.height() * 0.4));
    let c = parse(&h.src);
    let ids: Vec<_> = c
        .at(&[0])
        .unwrap()
        .children
        .iter()
        .map(|c| c.id.clone().unwrap())
        .collect();
    assert_eq!(ids, ["b", "a"], "{}", h.src);
    assert_eq!(h.designer.selected, Some(vec![0, 1]));
}

#[test]
fn resizing_the_window_writes_its_size() {
    let mut h = Harness::new(FORM);
    let w = h.designer.layout.window.unwrap();
    let corner = w.right_bottom() - vec2(2.0, 2.0);
    h.drag(corner, corner + vec2(100.0, 50.0));
    assert!(
        h.src.contains("width: 500px;") && h.src.contains("height: 350px;"),
        "{}",
        h.src
    );
}

const FREE: &str = "import { Button } from \"std-widgets.slint\";\nexport component Main inherits Window {\n    title: \"T\";\n    preferred-width: 400px;\n    preferred-height: 300px;\n\n    a := Button { text: \"A\"; x: 16px; y: 16px; }\n}\n";

#[test]
fn drop_into_a_free_window_places_at_the_pointer_snapped() {
    let mut h = Harness::new(FREE);
    let origin = h.rect(&[]).min;
    let from = h.palette("Text").center();
    h.drag(from, origin + vec2(101.0, 61.0));
    let c = parse(&h.src);
    let l = c.at(&[1]).unwrap();
    assert_eq!(l.kind, "Text", "{}", h.src);
    assert_eq!(
        (l.num_prop("x"), l.num_prop("y")),
        (Some(104.0), Some(64.0)),
        "{}",
        h.src
    );
}

#[test]
fn dragging_in_a_free_window_moves_by_the_drag() {
    let mut h = Harness::new(FREE);
    let a = h.rect(&[0]);
    assert_eq!(a.min - h.rect(&[]).min, vec2(16.0, 16.0));
    let from = a.center();
    h.drag(from, from + vec2(40.0, 24.0));
    let b = parse(&h.src).at(&[0]).unwrap().clone();
    assert_eq!(
        (b.num_prop("x"), b.num_prop("y")),
        (Some(56.0), Some(40.0)),
        "{}",
        h.src
    );
    assert_eq!(h.designer.selected, Some(vec![0]));
}

#[test]
fn resize_handles_write_geometry() {
    let mut h = Harness::new(FREE);
    let a = h.rect(&[0]);
    h.click(a.center());
    // Looked at again: the form is centred in the canvas, which a selection can narrow
    // (the properties widen).
    let a = h.rect(&[0]);
    let corner = a.right_bottom();
    h.drag(corner, corner + vec2(50.0, 20.0));
    let b = parse(&h.src).at(&[0]).unwrap().clone();
    assert_eq!(
        (b.num_prop("x"), b.num_prop("y")),
        (Some(16.0), Some(16.0)),
        "{}",
        h.src
    );
    let w = b.num_prop("width").unwrap();
    assert!(
        w > f64::from(a.width()) + 40.0 && w % 8.0 == 0.0,
        "snapped right edge: {}",
        h.src
    );
    // And the canvas shows the new size.
    assert!((h.rect(&[0]).width() - w as f32).abs() < 1.0);
}

#[test]
fn arrow_keys_nudge() {
    let mut h = Harness::new(FREE);
    let a = h.rect(&[0]);
    h.click(a.center());
    h.key(egui::Key::ArrowRight);
    h.key(egui::Key::ArrowDown);
    assert!(
        h.src.contains("x: 17px") && h.src.contains("y: 17px"),
        "{}",
        h.src
    );
}

#[test]
fn break_layout_keeps_widgets_where_they_are() {
    let mut h = Harness::new(FORM);
    let b_before = h.rect(&[0, 1]);
    let rects = h.designer.layout.elements.clone();
    h.src = perox_designer::free::break_layout(
        &h.src,
        "Main",
        perox_designer::free::Drawn { rects: &rects },
        &[0],
    )
    .unwrap();
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(h.src.contains("Rectangle {"), "{}", h.src);
    let b_after = h.rect(&[0, 1]);
    assert!(
        (b_before.min - b_after.min).length() < 1.0,
        "{b_before:?} {b_after:?}\n{}",
        h.src
    );
    assert!((b_before.size() - b_after.size()).length() < 1.0);
}

#[test]
fn go_to_handler_declares_and_wires_a_callback() {
    let mut h = Harness::new(FORM);
    let actions = h.designer.go_to_handler(&h.src.clone(), &[0, 0], "clicked");
    let mut opened = None;
    for a in actions {
        match a {
            Action::Edit(e) => h.src = perox_slint::edit::apply(&h.src, &e),
            Action::OpenHandler {
                form,
                method,
                params,
            } => opened = Some((form, method, params)),
            _ => {}
        }
    }
    assert_eq!(opened, Some(("Main".into(), "a_clicked".into(), vec![])));
    assert!(
        h.src.contains(
            "    callback a_clicked();
"
        ),
        "{}",
        h.src
    );
    assert!(
        h.src
            .contains("a := Button { text: \"A\"; clicked => { root.a_clicked(); } }"),
        "{}",
        h.src
    );
    // The second time it just opens it.
    let again = h.designer.go_to_handler(&h.src.clone(), &[0, 0], "clicked");
    assert!(
        matches!(again.as_slice(), [Action::OpenHandler { .. }]),
        "{again:?}"
    );
    // With parameters.
    let src = "import { LineEdit } from \"std-widgets.slint\";\nexport component Main inherits Window {\n    name := LineEdit { }\n}\n";
    let mut h = Harness::new(src);
    let actions = h.designer.go_to_handler(src, &[0], "edited");
    let Some(Action::OpenHandler { params, .. }) = actions.last() else {
        panic!("{actions:?}")
    };
    assert_eq!(
        params,
        &[("text".to_owned(), "slint::SharedString".to_owned())]
    );
    for a in &actions {
        if let Action::Edit(e) = a {
            h.src = perox_slint::edit::apply(&h.src, e);
        }
    }
    assert!(
        h.src.contains("callback name_edited(text: string);"),
        "{}",
        h.src
    );
    assert!(
        h.src
            .contains("edited(text) => { root.name_edited(text); }"),
        "{}",
        h.src
    );
    h.frame(vec![]);
    assert!(
        h.designer.preview.diagnostics.is_empty(),
        "{:?}",
        h.designer.preview.diagnostics
    );
}

#[test]
fn exposing_a_property_names_the_element_and_compiles() {
    let src = "import { LineEdit, VerticalBox } from \"std-widgets.slint\";\nexport component Main inherits Window {\n    VerticalBox {\n        LineEdit { }\n    }\n}\n";
    let mut h = Harness::new(src);
    h.src = perox_designer::expose_property(&h.src, "Main", &[0, 0], "text").unwrap();
    assert!(h.src.contains("line_edit1 := LineEdit { }"), "{}", h.src);
    assert!(
        h.src
            .contains("in-out property <string> line_edit1_text <=> line_edit1.text;"),
        "{}",
        h.src
    );
    h.frame(vec![]);
    assert!(
        h.designer.preview.diagnostics.is_empty(),
        "{:?}",
        h.designer.preview.diagnostics
    );
    // Colours are brushes; booleans and lengths work too.
    for (prop, ty) in [("enabled", "bool"), ("width", "length")] {
        h.src = perox_designer::expose_property(&h.src, "Main", &[0, 0], prop).unwrap();
        assert!(
            h.src.contains(&format!("<{ty}> line_edit1_{prop} <=>")),
            "{}",
            h.src
        );
    }
    h.frame(vec![]);
    assert!(
        h.designer.preview.diagnostics.is_empty(),
        "{:?}",
        h.designer.preview.diagnostics
    );
}

#[test]
fn the_preview_follows_the_dark_switch() {
    for style in ["fluent", "cupertino"] {
        let mut h = Harness::new(FORM);
        h.designer.style = Some(style.into());
        h.designer.preview.keep_pixels = true;
        let lum = |h: &Harness| {
            let p = h.designer.preview.pixel(390, 290).expect("rendered");
            p[0] as u32 + p[1] as u32 + p[2] as u32
        };
        h.designer.dark = Some(false);
        h.frame(vec![]);
        h.frame(vec![]);
        let light = lum(&h);
        h.designer.dark = Some(true);
        h.frame(vec![]);
        h.frame(vec![]);
        let dark = lum(&h);
        assert!(
            light > 500 && dark < 200,
            "{style}: light {light}, dark {dark}"
        );
    }
}

const THREE: &str = "import { Button } from \"std-widgets.slint\";\nexport component Main inherits Window {\n    preferred-width: 400px;\n    preferred-height: 300px;\n    a := Button { text: \"A\"; x: 16px; y: 16px; }\n    b := Button { text: \"B\"; x: 120px; y: 64px; }\n    c := Button { text: \"C\"; x: 240px; y: 40px; }\n}\n";

impl Harness {
    fn shift_click(&mut self, at: Pos2) {
        // egui reads held keys from ModifiersChanged, as a real window sends it.
        let m = Modifiers::SHIFT;
        self.frame(vec![Event::ModifiersChanged(m), Event::PointerMoved(at)]);
        self.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: m,
        }]);
        self.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: m,
        }]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.frame(vec![]);
    }
}

#[test]
fn shift_click_selects_several_and_they_align() {
    let mut h = Harness::new(THREE);
    h.click(h.rect(&[0]).center());
    // Each looked up after the last click: the form is centred in the canvas, which a
    // selection can narrow (the properties widen).
    h.shift_click(h.rect(&[1]).center());
    h.shift_click(h.rect(&[2]).center());
    assert_eq!(h.designer.selection(), vec![vec![2], vec![1], vec![0]]);
    // Shift-click again takes one out.
    h.shift_click(h.rect(&[1]).center());
    assert_eq!(h.designer.selection(), vec![vec![2], vec![0]]);
    let rects = h.designer.layout.elements.clone();
    h.src = perox_designer::free::arrange(
        &h.src,
        "Main",
        perox_designer::free::Drawn { rects: &rects },
        &h.designer.selection(),
        perox_designer::free::Arrange::Top,
    )
    .unwrap();
    assert!(
        h.src
            .contains("a := Button { text: \"A\"; x: 16px; y: 40px; }"),
        "{}",
        h.src
    );
    // Deleting removes all of them.
    h.frame(vec![]);
    h.key(egui::Key::Delete);
    assert!(
        !h.src.contains("a := ") && !h.src.contains("c := ") && h.src.contains("b := "),
        "{}",
        h.src
    );
}

#[test]
fn copy_and_paste_elements() {
    let mut h = Harness::new(THREE);
    let a = h.rect(&[0]);
    h.click(a.center());
    h.frame(vec![Event::Copy]);
    h.frame(vec![Event::Paste(
        "a := Button { text: \"A\"; x: 16px; y: 16px; }".into(),
    )]);
    assert!(
        h.src
            .contains("a1 := Button { text: \"A\"; x: 32px; y: 32px; }"),
        "{}",
        h.src
    );
    assert_eq!(h.designer.selected, Some(vec![1]));
    // Not Slint: ignored.
    let before = h.src.clone();
    h.frame(vec![Event::Paste("hello world".into())]);
    assert_eq!(h.src, before);
    assert!(
        h.designer.preview.diagnostics.is_empty(),
        "{:?}",
        h.designer.preview.diagnostics
    );
}

#[test]
fn non_visual_elements_go_to_the_root_and_show_in_the_tray() {
    let mut h = Harness::new(FORM);
    assert!(
        h.designer.layout.tray.is_empty(),
        "no tray without components"
    );
    let from = h.palette("Timer").center();
    assert!(from.y < 1200.0, "Timer is visible in the palette: {from:?}");
    // Dropped on a button inside the layout: still goes to the root, before the layout.
    let to = h.rect(&[0, 1]).center();
    h.drag(from, to);
    let c = parse(&h.src);
    assert_eq!(c.root.children[0].kind, "Timer", "{}", h.src);
    assert_eq!(c.root.children[0].id.as_deref(), Some("timer1"));
    assert!(
        h.src.contains("timer1 := Timer { interval: 1s; }"),
        "{}",
        h.src
    );
    assert_eq!(c.root.children[1].kind, "VerticalBox");
    // Not on the canvas, but in the tray, and clicking it there selects it.
    h.frame(vec![]);
    assert!(
        h.designer
            .layout
            .elements
            .iter()
            .all(|(p, _)| p != &vec![0])
    );
    let chip = h
        .designer
        .layout
        .tray
        .iter()
        .find(|(p, _)| p == &vec![0])
        .expect("in the tray")
        .1;
    h.designer.selected = None;
    h.click(chip.center());
    assert_eq!(h.designer.selected, Some(vec![0]));

    // The menu bar goes first; a second one is refused.
    let from = h.palette("MenuBar").center();
    let to = h.rect(&[1]).center();
    h.drag(from, to);
    let c = parse(&h.src);
    assert_eq!(c.root.children[0].kind, "MenuBar", "{}", h.src);
    assert_eq!(c.root.children[1].kind, "Timer");
    let before = h.src.clone();
    let from = h.palette("MenuBar").center();
    let to = h.rect(&[2]).center();
    h.drag(from, to);
    assert_eq!(h.src, before);
    assert_eq!(
        h.designer.error.as_deref(),
        Some("This window already has a menu bar")
    );
    // Layout elements are still hit where they were drawn (paths moved by two).
    assert!(
        h.designer
            .layout
            .elements
            .iter()
            .any(|(p, _)| p == &vec![2, 1])
    );
}

#[test]
fn menus_preview_and_take_no_canvas_space() {
    let src = "import { VerticalBox, Button } from \"std-widgets.slint\";\nexport component Main inherits Window {\n    width: 300px;\n    height: 200px;\n    MenuBar {\n        Menu {\n            title: \"File\";\n            open := MenuItem { title: \"Open\"; shortcut: @keys(Control + O); }\n        }\n    }\n    VerticalBox { b := Button { text: \"B\"; } }\n}\n";
    let h = Harness::new(src);
    assert!(
        h.designer.preview.diagnostics.is_empty(),
        "{:?}",
        h.designer.preview.diagnostics
    );
    let paths: Vec<_> = h
        .designer
        .layout
        .elements
        .iter()
        .map(|(p, _)| p.clone())
        .collect();
    assert!(
        !paths.iter().any(|p| p.first() == Some(&0) && !p.is_empty()),
        "{paths:?}"
    );
    // The content sits under Slint's menu bar.
    let window = h.rect(&[]);
    assert!(
        h.rect(&[1]).top() > window.top() + 10.0,
        "{:?} {:?}",
        h.rect(&[1]),
        window
    );
}

/// A 2×2 red PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xfd, 0xd4, 0x9a,
    0x73, 0x00, 0x00, 0x00, 0x12, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0x00,
    0x44, 0x0c, 0x20, 0x02, 0x00, 0x2a, 0xf2, 0x05, 0xfb, 0x86, 0xbc, 0x11, 0x5b, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[test]
fn project_images_drag_onto_the_form_as_image_elements() {
    let dir = std::env::temp_dir().join(format!("perox-images-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("images")).unwrap();
    std::fs::write(dir.join("images/logo.png"), PNG).unwrap();
    let mut h = Harness::at(FORM, &dir.join("main.slint"));
    let row = h.in_palette(|h| {
        h.designer
            .layout
            .images
            .iter()
            .find(|(rel, _)| rel == "images/logo.png")
            .map(|(_, r)| *r)
    });
    let to = h.rect(&[0, 1]).center();
    h.drag(row.center(), to);
    assert!(
        h.src
            .contains("Image { source: @image-url(\"images/logo.png\"); }"),
        "{}",
        h.src
    );
    h.frame(vec![]);
    assert!(
        h.designer.preview.diagnostics.is_empty(),
        "{:?}",
        h.designer.preview.diagnostics
    );
    // A later plain Image from the palette doesn't inherit the source.
    let from = h.palette("Image").center();
    h.drag(from, to);
    assert_eq!(h.src.matches("@image-url").count(), 1, "{}", h.src);
}

/// A new Empty Form's column packs widgets at the top: one with no size of its own (a
/// text area, an image, an empty rectangle) dropped there gets one, so it can be seen
/// and clicked.
#[test]
fn widgets_dropped_into_a_packed_column_can_be_seen() {
    const PACKED: &str = "import { VerticalBox } from \"std-widgets.slint\";\nexport component Main inherits Window {\n    preferred-width: 640px;\n    preferred-height: 400px;\n    VerticalBox {\n        alignment: start;\n        Text { text: \"a\"; }\n    }\n}\n";
    for kind in [
        "TextEdit",
        "Rectangle",
        "TabWidget",
        "Image",
        "Canvas",
        "TouchArea",
    ] {
        let mut h = Harness::new(PACKED);
        let column = h.rect(&[0]);
        let from = h.palette(kind).center();
        h.drag(from, column.center_bottom() - vec2(0.0, 12.0));
        for _ in 0..3 {
            h.frame(vec![]);
        }
        let r = h
            .designer
            .layout
            .elements
            .iter()
            .find(|(p, _)| p == &vec![0, 1])
            .map(|(_, r)| *r);
        assert!(
            r.is_some_and(|r| r.height() >= 40.0 && r.width() >= 40.0),
            "{kind}: {r:?}\n{}",
            h.src
        );
    }
}

/// A property bound to an expression from the inspector: its bind button, the
/// expression typed, Enter.
#[test]
fn a_property_is_bound_to_an_expression_in_the_inspector() {
    const SRC: &str = "import { VerticalBox } from \"std-widgets.slint\";\nexport component Main inherits Window {\n    in property <string> result: \"0 words\";\n    VerticalBox {\n        Text { text: \"Label\"; }\n    }\n}\n";
    let mut h = Harness::new(SRC);
    let label = h.rect(&[0, 0]);
    h.click(label.center());
    let field = |h: &Harness, name: &str| {
        h.designer
            .layout
            .fields
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, r)| *r)
            .unwrap_or_else(|| panic!("no field {name}"))
    };
    let bind = field(&h, "bind.text");
    h.click(bind.center());
    // The text field is now an expression field, with the keyboard.
    h.frame(vec![Event::Text("root.result".into())]);
    h.key(egui::Key::Enter);
    h.frame(vec![]);
    assert!(h.src.contains("Text { text: root.result; }"), "{}", h.src);
    // An expression now: no bind button, and the field shows it.
    assert!(
        !h.designer
            .layout
            .fields
            .iter()
            .any(|(k, _)| k == "bind.text")
    );
}

/// At a fractional display scale (Windows at 175 %), every row of the Objects tree is
/// found by view.locate, the top one too: it pokes out of the panel by a fraction of a
/// pixel.
#[test]
fn every_objects_row_is_located_at_a_fractional_scale() {
    for scale in [1.0, 1.25, 1.5, 1.75, 2.25] {
        let mut h = Harness::new(FORM);
        h.ctx.set_pixels_per_point(scale);
        for _ in 0..3 {
            h.frame(vec![]);
        }
        let rows: Vec<Vec<usize>> = h
            .designer
            .layout
            .objects
            .iter()
            .map(|(p, _)| p.clone())
            .collect();
        for want in [vec![], vec![0], vec![0, 0], vec![0, 1]] {
            assert!(
                rows.contains(&want),
                "scale {scale}: no row for {want:?} in {rows:?}"
            );
        }
    }
}

/// The inspector (and the widgets list) can be dragged wider, but never over the
/// canvas: there's always room for the form.
#[test]
fn a_side_panel_never_takes_the_canvas() {
    let mut h = Harness::new(FORM);
    let panel = |h: &Harness, name: &str| {
        h.designer
            .layout
            .panels
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, r)| *r)
            .unwrap()
    };
    let props = panel(&h, "properties");
    // Its resize handle: the left edge, dragged to the window's left.
    let edge = egui::pos2(props.left() - 1.0, props.center().y);
    h.drag(edge, egui::pos2(5.0, edge.y));
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let (props, canvas) = (panel(&h, "properties"), panel(&h, "canvas"));
    assert!(
        props.width() <= 1400.0 * 0.6,
        "the inspector is {} wide",
        props.width()
    );
    assert!(
        canvas.width() >= 300.0,
        "the canvas is {} wide",
        canvas.width()
    );
}

/// A part (a component that isn't a window) is sized from its root in the inspector:
/// how big it wants to be, and how it stretches where it's placed.
#[test]
fn a_parts_root_has_its_size_in_the_inspector() {
    const PART: &str = "import { VerticalBox } from \"std-widgets.slint\";\nexport component Card inherits Rectangle {\n    VerticalBox {\n        Text { text: \"a\"; }\n    }\n}\n";
    let mut h = Harness::new(PART);
    let root = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p.is_empty())
        .map(|(_, r)| r.center())
        .expect("the root's row");
    h.click(root);
    let fields: Vec<&str> = h
        .designer
        .layout
        .fields
        .iter()
        .map(|(k, _)| k.as_str())
        .collect();
    for want in ["min-height", "preferred-width", "horizontal-stretch"] {
        assert!(fields.contains(&want), "no {want} in {fields:?}");
    }
    // Its sections' headers can be found (and which are closed).
    assert!(fields.contains(&"#section.Size and layout"), "{fields:?}");
    assert!(fields.contains(&"#section-closed.Animations"), "{fields:?}");
}

/// Dropped where it's placed freely (inside a Rectangle), a layout with nothing in it
/// yet has a size: else it's out of sight, and nothing can be dropped into it.
#[test]
fn an_empty_layout_dropped_into_a_rectangle_can_be_seen() {
    const PART: &str =
        "export component Card inherits Rectangle {\n    width: 300px;\n    height: 200px;\n}\n";
    for kind in [
        "VerticalLayout",
        "HorizontalLayout",
        "GridLayout",
        "Flickable",
        "ListView",
    ] {
        let mut h = Harness::new(PART);
        let root = h
            .designer
            .layout
            .elements
            .iter()
            .find(|(p, _)| p.is_empty())
            .map(|(_, r)| *r)
            .unwrap();
        let from = h.palette(kind).center();
        h.drag(from, root.center());
        for _ in 0..3 {
            h.frame(vec![]);
        }
        let r = h
            .designer
            .layout
            .elements
            .iter()
            .find(|(p, _)| p == &vec![0])
            .map(|(_, r)| *r);
        assert!(
            r.is_some_and(|r| r.width() >= 40.0 && r.height() >= 40.0),
            "{kind}: {r:?}\n{}",
            h.src
        );
    }
}

/// A length typed with a fraction keeps it (a 1.5px border was saved as 2px).
#[test]
fn a_typed_length_keeps_its_fraction() {
    const FORM: &str = "export component W inherits Window {\n    width: 400px;\n    height: 300px;\n    Rectangle {\n        width: 100px;\n        height: 80px;\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let r = h.rect(&[0]).center();
    h.click(r);
    let field = h
        .designer
        .layout
        .fields
        .iter()
        .find(|(k, _)| k == "border-width")
        .map(|(_, r)| r.center())
        .expect("a border-width field");
    h.click(field);
    h.frame(vec![
        Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        },
        Event::Text("1.5".into()),
    ]);
    h.key(egui::Key::Enter);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.src.contains("border-width: 1.5px;"), "{}", h.src);
}

/// What a dropped Path starts with can be reset, one property at a time.
#[test]
fn a_dropped_paths_starting_values_can_be_reset() {
    const FORM: &str = "export component W inherits Window {\n    width: 400px;\n    height: 300px;\n    Rectangle { }\n}\n";
    let mut h = Harness::new(FORM);
    let to = h.rect(&[0]).center();
    let from = h.palette("Path").center();
    h.drag(from, to);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.src.contains("stroke: #3b82f6;"), "{}", h.src);
    for prop in ["stroke", "stroke-width"] {
        let at = h
            .designer
            .layout
            .fields
            .iter()
            .find(|(k, _)| *k == format!("reset.{prop}"))
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("no reset.{prop}"));
        h.click(at);
        for _ in 0..3 {
            h.frame(vec![]);
        }
        assert!(
            !h.src.contains(&format!("    {prop}:")),
            "{prop} stays:\n{}",
            h.src
        );
    }
}

/// Where a child fills its parent (a layout in a card), the parent can still take a
/// widget: dropped on its row in the Objects tree. Dropped on a row that can't hold
/// children, it goes after that element.
#[test]
fn widgets_can_be_dropped_on_the_objects_tree() {
    const PART: &str = "export component Tile inherits Rectangle {\n    min-width: 120px;\n    min-height: 150px;\n    VerticalLayout {\n        padding: 12px;\n        Text { text: \"a\"; }\n    }\n}\n";
    let mut h = Harness::new(PART);
    let row = |h: &Harness, p: &[usize]| {
        h.designer
            .layout
            .objects
            .iter()
            .find(|(q, _)| q == p)
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("no row {p:?}"))
    };
    let to = row(&h, &[]);
    let from = h.palette("TouchArea").center();
    h.drag(from, to);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let doc = perox_slint::parse(&h.src);
    let root = &doc.components[0].root;
    assert_eq!(root.children.len(), 2, "{}", h.src);
    assert_eq!(root.children[1].kind, "TouchArea", "{}", h.src);
    assert!(
        root.children[1].num_prop("x").is_none(),
        "no drop point: {}",
        h.src
    );

    let to = row(&h, &[0, 0]);
    let from = h.palette("Text").center();
    h.drag(from, to);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let doc = perox_slint::parse(&h.src);
    let layout = &doc.components[0].root.children[0];
    assert_eq!(layout.children.len(), 2, "after the Text: {}", h.src);
    assert_eq!(doc.components[0].root.children.len(), 2, "{}", h.src);

    // A row dragged onto another moves its element there.
    let from = row(&h, &[0, 0]);
    let to = row(&h, &[]);
    h.drag(from, to);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let doc = perox_slint::parse(&h.src);
    let root = &doc.components[0].root;
    assert_eq!(root.children.len(), 3, "moved out of the layout: {}", h.src);
    assert_eq!(root.children[0].children.len(), 1, "{}", h.src);
    assert_eq!(root.children[2].kind, "Text", "{}", h.src);
}

/// A drop-down's choices can be found while it's open, wherever its popup falls
/// (they're not clipped to the inspector like its rows).
#[test]
fn a_drop_downs_choices_are_located() {
    const FORM: &str = "export component W inherits Window {\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        Text { text: \"a\"; }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Text's row");
    h.click(row);
    h.frame(vec![]);
    let field = |h: &Harness, k: &str| {
        h.designer
            .layout
            .fields
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, r)| *r)
    };
    let menu = field(&h, "horizontal-alignment").expect("the field");
    h.click(menu.center());
    for _ in 0..2 {
        h.frame(vec![]);
    }
    let center = field(&h, "horizontal-alignment.center").expect("its choice `center`");
    h.click(center.center());
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.src.contains("horizontal-alignment: center;"), "{}", h.src);
}

/// A length typed with a unit keeps it (100% was saved as 100px, so a ScrollView meant
/// to fill its window was 100 points square); typed without one, it keeps the unit it
/// has.
#[test]
fn a_typed_length_keeps_its_unit() {
    const FORM: &str = "export component W inherits Window {\n    width: 400px;\n    height: 300px;\n    Rectangle {\n        width: 100px;\n        height: 80px;\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let r = h.rect(&[0]).center();
    h.click(r);
    let type_into = |h: &mut Harness, field: &str, text: &str| {
        let at = h
            .designer
            .layout
            .fields
            .iter()
            .find(|(k, _)| k == field)
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("no {field}"));
        h.click(at);
        h.frame(vec![
            Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            Event::Text(text.into()),
        ]);
        h.key(egui::Key::Enter);
        for _ in 0..3 {
            h.frame(vec![]);
        }
    };
    type_into(&mut h, "width", "100%");
    assert!(h.src.contains("width: 100%;"), "{}", h.src);
    type_into(&mut h, "width", "50");
    assert!(h.src.contains("width: 50%;"), "keeps its unit: {}", h.src);
    type_into(&mut h, "width", "120px");
    assert!(h.src.contains("width: 120px;"), "{}", h.src);
}

/// An error in a part the form uses names that part's file: a bare "6:26" pointed
/// into the form, where line 6 was blank.
#[test]
fn an_error_in_a_used_part_names_its_file() {
    let dir = std::env::temp_dir().join(format!("perox-part-error-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("card.slint"),
        "export component Card inherits Rectangle {\n    in property <string> title: \"\";\n    in property <string> title: \"Card\";\n}\n",
    )
    .unwrap();
    let form = "import { Card } from \"card.slint\";\nexport component W inherits Window {\n    Card { }\n}\n";
    let path = dir.join("main.slint");
    std::fs::write(&path, form).unwrap();
    let h = Harness::at(form, &path);
    let diags = &h.designer.preview.diagnostics;
    assert!(
        diags.iter().any(|d| d.starts_with("card.slint:")),
        "{diags:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A part's place for the children it's given (`@children`): the palette's Children
/// entry dropped on an element's row in the Objects tree.
#[test]
fn the_children_slot_drops_on_the_objects_tree() {
    const PART: &str = "export component Card inherits Rectangle {\n    VerticalBox {\n        Text { text: \"t\"; }\n    }\n}\n";
    let mut h = Harness::new(PART);
    let to = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0])
        .map(|(_, r)| r.center())
        .expect("the VerticalBox row");
    let from = h
        .in_palette(|h| {
            h.designer
                .layout
                .palette
                .iter()
                .find(|(k, _)| *k == "@children")
                .map(|(_, r)| *r)
        })
        .center();
    h.drag(from, to);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.src.contains("@children"), "{}", h.src);
    let at = h.src.find("@children").unwrap();
    assert!(
        h.src.find("Text").unwrap() < at,
        "after its own children: {}",
        h.src
    );
}

/// An unset number shows "auto", 0 underneath: typing 0 still sets it (a grid
/// child's `col: 0` was never written); clicking in and out sets nothing.
#[test]
fn typing_0_sets_an_unset_number() {
    const FORM: &str = "import { GridBox } from \"std-widgets.slint\";\nexport component W inherits Window {\n    width: 400px;\n    height: 300px;\n    GridBox {\n        Rectangle { }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Rectangle's row");
    h.click(row);
    for _ in 0..2 {
        h.frame(vec![]);
    }
    assert_eq!(h.designer.selected, Some(vec![0, 0]));
    let section = h
        .designer
        .layout
        .fields
        .iter()
        .find(|(k, _)| k == "#section-closed.Size and layout")
        .map(|(_, r)| r.center())
        .expect("Size and layout, closed");
    h.click(section);
    for _ in 0..2 {
        h.frame(vec![]);
    }
    assert_eq!(h.designer.selected, Some(vec![0, 0]), "still the Rectangle");
    let field = |h: &Harness| {
        h.designer
            .layout
            .fields
            .iter()
            .find(|(k, _)| k == "col")
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| {
                let keys: Vec<&str> = h
                    .designer
                    .layout
                    .fields
                    .iter()
                    .map(|(k, _)| k.as_str())
                    .collect();
                panic!(
                    "selected {:?}: no col field in {keys:?}",
                    h.designer.selected
                )
            })
    };
    // In and out (Enter on its "auto"): nothing.
    let at = field(&h);
    h.click(at);
    h.key(egui::Key::Enter);
    for _ in 0..2 {
        h.frame(vec![]);
    }
    assert!(!h.src.contains("col:"), "{}", h.src);
    let at = field(&h);
    h.click(at);
    h.frame(vec![
        Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        },
        Event::Text("0".into()),
    ]);
    h.key(egui::Key::Enter);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.src.contains("col: 0;"), "{}", h.src);
}

/// A font installed on the computer is chosen by its name, in the font menu (it
/// offered only the project's font files, and "Add a font file…").
#[test]
fn an_installed_font_is_chosen_by_name() {
    const FORM: &str = "export component W inherits Window {\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        Text { text: \"a\"; }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Text's row");
    h.click(row);
    h.frame(vec![]);
    let field = |h: &Harness, k: &str| {
        h.designer
            .layout
            .fields
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("no {k}"))
    };
    let menu = field(&h, "font-family");
    h.click(menu);
    for _ in 0..2 {
        h.frame(vec![]);
    }
    let name = field(&h, "font-family.#installed");
    h.click(name);
    h.frame(vec![Event::Text("Menlo".into())]);
    h.key(egui::Key::Enter);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.src.contains("font-family: \"Menlo\";"), "{}", h.src);
}

/// Escape closes an open drop-down and does nothing else: it also moved the
/// selection to the parent, so the next properties went to the wrong element.
#[test]
fn escape_on_an_open_drop_down_keeps_the_selection() {
    const FORM: &str = "export component W inherits Window {\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        Text { text: \"a\"; }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Text's row");
    h.click(row);
    h.frame(vec![]);
    let menu = h
        .designer
        .layout
        .fields
        .iter()
        .find(|(k, _)| k == "horizontal-alignment")
        .map(|(_, r)| r.center())
        .expect("the field");
    h.click(menu);
    for _ in 0..2 {
        h.frame(vec![]);
    }
    assert!(h.ctx.any_popup_open(), "the drop-down opened");
    h.key(egui::Key::Escape);
    for _ in 0..2 {
        h.frame(vec![]);
    }
    assert!(!h.ctx.any_popup_open(), "Escape closed it");
    assert_eq!(
        h.designer.selected,
        Some(vec![0, 0]),
        "and kept the selection"
    );
    // With nothing open, Escape still selects the parent.
    h.key(egui::Key::Escape);
    h.frame(vec![]);
    assert_eq!(h.designer.selected, Some(vec![0]));
}

/// A project component's callbacks are its events in the inspector (a DrinkTile's
/// `clicked` had no field).
#[test]
fn a_components_callbacks_are_its_events() {
    const FORM: &str = "component Tile inherits Rectangle {\n    callback clicked();\n}\nexport component W inherits Window {\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        Tile { }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Tile's row");
    h.click(row);
    h.frame(vec![]);
    let at = h
        .designer
        .layout
        .fields
        .iter()
        .find(|(k, _)| k == "on clicked")
        .map(|(_, r)| r.center())
        .unwrap_or_else(|| {
            let keys: Vec<&str> = h
                .designer
                .layout
                .fields
                .iter()
                .map(|(k, _)| k.as_str())
                .collect();
            panic!("no `on clicked` in {keys:?}")
        });
    h.click(at);
    h.frame(vec![Event::Text("pick".into())]);
    h.key(egui::Key::Enter);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.src.contains("clicked =>"), "{}", h.src);
    assert!(h.src.contains("pick"), "{}", h.src);
}

/// A field scrolled out of sight below the inspector is still reported, as a line just
/// under it: a reader (the usability suite) scrolls down to it. Left out, it was looked
/// for upwards, and never found (a short inspector on Windows).
#[test]
fn a_field_below_the_inspectors_view_says_so() {
    const FORM: &str = "export component W inherits Window {\n    width: 400px;\n    height: 300px;\n    Rectangle {\n        Text { text: \"READY\"; }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    h.size = vec2(1400.0, 420.0);
    h.frame(vec![]);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Text's row");
    h.click(row);
    h.frame(vec![]);
    let field = |k: &str| {
        h.designer
            .layout
            .fields
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, r)| *r)
    };
    let shown = field("text").expect("the first field, in sight");
    let below = field("height").expect("height: below the view, still reported");
    assert!(shown.height() > 0.0);
    assert_eq!(below.height(), 0.0, "{below:?}");
    assert!(below.top() > shown.bottom(), "{below:?} below {shown:?}");
    assert!(
        below.top() >= 418.0,
        "under the inspector's view: {below:?}"
    );
}

/// A project component's callback with a parameter is wired with it: Segmented's
/// `picked(int)` forwards the index (it was wired as `root.pick()`, declared with none).
#[test]
fn a_components_event_forwards_its_parameters() {
    const FORM: &str = "component Seg inherits Rectangle {\n    callback picked(int);\n}\nexport component W inherits Window {\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        Seg { }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Seg's row");
    h.click(row);
    h.frame(vec![]);
    let at = h
        .designer
        .layout
        .fields
        .iter()
        .find(|(k, _)| k == "on picked")
        .map(|(_, r)| r.center())
        .expect("on picked");
    h.click(at);
    h.frame(vec![Event::Text("pick".into())]);
    h.key(egui::Key::Enter);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(
        h.src.contains("picked(arg0) => { root.pick(arg0); }"),
        "{}",
        h.src
    );
    assert!(h.src.contains("callback pick(arg0: int);"), "{}", h.src);
}

/// "Use from code" on a project component's property declares it with the component's
/// own type (a Gauge's `value`: it did nothing).
#[test]
fn a_components_property_can_be_used_from_code() {
    const FORM: &str = "component Gauge inherits Rectangle {\n    in property <float> value;\n    in property <color> tint;\n}\nexport component W inherits Window {\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        gauge := Gauge { }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Gauge's row");
    h.click(row);
    h.frame(vec![]);
    for prop in ["value", "tint"] {
        let at = h
            .designer
            .layout
            .fields
            .iter()
            .find(|(k, _)| *k == format!("expose.{prop}"))
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("expose.{prop}"));
        h.click(at);
        for _ in 0..3 {
            h.frame(vec![]);
        }
    }
    assert!(
        h.src
            .contains("in-out property <float> gauge_value <=> gauge.value;"),
        "{}",
        h.src
    );
    assert!(
        h.src
            .contains("in-out property <color> gauge_tint <=> gauge.tint;"),
        "{}",
        h.src
    );
}

/// Text typed with `\{…}` is Slint's interpolation, kept as written (it was escaped to
/// `\\{…}`, so the made app showed `\{root.cups_today} cups today` as it is).
#[test]
fn typed_interpolation_stays_interpolation() {
    const FORM: &str = "export component W inherits Window {\n    in property <int> n: 3;\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        Text { }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Text's row");
    h.click(row);
    h.frame(vec![]);
    let at = h
        .designer
        .layout
        .fields
        .iter()
        .find(|(k, _)| k == "text")
        .map(|(_, r)| r.center())
        .expect("text");
    h.click(at);
    h.frame(vec![Event::Text(r"\{root.n} cups".into())]);
    h.key(egui::Key::Enter);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.src.contains(r#"text: "\{root.n} cups";"#), "{}", h.src);
}

/// A box layout places its children along it only: across it, a child's position is in
/// the inspector (a badge centred in its row sets `y`; it had no field).
#[test]
fn a_box_layouts_child_can_be_placed_across_it() {
    const FORM: &str = "export component W inherits Window {\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        HorizontalLayout {\n            Rectangle { }\n        }\n        Rectangle { }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let fields_of = |h: &mut Harness, path: Vec<usize>| -> Vec<String> {
        let row = h
            .designer
            .layout
            .objects
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, r)| r.center())
            .expect("row");
        h.click(row);
        h.frame(vec![]);
        if let Some(r) = h
            .designer
            .layout
            .fields
            .iter()
            .find(|(k, _)| k == "#section-closed.Size and layout")
            .map(|(_, r)| r.center())
        {
            h.click(r);
            h.frame(vec![]);
        }
        h.designer
            .layout
            .fields
            .iter()
            .map(|(k, _)| k.clone())
            .collect()
    };
    let in_row = fields_of(&mut h, vec![0, 0, 0]);
    assert!(in_row.iter().any(|k| k == "y"), "{in_row:?}");
    assert!(!in_row.iter().any(|k| k == "x"), "{in_row:?}");
    let in_column = fields_of(&mut h, vec![0, 1]);
    assert!(in_column.iter().any(|k| k == "x"), "{in_column:?}");
    assert!(!in_column.iter().any(|k| k == "y"), "{in_column:?}");
}

/// "Use from code" on a component's model property (`[LabelLine]`, an array of a struct)
/// declares it with that type (it did nothing).
#[test]
fn a_components_model_property_can_be_used_from_code() {
    const FORM: &str = "export struct Line { name: string }\ncomponent Label inherits Rectangle {\n    in property <[Line]> lines;\n}\nexport component W inherits Window {\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        label := Label { }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let row = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the Label's row");
    h.click(row);
    h.frame(vec![]);
    let keys: Vec<String> = h
        .designer
        .layout
        .fields
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    let at = h
        .designer
        .layout
        .fields
        .iter()
        .find(|(k, _)| k == "expose.lines")
        .map(|(_, r)| r.center())
        .unwrap_or_else(|| panic!("no expose.lines in {keys:?}"));
    h.click(at);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(
        h.src
            .contains("in-out property <[Line]> label_lines <=> label.lines;"),
        "{}",
        h.src
    );
}

/// A finger drops a widget on an Objects tree row too: the drop's place is where the finger
/// lifted (its hover ends in that same frame; the row's drop missed it on Android).
#[test]
fn a_finger_drops_on_the_objects_tree() {
    const FORM: &str = "export component W inherits Window {\n    width: 400px;\n    height: 300px;\n    VerticalLayout {\n        HorizontalLayout { }\n    }\n}\n";
    let mut h = Harness::new(FORM);
    let to = h
        .designer
        .layout
        .objects
        .iter()
        .find(|(p, _)| p == &vec![0, 0])
        .map(|(_, r)| r.center())
        .expect("the row");
    let from = h.palette("Button").center();
    h.touch_drag(from, to);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let doc = perox_slint::parse(&h.src);
    let row = &doc.components[0].root.children[0].children[0];
    assert_eq!(row.children.len(), 1, "{}", h.src);
    assert_eq!(row.children[0].kind, "Button", "{}", h.src);
}

/// A deep tree (indents, long names) scrolls inside the Objects panel: a row wider than
/// the panel used to widen it to its limit, squeezing the canvas (Nutrition Tracker).
#[test]
fn a_deep_tree_does_not_widen_the_objects_panel() {
    let mut body = String::from("Text { text: \"x\"; }");
    for d in 0..9 {
        body = format!(
            "very_long_name_number_{d} := VerticalLayout {{ if root.picking_something_long : the_long_scrim_{d} := Rectangle {{ }} {body} }}"
        );
    }
    let src = format!(
        "export component W inherits Window {{\n    in property <bool> picking-something-long;\n    width: 600px;\n    height: 400px;\n    {body}\n}}\n"
    );
    let mut h = Harness::new(&src);
    h.designer.selected = Some(vec![0, 1, 1, 1, 1, 1, 1, 1, 1]);
    for _ in 0..30 {
        h.frame(vec![]);
    }
    let objects = h
        .designer
        .layout
        .panels
        .iter()
        .find(|(n, _)| *n == "objects")
        .map(|(_, r)| *r)
        .expect("the Objects panel");
    assert!(
        objects.width() < 320.0,
        "the panel widened to {}",
        objects.width()
    );
}

/// Selecting a deep row (a drop, the canvas) scrolls the tree to it up or down only: a
/// sideways jump slid the shallower rows out of sight and moved them under a drop.
#[test]
fn revealing_a_deep_row_does_not_scroll_the_tree_sideways() {
    let mut body = String::from("Text { text: \"x\"; }");
    for d in 0..9 {
        body = format!(
            "very_long_name_number_{d} := VerticalLayout {{ the_long_scrim_{d} := Rectangle {{ }} {body} }}"
        );
    }
    let src = format!(
        "export component W inherits Window {{\n    width: 600px;\n    height: 400px;\n    {body}\n}}\n"
    );
    let mut h = Harness::new(&src);
    let left = |h: &Harness| {
        h.designer
            .layout
            .objects
            .iter()
            .find(|(p, _)| p == &vec![0])
            .map(|(_, r)| r.left())
            .expect("the first row")
    };
    let before = left(&h);
    h.designer.selected = Some(vec![0, 1, 1, 1, 1, 1, 1, 1, 1, 0]);
    for _ in 0..30 {
        h.frame(vec![]);
    }
    assert_eq!(left(&h), before, "the tree scrolled sideways");
}

/// Slint's date and time pickers are in the palette: dropped, they're imported and go
/// to the tray (a popup isn't drawn until it's shown). Expense Tracker's date field
/// uses one; the usability suite found no way to add it.
#[test]
fn the_date_and_time_pickers_are_in_the_palette() {
    for (kind, id) in [
        ("DatePickerPopup", "date_picker_popup1"),
        ("TimePickerPopup", "time_picker_popup1"),
    ] {
        let mut h = Harness::new(FORM);
        let from = h
            .in_palette(|h| {
                h.designer
                    .layout
                    .palette
                    .iter()
                    .find(|(k, _)| *k == kind)
                    .map(|(_, r)| *r)
            })
            .center();
        let to = h.rect(&[0, 1]).center();
        h.drag(from, to);
        let c = parse(&h.src);
        assert!(
            c.root.children.iter().any(|e| e.kind == kind),
            "{kind} added: {}",
            h.src
        );
        assert!(
            h.src.contains(kind) && h.src.contains("std-widgets.slint"),
            "{}",
            h.src
        );
        h.frame(vec![]);
        assert!(
            h.designer.preview.diagnostics.is_empty(),
            "{kind}: {:?}\n{}",
            h.designer.preview.diagnostics,
            h.src
        );
        let i = c.root.children.iter().position(|e| e.kind == kind).unwrap();
        assert!(
            h.designer.layout.tray.iter().any(|(p, _)| p == &vec![i]),
            "{kind} in the tray ({id})"
        );
    }
}

impl Harness {
    fn size_button(&self, key: &str) -> Pos2 {
        self.designer
            .layout
            .sizes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("no {key} button"))
    }

    fn field(&self, key: &str) -> Pos2 {
        self.designer
            .layout
            .fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("no {key} field"))
    }

    fn type_in(&mut self, field: &str, text: &str) {
        let at = self.field(field);
        self.click(at);
        self.frame(vec![
            Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            Event::Text(text.into()),
        ]);
        self.key(egui::Key::Enter);
        for _ in 0..3 {
            self.frame(vec![]);
        }
    }
}

const RESPONSIVE: &str = "export component W inherits Window {\n    out property <bool> compact: self.width < 720px;\n    preferred-width: 900px;\n    preferred-height: 500px;\n    VerticalLayout {\n        padding: 28px;\n        Rectangle { background: #888; }\n        Rectangle { background: #444; }\n    }\n}\n";

/// A value changed at the compact size is that size's only; the wide one stays.
#[test]
fn a_value_changed_at_the_compact_size_is_for_that_size() {
    let mut h = Harness::new(RESPONSIVE);
    assert_eq!(h.designer.window_size_for_tests().x, 900.0);
    let at = h.size_button("size.compact");
    h.click(at);
    h.frame(vec![]);
    assert_eq!(
        h.designer.window_size_for_tests().x,
        390.0,
        "previewed at a phone's width"
    );
    // In its padding, clear of the rectangles.
    let r = h.rect(&[0]).min + vec2(6.0, 6.0);
    h.click(r);
    h.type_in("padding", "12");
    assert!(
        h.src.contains("padding: root.compact ? 12px : 28px;"),
        "{}",
        h.src
    );
    // Back at the wide size: the wide value is what's edited.
    let at = h.size_button("size.wide");
    h.click(at);
    h.frame(vec![]);
    h.type_in("padding", "32");
    assert!(
        h.src.contains("padding: root.compact ? 12px : 32px;"),
        "{}",
        h.src
    );
}

/// The hand-written pattern apps already have is read as per-size values.
#[test]
fn an_existing_split_shows_its_side() {
    let src = RESPONSIVE.replace("padding: 28px;", "padding: root.compact ? 12px : 28px;");
    let mut h = Harness::new(&src);
    let r = h.rect(&[0]).min + vec2(6.0, 6.0);
    h.click(r);
    h.frame(vec![]);
    assert!(
        h.designer
            .layout
            .fields
            .iter()
            .any(|(k, _)| k == "bysize.padding")
    );
    // Reset at the compact size: back to the wide value.
    let at = h.size_button("size.compact");
    h.click(at);
    h.frame(vec![]);
    let x = h.field("reset.padding");
    h.click(x);
    h.frame(vec![]);
    assert!(h.src.contains("padding: 28px;"), "{}", h.src);
}

/// A form that isn't responsive becomes so in one click.
#[test]
fn make_responsive_adds_the_breakpoint() {
    let src = RESPONSIVE.replace("    out property <bool> compact: self.width < 720px;\n", "");
    let mut h = Harness::new(&src);
    assert!(
        h.designer
            .layout
            .sizes
            .iter()
            .all(|(k, _)| k == "size.make")
    );
    let at = h.size_button("size.make");
    h.click(at);
    h.frame(vec![]);
    assert!(
        h.src
            .contains("out property <bool> compact: self.width < 720px;"),
        "{}",
        h.src
    );
    assert!(
        h.designer
            .layout
            .sizes
            .iter()
            .any(|(k, _)| k == "size.compact")
    );
}

/// An element can be shown at one size only.
#[test]
fn an_element_shown_at_the_wide_size_only() {
    let mut h = Harness::new(RESPONSIVE);
    let r = h.rect(&[0, 1]).center();
    h.click(r);
    let at = h.field("showat.wideonly");
    h.click(at);
    h.frame(vec![]);
    assert!(
        h.src
            .contains("if !root.compact : Rectangle { background: #444; }"),
        "{}",
        h.src
    );
}

/// A wrapping layout is in the palette, with its items' order.
#[test]
fn the_flexbox_layout_is_in_the_palette() {
    let mut h = Harness::new(RESPONSIVE);
    let from = h
        .in_palette(|h| {
            h.designer
                .layout
                .palette
                .iter()
                .find(|(k, _)| *k == "FlexboxLayout")
                .map(|(_, r)| *r)
        })
        .center();
    let to = h.rect(&[0]).center();
    h.drag(from, to);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.src.contains("FlexboxLayout {"), "{}", h.src);
}

/// Revealing a property opens the section it's in (Size and layout starts closed).
#[test]
fn revealing_a_property_opens_its_section() {
    let mut h = Harness::new(RESPONSIVE);
    let r = h.rect(&[0, 1]).center();
    h.click(r);
    h.frame(vec![]);
    let shown = |h: &Harness| {
        h.designer
            .layout
            .props
            .iter()
            .any(|(k, _)| k == "min-width")
    };
    assert!(!shown(&h), "Size and layout starts closed");
    h.designer.reveal_prop = Some("min-width".into());
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(shown(&h));
    assert_eq!(h.designer.reveal_prop, None);
}

fn palette_entry(h: &mut Harness, name: &str) -> Pos2 {
    h.in_palette(|h| {
        h.designer
            .layout
            .palette
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, r)| *r)
    })
    .center()
}

/// The responsive navigation drops in as a part of the project, with a page per name.
#[test]
fn the_navigation_drops_in_as_a_part() {
    let dir = std::env::temp_dir().join(format!("perox-nav-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.slint");
    std::fs::write(&path, RESPONSIVE).unwrap();
    let mut h = Harness::at(RESPONSIVE, &path);
    let from = palette_entry(&mut h, "AdaptiveNav");
    let to = h.rect(&[0]).min + vec2(6.0, 6.0);
    h.drag(from, to);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(dir.join("parts/adaptive_nav.slint").exists());
    for want in [
        "import { AdaptiveNav } from \"parts/adaptive_nav.slint\";",
        "nav := AdaptiveNav {",
        "compact: root.compact;",
        "inset-top: root.safe-area-insets.top;",
        "if nav.current == 0 : home := VerticalLayout {",
        "if nav.current == 1 : settings := VerticalLayout {",
    ] {
        assert!(h.src.contains(want), "{want}\n{}", h.src);
    }
    let diags = &h.designer.preview.diagnostics;
    assert!(diags.is_empty(), "{diags:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A list with details drops in shown by size, and makes the form responsive if it wasn't.
#[test]
fn a_list_with_details_is_shown_by_size() {
    let src = "export component W inherits Window {\n    preferred-width: 900px;\n    preferred-height: 500px;\n    VerticalLayout {\n        padding: 28px;\n    }\n}\n";
    let mut h = Harness::new(src);
    let from = palette_entry(&mut h, "ListAndDetails");
    let to = h.rect(&[0]).center();
    h.drag(from, to);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    for want in [
        "out property <bool> compact: self.width < 720px;",
        "in-out property <bool> show-details;",
        "if !root.compact || !root.show-details : list := VerticalLayout {",
        "if !root.compact || root.show-details : details := VerticalLayout {",
        "if root.compact : back := Button {",
        "import { Button } from \"std-widgets.slint\";",
    ] {
        assert!(h.src.contains(want), "{want}\n{}", h.src);
    }
    let diags = &h.designer.preview.diagnostics;
    assert!(diags.is_empty(), "{diags:?}");
    assert!(h.designer.breakpoint().is_some());
}

#[test]
fn select_all_selects_the_elements_beside_the_selected_one() {
    let mut h = Harness::new(FORM);
    let a = h.rect(&[0, 0]);
    h.click(a.center());
    assert_eq!(h.designer.selected, Some(vec![0, 0]));
    let cmd = Modifiers {
        mac_cmd: cfg!(target_os = "macos"),
        ctrl: !cfg!(target_os = "macos"),
        command: true,
        ..Modifiers::NONE
    };
    let ev = |pressed| Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: cmd,
    };
    h.frame(vec![ev(true)]);
    h.frame(vec![ev(false)]);
    assert_eq!(h.designer.selected, Some(vec![0, 0]));
    assert_eq!(h.designer.multi, vec![vec![0, 1]]);
}
