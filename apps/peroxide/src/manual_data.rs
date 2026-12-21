//! The manual's command reference (docs/manual/data/commands.json) is made from the
//! registered commands. This test fails when it's out of date; refresh it with
//! `PEROX_UPDATE_DOCS=1 cargo test -p peroxide manual_data`.

#[cfg(test)]
mod tests {
    use eframe::egui::{KeyboardShortcut, ModifierNames};
    use perox_core::{Access, CommandBus};
    use serde_json::{Value, json};

    use crate::commands::AppState;

    fn shortcut(s: &KeyboardShortcut, mac: bool) -> String {
        let names = if mac {
            ModifierNames::SYMBOLS
        } else {
            ModifierNames::NAMES
        };
        s.format(&names, mac)
    }

    fn commands() -> Value {
        let mut bus: CommandBus<AppState> = CommandBus::new();
        crate::commands::register(&mut bus);
        crate::ide::register_all(&mut bus);
        crate::edit::register(&mut bus);
        crate::github::register(&mut bus);
        crate::testing::register(&mut bus);
        crate::debug::register(&mut bus);
        crate::git::register(&mut bus);
        crate::devices::register(&mut bus);
        let mut specs: Vec<_> = bus.specs().cloned().collect();
        specs.sort_by_key(|s| s.id);
        let list: Vec<Value> = specs
            .iter()
            .map(|s| {
                let keys = crate::keymap::shortcut_for(s.id);
                json!({
                    "id": s.id,
                    "title": s.title,
                    "description": s.description,
                    "access": match s.access {
                        Access::Read => "read",
                        Access::Edit => "edit",
                        Access::Execute => "execute",
                    },
                    "agents": s.agent_visible,
                    "params": s.params,
                    "shortcut_mac": keys.map(|k| shortcut(&k, true)),
                    "shortcut": keys.map(|k| shortcut(&k, false)),
                })
            })
            .collect();
        json!({ "commands": list })
    }

    #[test]
    fn manual_data_commands_are_current() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/manual/data/commands.json"
        );
        let fresh = serde_json::to_string_pretty(&commands()).unwrap() + "\n";
        if std::env::var_os("PEROX_UPDATE_DOCS").is_some() {
            std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
            std::fs::write(path, &fresh).unwrap();
            return;
        }
        // (Windows checkouts may have CRLF line endings.)
        let old = std::fs::read_to_string(path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert!(
            old == fresh,
            "docs/manual/data/commands.json is out of date: run \
             PEROX_UPDATE_DOCS=1 cargo test -p peroxide manual_data"
        );
    }
}
