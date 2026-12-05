// Always use the Windows GUI subsystem: a debug build otherwise opens a stray
// console window next to the app, and the tray app has no console output to show.
// `cfg(windows)` keeps the attribute valid on Linux/macOS, where it is unknown.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    envshelf_gui_lib::run();
}
