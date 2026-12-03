//! Goya (گویا) for Windows: offline system-wide voice typing with tinyasr. GPL-3.0-or-later.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod barlayout;
mod catalog;
mod cli;
mod engine;
mod gate;
mod resample;
mod settings;
mod store;
mod text;
mod wav;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    win::main();
}

#[cfg(not(windows))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = std::env::temp_dir().join("goya-models");
    match cli::run(&args, root, &cli::Curl) {
        Some(c) => std::process::exit(c),
        None => eprintln!("host build: only the self-tests are available (--selftest, --download, --selftest-installed)"),
    }
}
