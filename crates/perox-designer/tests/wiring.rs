//! Wiring an event to a root callback through the designer.

use perox_designer::wire_event_with;

const FORM: &str = "export component W inherits Window {\n    callback changed();\n    VerticalLayout {\n        LineEdit { }\n        Switch { }\n    }\n}\n";

/// A callback declared with no arguments is called with none, even from an event that
/// gives some: one handler shared by a LineEdit's `accepted(text)` and a Switch's
/// `toggled` (Nutrition Tracker's goals_changed). Passing the event's broke the form.
#[test]
fn an_existing_callback_is_called_as_declared() {
    let src = wire_event_with(
        FORM,
        "W",
        &[0, 0],
        "accepted",
        &[("text", "string")],
        "changed",
    )
    .unwrap();
    assert!(src.contains("root.changed();"), "{src}");
    assert!(!src.contains("root.changed(text)"), "{src}");
    assert!(src.contains("callback changed();"), "{src}");
    let src = wire_event_with(&src, "W", &[0, 1], "toggled", &[], "changed").unwrap();
    assert_eq!(src.matches("root.changed();").count(), 2, "{src}");
}

/// One that takes arguments the event doesn't give is refused with a reason, the form
/// left as it was.
#[test]
fn an_event_without_the_arguments_is_refused() {
    let src = FORM.replace("callback changed();", "callback changed(text: string);");
    let e = wire_event_with(&src, "W", &[0, 1], "toggled", &[], "changed").unwrap_err();
    assert!(e.to_string().contains("takes 1 argument"), "{e}");
}

/// A new callback takes the event's arguments, as before.
#[test]
fn a_new_callback_takes_the_events_arguments() {
    let src = FORM.replace("    callback changed();\n", "");
    let src = wire_event_with(
        &src,
        "W",
        &[0, 0],
        "accepted",
        &[("text", "string")],
        "changed",
    )
    .unwrap();
    assert!(src.contains("root.changed(text);"), "{src}");
    assert!(src.contains("callback changed(text: string);"), "{src}");
}

/// A FocusScope's `key-pressed` answers whether it took the key, so it can't call a
/// callback by itself: wiring it says how to write it instead, and leaves the form.
#[test]
fn a_key_event_asks_for_code() {
    let src = "export component W inherits Window {\n    callback close();\n    keys := FocusScope { }\n}\n";
    let e = perox_designer::wire_event(src, "W", &[0], "key-pressed", "close").unwrap_err();
    assert!(e.to_string().contains("return accept"), "{e}");
    let kind = perox_designer::catalog::kind("FocusScope").expect("FocusScope is in the palette");
    assert!(kind.events.iter().all(|e| e.code_only));
    let touch = perox_designer::catalog::kind("TouchArea").unwrap();
    assert!(
        touch
            .events
            .iter()
            .any(|e| e.name == "scroll-event" && e.code_only)
    );
    assert!(
        touch
            .events
            .iter()
            .any(|e| e.name == "clicked" && !e.code_only)
    );
}
