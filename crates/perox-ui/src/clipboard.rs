//! The system clipboard's text, for an app's own Copy and Paste buttons (text fields
//! have their own).
//!
//! ```ignore
//! perox_ui::clipboard::set_text(&ui.get_link())?;
//! if let Some(text) = perox_ui::clipboard::text() { ui.set_link(text.into()); }
//! ```

/// The clipboard's text, if it holds any. (Android lets an app read it only while the
/// app is in front.)
pub fn text() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        crate::android_native::clipboard_text()
    }
    #[cfg(not(target_os = "android"))]
    {
        arboard::Clipboard::new().ok()?.get_text().ok()
    }
}

/// Puts text on the clipboard.
pub fn set_text(text: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        crate::android_native::set_clipboard_text(text)
    }
    #[cfg(not(target_os = "android"))]
    {
        arboard::Clipboard::new()
            .and_then(|mut c| c.set_text(text))
            .map_err(|e| format!("the clipboard: {e}"))
    }
}
