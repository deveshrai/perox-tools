"""Word Counter: what the made app's code differs in from the sample's."""


def adapt(src, form):
    # Not rebuilt yet: the About dialog (a second component). A message box instead.
    src = src.replace('''        if let Ok(about) = AboutDialog::new() {
            let _ = about.exec(Some(ui.window()), |_| {});
        }''', '''        perox_ui::msgbox::info(ui, "About", "Word Counter counts the words you type.");''')
    # The new-app template has no test backend (i-slint-backend-testing): the plain test.
    a = src.find("    #[test]\n    fn handlers_update_the_window")
    if a >= 0:
        src = src[:a].rstrip() + "\n}\n"
    return src
