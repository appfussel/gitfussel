// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Started by git or ssh as their askpass program: answer the prompt and exit.
    if let Some(code) = gitfussel_lib::askpass::run_helper() {
        std::process::exit(code);
    }
    gitfussel_lib::run()
}
