#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    // The job manager starts this same executable as a calculation worker.
    if std::env::args().nth(1).as_deref() == Some("--worker") {
        return voltaris_worker::run();
    }
    voltaris_lib::run();
    std::process::ExitCode::SUCCESS
}
