//! SYNQ: AirPods, connected as soon as their case is opened. No window, only an
//! icon next to the clock and a plate that says what has happened.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod brain;
mod devices;
mod paint;
mod signal;
mod speech;
mod words;

#[cfg(windows)]
mod about;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod audio;
#[cfg(windows)]
mod log;
#[cfg(windows)]
mod radio;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod stage;
#[cfg(windows)]
mod tray;

fn main() {
    #[cfg(windows)]
    app::run();
    #[cfg(not(windows))]
    eprintln!("This program is for Windows; only its tests run here.");
}
