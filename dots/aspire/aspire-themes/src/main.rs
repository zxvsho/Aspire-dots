mod ui;
mod wayland;

use std::process::ExitCode;

fn main() -> ExitCode {
    match wayland::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("aspire-themes: {error:#}");
            ExitCode::FAILURE
        }
    }
}
