#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    desktop_cat::app::run_app(false);
}
