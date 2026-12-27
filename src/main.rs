//! hello: a tiny interactive terminal app.

#![forbid(unsafe_code)]

mod app;
mod breakout;
mod city;
mod games;
mod hn;
mod json;
mod motion;
mod oldos;
mod rng;
mod solve;
mod term;
mod tmp;
mod ui;

use std::io;
use std::process::ExitCode;

use term::{Quit, Term};

fn main() -> ExitCode {
    match app::run(&Term::from_env()) {
        Ok(()) | Err(Quit::Eof) => ExitCode::SUCCESS,
        Err(Quit::Interrupt) => ExitCode::from(130),
        Err(Quit::Io(error)) => {
            // Whoever was reading the output has gone, so there is nobody to tell.
            if error.kind() != io::ErrorKind::BrokenPipe {
                eprintln!("hello: {error}");
            }
            ExitCode::FAILURE
        }
    }
}
