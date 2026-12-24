//! The executable of the app Hako Bots (`app.rs`).

use std::process::ExitCode;

fn main() -> ExitCode {
    hako_runner::app::run().into()
}
