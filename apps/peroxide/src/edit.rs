//! The Edit menu. Each item is a command that asks for an edit; on the next frame the
//! app gives the keyboard back to what had it before the menu opened (the code editor, a
//! text field, or nothing: the form designer) and sends it the item's key, or the
//! clipboard's event. So the menu does exactly what its shortcut does, wherever it is.
//! Undo and Redo are the file's own (`edit.undo`, `edit.redo` in ide.rs).

use eframe::egui::{self, Event, Modifiers};
use perox_core::{Access, CommandBus, CommandSpec};
use serde_json::json;

use crate::commands::AppState;
use crate::keymap;

/// `(id, title, description)`, in the menu's order.
pub const COMMANDS: &[(&str, &str, &str)] = &[
    (
        "edit.cut",
        "Cut",
        "Cuts the selection (text, or the designer's selected elements) to the clipboard.",
    ),
    (
        "edit.copy",
        "Copy",
        "Copies the selection (text, or the designer's selected elements as .slint) to the clipboard.",
    ),
    (
        "edit.paste",
        "Paste",
        "Pastes the clipboard's text: into the code editor or a text field at the cursor, or as elements into the designer's selection.",
    ),
    (
        "edit.delete",
        "Delete",
        "Deletes the selection: text after the cursor, or the designer's selected elements.",
    ),
    (
        "edit.select_all",
        "Select All",
        "Selects all the text, or in the form designer every element beside the selected one.",
    ),
    (
        "edit.duplicate",
        "Duplicate",
        "In the form designer, copies the selected elements in place. In the code editor, adds the next occurrence of the selection to the selections.",
    ),
    ("edit.find", "Find…", "Opens the code editor's find bar."),
    (
        "edit.replace",
        "Replace…",
        "Opens the code editor's find bar with replacing.",
    ),
    (
        "edit.find_next",
        "Find Next",
        "Goes to the next match of the find bar's text.",
    ),
    (
        "edit.find_previous",
        "Find Previous",
        "Goes to the previous match of the find bar's text.",
    ),
    (
        "edit.toggle_comment",
        "Toggle Comment",
        "Comments out the selected lines in the code editor, or uncomments them.",
    ),
    (
        "edit.indent",
        "Indent",
        "Indents the selected lines in the code editor.",
    ),
    (
        "edit.outdent",
        "Outdent",
        "Outdents the selected lines in the code editor.",
    ),
];

pub fn register(bus: &mut CommandBus<AppState>) {
    for &(id, title, desc) in COMMANDS {
        bus.register(
            CommandSpec::new(id, title, Access::Edit).description(desc),
            move |s: &mut AppState, _| {
                s.edit_request = Some(id);
                s.ctx.request_repaint();
                Ok(json!({ "requested": true }))
            },
        )
        .expect("edit command ids are valid and unique");
    }
}

/// The input that does `id`: the clipboard's events, else its key as the platform
/// sends it. `clipboard` is asked only for Paste.
pub fn events(id: &str, clipboard: impl FnOnce() -> Option<String>) -> Vec<Event> {
    match id {
        "edit.cut" => return vec![Event::Cut],
        "edit.copy" => return vec![Event::Copy],
        "edit.paste" => return clipboard().map(Event::Paste).into_iter().collect(),
        _ => {}
    }
    let Some(s) = keymap::shortcut_for(id) else {
        return Vec::new();
    };
    let modifiers = platform(s.modifiers);
    [true, false]
        .into_iter()
        .map(|pressed| Event::Key {
            key: s.logical_key,
            physical_key: Some(s.logical_key),
            pressed,
            repeat: false,
            modifiers,
        })
        .collect()
}

/// `COMMAND` as this platform's keyboard sends it (⌘ on macOS, Ctrl elsewhere).
fn platform(m: Modifiers) -> Modifiers {
    let mac = perox_platform::MODIFIER == perox_platform::Modifier::Command;
    Modifiers {
        mac_cmd: m.command && mac,
        ctrl: m.ctrl || (m.command && !mac),
        ..m
    }
}

/// The system clipboard's text.
pub fn clipboard_text() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        crate::android::clipboard_text()
    }
    #[cfg(not(target_os = "android"))]
    {
        arboard::Clipboard::new().ok()?.get_text().ok()
    }
}

/// What the keyboard goes back to when an Edit item runs: what had it before a menu
/// opened. Kept while a menu is open (clicking one moves the keyboard to it).
#[derive(Default)]
pub struct Target {
    focus: Option<egui::Id>,
    /// A text field's cursor and selection then: clicking the menu clears them, and
    /// Copy needs the selection back.
    text: Option<egui::text_edit::TextEditState>,
}

impl Target {
    /// At the start of each frame, before its input: noted while no menu is open, else
    /// the request is turned into input for the widget that had the keyboard.
    pub fn frame(&mut self, ctx: &egui::Context, state: &mut AppState, input: &mut egui::RawInput) {
        if let Some(id) = state.edit_request.take() {
            let focus = self.focus;
            if let (Some(f), Some(t)) = (focus, self.text.clone()) {
                t.store(ctx, f);
            }
            ctx.memory_mut(|m| match focus {
                Some(f) => m.request_focus(f),
                None => {
                    if let Some(f) = m.focused() {
                        m.surrender_focus(f);
                    }
                }
            });
            input.events.extend(events(id, clipboard_text));
        } else if !egui::Popup::is_any_open(ctx) && !state.show_palette && !clicking(ctx, input) {
            self.focus = ctx.memory(|m| m.focused());
            self.text = self
                .focus
                .and_then(|f| egui::text_edit::TextEditState::load(ctx, f));
        }
    }
}

/// A mouse button is down, or goes down or up in this input: a click on the Edit menu
/// takes the keyboard from a text field before the menu opens, so what had it isn't
/// noted then (it is again once the pointer is still).
fn clicking(ctx: &egui::Context, input: &egui::RawInput) -> bool {
    ctx.input(|i| i.pointer.any_down())
        || input
            .events
            .iter()
            .any(|e| matches!(e, Event::PointerButton { .. } | Event::Touch { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Key;

    #[test]
    fn every_edit_command_makes_input() {
        for &(id, _, _) in COMMANDS {
            let got = events(id, || Some("x".into()));
            assert!(!got.is_empty(), "{id} makes no input");
        }
    }

    #[test]
    fn select_all_is_the_platforms_command_a() {
        let got = events("edit.select_all", || None);
        let Event::Key {
            key,
            modifiers,
            pressed,
            ..
        } = &got[0]
        else {
            panic!("not a key: {got:?}");
        };
        assert_eq!((*key, *pressed), (Key::A, true));
        assert!(modifiers.command && !modifiers.shift);
        assert!(modifiers.mac_cmd || modifiers.ctrl);
    }

    #[test]
    fn paste_is_the_clipboards_text_and_nothing_without_it() {
        assert_eq!(
            events("edit.paste", || Some("hi".into())),
            [Event::Paste("hi".into())]
        );
        assert!(events("edit.paste", || None).is_empty());
    }

    #[test]
    fn the_menus_items_are_commands() {
        let mut bus = CommandBus::<AppState>::new();
        register(&mut bus);
        for &(id, title, _) in COMMANDS {
            assert_eq!(bus.spec(id).map(|s| s.title), Some(title));
        }
    }
}
