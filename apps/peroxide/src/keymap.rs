//! Default keyboard shortcuts. `Modifiers::COMMAND` is ⌘ on macOS and Ctrl elsewhere.
//! User-defined overrides come later, stored in settings.

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

const CMD_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

#[rustfmt::skip]
pub const BINDINGS: &[(KeyboardShortcut, &str)] = &[
    // Most specific first: egui ignores extra Shift/Alt when matching (⇧⌘P would also match ⌘P).
    (KeyboardShortcut::new(CMD_SHIFT, Key::P), "view.command_palette"),
    (KeyboardShortcut::new(CMD_SHIFT, Key::T), "build.test"),
    (KeyboardShortcut::new(CMD_SHIFT, Key::K), "build.check"),
    (KeyboardShortcut::new(Modifiers::CTRL.plus(Modifiers::SHIFT), Key::G), "view.source_control"),
    (KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::ALT), Key::S), "file.save_all"),
    (KeyboardShortcut::new(Modifiers::SHIFT.plus(Modifiers::ALT), Key::F), "editor.format"),
    (KeyboardShortcut::new(Modifiers::SHIFT, Key::F5), "debug.stop"),
    (KeyboardShortcut::new(Modifiers::SHIFT, Key::F11), "debug.step_out"),
    (KeyboardShortcut::new(Modifiers::SHIFT, Key::F12), "editor.references"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::P), "view.quick_open"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma), "app.settings"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::Q), "app.quit"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::S), "file.save"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::O), "project.open_dialog"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::W), "file.close"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::B), "build.build"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::R), "build.run"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::Period), "editor.code_actions"),
    (KeyboardShortcut::new(Modifiers::CTRL, Key::G), "editor.goto_line_prompt"),
    (KeyboardShortcut::new(Modifiers::CTRL, Key::Backtick), "terminal.show"),
    (KeyboardShortcut::new(Modifiers::NONE, Key::F5), "debug.continue"),
    (KeyboardShortcut::new(Modifiers::NONE, Key::F9), "debug.toggle_breakpoint"),
    (KeyboardShortcut::new(Modifiers::NONE, Key::F10), "debug.step_over"),
    (KeyboardShortcut::new(Modifiers::NONE, Key::F11), "debug.step_in"),
    (KeyboardShortcut::new(Modifiers::NONE, Key::F2), "editor.rename_prompt"),
];

/// The Edit menu's keys: the focused widget (the code editor, the form designer, a text
/// field) handles them itself, so they're shown in the menu but not taken here. The menu
/// sends the same key to whatever had the keyboard.
#[rustfmt::skip]
pub const WIDGET_KEYS: &[(KeyboardShortcut, &str)] = &[
    (KeyboardShortcut::new(CMD_SHIFT, Key::Z), "edit.redo"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::Z), "edit.undo"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::X), "edit.cut"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::C), "edit.copy"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::V), "edit.paste"),
    (KeyboardShortcut::new(Modifiers::NONE, Key::Delete), "edit.delete"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::A), "edit.select_all"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::D), "edit.duplicate"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::F), "edit.find"),
    (KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::ALT), Key::F), "edit.replace"),
    (KeyboardShortcut::new(Modifiers::NONE, Key::F3), "edit.find_next"),
    (KeyboardShortcut::new(Modifiers::SHIFT, Key::F3), "edit.find_previous"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::Slash), "edit.toggle_comment"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::CloseBracket), "edit.indent"),
    (KeyboardShortcut::new(Modifiers::COMMAND, Key::OpenBracket), "edit.outdent"),
];

pub fn shortcut_for(id: &str) -> Option<KeyboardShortcut> {
    BINDINGS
        .iter()
        .chain(WIDGET_KEYS)
        .find(|(_, c)| *c == id)
        .map(|(s, _)| *s)
}

/// Commands whose shortcuts were pressed this frame (consumed, so widgets don't also see them).
pub fn pressed(ctx: &egui::Context) -> Vec<&'static str> {
    ctx.input_mut(|i| {
        BINDINGS
            .iter()
            .filter(|(s, _)| i.consume_shortcut(s))
            .map(|(_, id)| *id)
            .collect()
    })
}

/// A shortcut as menus and the palette show it, punctuation as itself ("Ctrl+,", not
/// egui's "Ctrl+Comma").
pub fn label(ctx: &egui::Context, shortcut: &KeyboardShortcut) -> String {
    let text = ctx.format_shortcut(shortcut);
    let key = shortcut.logical_key;
    let (name, symbol) = (key.name(), key.symbol_or_name());
    if symbol != name
        && symbol.chars().all(|c| c.is_ascii_punctuation())
        && let Some(head) = text.strip_suffix(name)
    {
        return format!("{head}{symbol}");
    }
    text
}

#[cfg(test)]
mod tests {
    use eframe::egui::{self, Event, Key, KeyboardShortcut, Modifiers, RawInput};

    fn press(key: Key, modifiers: Modifiers) -> Vec<&'static str> {
        let ctx = egui::Context::default();
        let input = RawInput {
            events: vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let mut got = Vec::new();
        let mut out = ctx.run_ui(input, |ui| got = super::pressed(ui.ctx()));
        out.textures_delta.clear();
        got
    }

    #[test]
    fn command_p_and_command_shift_p_are_different() {
        let cmd = Modifiers {
            mac_cmd: perox_platform::MODIFIER == perox_platform::Modifier::Command,
            ctrl: perox_platform::MODIFIER == perox_platform::Modifier::Control,
            command: true,
            ..Default::default()
        };
        assert_eq!(press(Key::P, cmd), ["view.quick_open"]);
        assert_eq!(
            press(Key::P, cmd.plus(Modifiers::SHIFT)),
            ["view.command_palette"]
        );
    }

    #[test]
    fn each_shortcut_fires_exactly_its_command() {
        let cmd = Modifiers {
            mac_cmd: perox_platform::MODIFIER == perox_platform::Modifier::Command,
            ctrl: perox_platform::MODIFIER == perox_platform::Modifier::Control,
            command: true,
            ..Default::default()
        };
        for (key, mods, want) in [
            (Key::S, cmd, "file.save"),
            (Key::S, cmd.plus(Modifiers::ALT), "file.save_all"),
            (Key::B, cmd, "build.build"),
            (Key::R, cmd, "build.run"),
            (Key::F5, Modifiers::NONE, "debug.continue"),
            (Key::F5, Modifiers::SHIFT, "debug.stop"),
            (Key::F9, Modifiers::NONE, "debug.toggle_breakpoint"),
            (Key::F10, Modifiers::NONE, "debug.step_over"),
            (Key::F11, Modifiers::NONE, "debug.step_in"),
            (Key::F11, Modifiers::SHIFT, "debug.step_out"),
            (Key::F2, Modifiers::NONE, "editor.rename_prompt"),
            (Key::F12, Modifiers::SHIFT, "editor.references"),
            (Key::Period, cmd, "editor.code_actions"),
            (Key::T, cmd.plus(Modifiers::SHIFT), "build.test"),
        ] {
            assert_eq!(press(key, mods), [want], "{key:?} {mods:?}");
        }
    }

    #[test]
    fn no_shortcut_is_bound_twice() {
        let mut keys: Vec<_> = super::BINDINGS
            .iter()
            .map(|(s, _)| format!("{s:?}"))
            .collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n);
    }

    #[test]
    fn punctuation_shows_as_itself() {
        let ctx = egui::Context::default();
        // Fonts come with the first frame.
        ctx.run_ui(RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let comma = KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);
        let l = super::label(&ctx, &comma);
        assert!(l.ends_with(',') && !l.contains("Comma"), "{l}");
        let s = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        assert_eq!(super::label(&ctx, &s), ctx.format_shortcut(&s));
    }
}
