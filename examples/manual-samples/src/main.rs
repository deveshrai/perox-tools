//! Every Rust sample in the PeroxIDE manual. The manual includes the code between each
//! `// ANCHOR: name` and `// ANCHOR_END: name`.

// ANCHOR: include
perox_ui::include_ui!();
// ANCHOR_END: include

mod background_samples;
mod canvas_samples;
mod data_samples;
mod dialog_samples;
mod document_samples;
mod files_samples;
mod models_samples;
mod msgbox_samples;
mod resources_samples;
mod snapshot_samples;

use slint::{ComponentHandle, SharedString};

// ANCHOR: handlers
#[derive(Default)]
struct App {
    greeted: u32,
    /// Set by a Stop button: the background work checks it.
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    document: document_samples::Document,
}

impl MainWindowHandlers for App {
    fn greet_clicked(&mut self, ui: &MainWindow) {
        self.greeted += 1;
        let name = ui.get_name();
        ui.set_greeting(format!("Hello, {name}! ({} so far)", self.greeted).into());
    }

    fn name_edited(&mut self, ui: &MainWindow, text: SharedString) {
        ui.set_status(format!("{} letters", text.chars().count()).into());
    }

    fn format_price(&mut self, _ui: &MainWindow, pence: i32) -> SharedString {
        format!("£{}.{:02}", pence / 100, pence % 100).into()
    }
    // ANCHOR_END: handlers

    fn open_clicked(&mut self, ui: &MainWindow) {
        files_samples::open_text(ui);
    }

    fn save_clicked(&mut self, ui: &MainWindow) {
        files_samples::save_text(ui);
        self.document.save(ui);
    }

    fn folder_clicked(&mut self, ui: &MainWindow) {
        files_samples::choose_folder(ui);
    }

    fn delete_clicked(&mut self, ui: &MainWindow) {
        msgbox_samples::delete(ui);
    }

    fn quit_clicked(&mut self, ui: &MainWindow) {
        msgbox_samples::quit(ui);
    }

    fn custom_box_clicked(&mut self, ui: &MainWindow) {
        msgbox_samples::custom(ui);
        msgbox_samples::one_liners(ui);
    }

    fn about_clicked(&mut self, ui: &MainWindow) {
        dialog_samples::about(ui);
    }

    fn settings_clicked(&mut self, ui: &MainWindow) {
        dialog_samples::settings(ui);
    }

    fn report_clicked(&mut self, ui: &MainWindow) {
        background_samples::report(ui);
        background_samples::count_files(ui, &mut self.stop);
        models_samples::names(ui);
    }

    fn count_clicked(&mut self, ui: &MainWindow) {
        ui.set_count(ui.get_count() + 1);
    }

    fn snapshot_clicked(&mut self, ui: &MainWindow) {
        snapshot_samples::save(ui);
    }

    fn load_clicked(&mut self, ui: &MainWindow) {
        if let Some(help) = resources_samples::resource("help") {
            ui.set_status(format!("Help is in {}", help.display()).into());
        }
        if let Err(e) = data_samples::load(ui) {
            perox_ui::msgbox::error(ui, "Couldn't load", &e.to_string());
        }
    }

    fn plot_resized(&mut self, ui: &MainWindow) {
        canvas_samples::draw_chart(ui);
    }
}

// ANCHOR: main
fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    // connect routes every callback to App's methods, and hands App back, shared.
    let app = ui.connect(App::default());
    ticker(&ui);
    document_samples::ask_before_closing(&ui);
    ui.run()?;
    println!("Greeted {} times", app.borrow().greeted);
    Ok(())
}
// ANCHOR_END: main

// ANCHOR: timer
/// Counts seconds in the status line, from Rust (a Timer element does it in .slint).
fn ticker(ui: &MainWindow) {
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let mut seconds = 0;
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(1),
        move || {
            seconds += 1;
            if let Some(ui) = weak.upgrade() {
                ui.set_status(format!("Open for {seconds} s").into());
            }
        },
    );
    // The timer runs while it's alive: keep it for the window's lifetime.
    std::mem::forget(timer);
}
// ANCHOR_END: timer

// ANCHOR: tests
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_are_formatted() {
        i_slint_backend_testing::init_no_event_loop();
        let ui = MainWindow::new().unwrap();
        // A handler is a plain method: call it with the window.
        let mut app = App::default();
        assert_eq!(app.format_price(&ui, 1234), "£12.34");
    }

    #[test]
    fn greeting_goes_through_the_handler() {
        i_slint_backend_testing::init_no_event_loop();
        let ui = MainWindow::new().unwrap();
        ui.connect(App::default());
        ui.set_name("Ada".into());
        ui.invoke_greet_clicked(); // as if the button were clicked
        assert_eq!(ui.get_greeting(), "Hello, Ada! (1 so far)");
    }
}
// ANCHOR_END: tests
