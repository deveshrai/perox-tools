//! The model samples.

use std::rc::Rc;

use slint::{Model, ModelRc, StandardListViewItem, VecModel};

use crate::MainWindow;

// ANCHOR: vec_model
pub fn names(ui: &MainWindow) {
    // `in-out property <[StandardListViewItem]> names;`, shown by a StandardListView.
    let names = Rc::new(VecModel::<StandardListViewItem>::default());
    ui.set_names(ModelRc::from(names.clone()));

    // Keep `names` (in your state, say): the list follows every change to it.
    names.push("Ada Lovelace".into());
    names.push("Grace Hopper".into());
    names.set_row_data(0, "Ada King".into());
    names.remove(1);
    assert_eq!(names.row_count(), 1);
}
// ANCHOR_END: vec_model

// ANCHOR: load_image
/// Shows a picture chosen at run time (Slint embeds the ones known at build time).
#[allow(dead_code)]
pub fn show_picture(path: &std::path::Path) -> Result<slint::Image, String> {
    slint::Image::load_from_path(path).map_err(|_| format!("{} isn't a picture", path.display()))
}
// ANCHOR_END: load_image

// ANCHOR: language
/// Switches the app's language to one of its bundled translations.
#[allow(dead_code)]
pub fn use_language(code: &str) {
    if slint::select_bundled_translation(code).is_err() {
        eprintln!("no {code} translation; keeping the system's language");
    }
}
// ANCHOR_END: language
