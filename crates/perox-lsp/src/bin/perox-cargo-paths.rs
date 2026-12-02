//! `perox-cargo-paths <root> -- <program> <args…>`: runs cargo and passes its JSON
//! messages on with every file name made absolute. On Android, where PeroxIDE is a
//! library inside the app and can't be started as a program, rust-analyzer's check on
//! save runs through this (see `perox_lsp::light::run_with_absolute_paths`).

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    std::process::exit(perox_lsp::light::run_with_absolute_paths(&args));
}
