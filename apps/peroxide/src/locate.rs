//! Where things were drawn on the last frames: toolbar buttons, menus, panels, files in
//! the Explorer. The video recorder asks (`view.locate`) so the narrator can point at
//! them, and an agent can use it to know what's where on a screenshot.

use std::cell::RefCell;
use std::collections::HashMap;

use eframe::egui::{Context, Rect};

thread_local! {
    static RECTS: RefCell<HashMap<String, (Rect, u64)>> = RefCell::new(HashMap::new());
}

/// Records that `key` was drawn at `rect` (points) on this frame.
pub fn note(ctx: &Context, key: impl Into<String>, rect: Rect) {
    let pass = ctx.cumulative_pass_nr();
    RECTS.with(|r| {
        r.borrow_mut().insert(key.into(), (rect, pass));
    });
}

/// Where `key` was drawn, if it was drawn in the last few frames (so hidden things
/// aren't found).
pub fn get(ctx: &Context, key: &str) -> Option<Rect> {
    if key == COMPLETION {
        return perox_editor::view::completion_rect(ctx);
    }
    let now = ctx.cumulative_pass_nr();
    RECTS.with(|r| {
        r.borrow()
            .get(key)
            .filter(|(_, pass)| now.saturating_sub(*pass) <= 3)
            .map(|(rect, _)| *rect)
    })
}

/// Everything drawn in the last few frames, by key.
pub fn keys(ctx: &Context) -> Vec<String> {
    let now = ctx.cumulative_pass_nr();
    let mut keys: Vec<String> = RECTS.with(|r| {
        r.borrow()
            .iter()
            .filter(|(_, (_, pass))| now.saturating_sub(*pass) <= 3)
            .map(|(k, _)| k.clone())
            .collect()
    });
    if perox_editor::view::completion_rect(ctx).is_some() {
        keys.push(COMPLETION.to_owned());
    }
    keys.sort();
    keys
}

/// The code editor's completion popup.
const COMPLETION: &str = "editor.completion";
