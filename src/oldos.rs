//! How older systems would have said a Linux command.

mod book;
mod command;

use crate::term::{Colors, Result, Term};

pub fn menu(term: &Term) -> Result {
    let Colors { bold, dim, magenta, reset, .. } = term.colors;
    term.clear()?;
    term.line(&format!("{bold}{magenta}Old OS translator{reset}"))?;
    term.line("Type a Linux command to see it on older systems.")?;
    loop {
        term.line(&format!("\n{dim}for example: ls -la, or b to go back{reset}"))?;
        term.prompt("$")?;
        match term.read_line()?.as_str() {
            "" => {}
            "b" | "B" | "q" | "Q" => return Ok(()),
            line => term.print(&command::translate(line, term.colors))?,
        }
    }
}
