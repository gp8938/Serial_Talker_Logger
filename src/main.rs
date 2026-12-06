mod autolog;
mod baud;
mod config;
mod export;
mod formatter;
mod gui;
mod history;
mod serial;

fn main() -> Result<(), eframe::Error> {
    gui::run()
}
