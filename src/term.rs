//! The terminal: colors, line input, raw mode and size.

use std::env;
use std::io::{self, BufRead, IsTerminal, Write};
use std::process::{Command, Stdio};

/// Why the app is stopping early.
#[derive(Debug)]
pub enum Quit {
    /// There is no more input.
    Eof,
    /// Ctrl-C was typed while the terminal was in raw mode.
    Interrupt,
    Io(io::Error),
}

impl From<io::Error> for Quit {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub type Result<T = ()> = std::result::Result<T, Quit>;

/// Escape sequences for the colors the app uses, all empty when color is off.
#[derive(Clone, Copy, Debug, Default)]
pub struct Colors {
    pub bold: &'static str,
    pub dim: &'static str,
    pub red: &'static str,
    pub green: &'static str,
    pub yellow: &'static str,
    pub magenta: &'static str,
    pub cyan: &'static str,
    pub reset: &'static str,
}

impl Colors {
    const ANSI: Self = Self {
        bold: "\x1b[1m",
        dim: "\x1b[2m",
        red: "\x1b[31m",
        green: "\x1b[32m",
        yellow: "\x1b[33m",
        magenta: "\x1b[35m",
        cyan: "\x1b[36m",
        reset: "\x1b[0m",
    };

    pub fn enabled(&self) -> bool {
        !self.reset.is_empty()
    }
}

/// An environment variable that is set to something.
pub fn var(name: &str) -> Option<String> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string_lossy().into_owned())
}

pub fn flag(name: &str) -> bool {
    var(name).is_some()
}

#[derive(Debug)]
pub struct Term {
    /// Output goes to a terminal that understands escape sequences.
    pub tty: bool,
    pub colors: Colors,
}

impl Term {
    /// Colors only on a capable terminal. `NO_COLOR` turns them off,
    /// `CLICOLOR_FORCE` on.
    pub fn from_env() -> Self {
        let tty = io::stdout().is_terminal() && var("TERM").as_deref() != Some("dumb");
        let color = !flag("NO_COLOR") && (flag("CLICOLOR_FORCE") || tty);
        let colors = if color { Colors::ANSI } else { Colors::default() };
        Self { tty, colors }
    }

    /// Someone is typing at a terminal and watching it.
    pub fn interactive(&self) -> bool {
        self.tty && io::stdin().is_terminal()
    }

    pub fn print(&self, text: &str) -> Result {
        let mut out = io::stdout().lock();
        out.write_all(text.as_bytes())?;
        out.flush()?;
        Ok(())
    }

    pub fn line(&self, text: &str) -> Result {
        self.print(&format!("{text}\n"))
    }

    pub fn clear(&self) -> Result {
        if self.tty {
            self.print("\x1b[H\x1b[2J")?;
        }
        Ok(())
    }

    pub fn prompt(&self, text: &str) -> Result {
        let Colors { bold, cyan, reset, .. } = self.colors;
        self.print(&format!("{bold}{cyan}{text}{reset} "))
    }

    /// Reads a line, without the blanks around it.
    pub fn read_line(&self) -> Result<String> {
        let mut bytes = Vec::new();
        io::stdin().lock().read_until(b'\n', &mut bytes)?;
        if bytes.pop() != Some(b'\n') {
            return Err(Quit::Eof);
        }
        let line = String::from_utf8_lossy(&bytes);
        Ok(line.trim_matches([' ', '\t']).to_owned())
    }
}

/// Runs `stty` on the terminal that input comes from.
fn stty(args: &[&str]) -> io::Result<String> {
    let output =
        Command::new("stty").args(args).stdin(Stdio::inherit()).stderr(Stdio::null()).output()?;
    if !output.status.success() {
        return Err(io::Error::other("stty failed"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// The terminal's rows and columns, if it says.
pub fn size() -> Option<(usize, usize)> {
    parse_size(&stty(&["size"]).ok()?)
}

pub fn parse_size(size: &str) -> Option<(usize, usize)> {
    let (rows, cols) = size.split_once(' ')?;
    Some((rows.parse().ok()?, cols.parse().ok()?))
}

/// While this lives, keys arrive one at a time without being echoed, reads do
/// not block and the cursor is hidden. Dropping it puts the terminal back.
#[derive(Debug)]
pub struct RawMode {
    saved: String,
}

impl RawMode {
    pub fn enter() -> io::Result<Self> {
        let raw = Self { saved: stty(&["-g"])? };
        // Without isig, Ctrl-C arrives as a key, so the terminal is still restored.
        stty(&["-icanon", "-echo", "-isig", "min", "0", "time", "0"])?;
        print!("\x1b[?25l\x1b[H\x1b[2J");
        io::stdout().flush()?;
        Ok(raw)
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        // Nothing useful can be done if restoring fails.
        let _ = stty(&[&self.saved]);
        let mut out = io::stdout();
        let _ = out.write_all(b"\x1b[0m\x1b[?25h");
        let _ = out.flush();
    }
}
