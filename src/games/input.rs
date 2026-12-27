//! The keys pressed on each tick of a game.

use std::io::{self, Read};
use std::thread;
use std::time::Duration;

use crate::rng::Rng;
use crate::term::{self, Quit, RawMode, Result, Term};

/// With `HELLO_TEST` set, games are driven by the tests.
pub fn testing() -> bool {
    term::flag("HELLO_TEST")
}

/// Whether there is anything to play on.
pub fn available(term: &Term) -> bool {
    testing() || term.interactive()
}

/// The same numbers every time under test.
pub fn rng() -> Rng {
    if testing() { Rng::new(1) } else { Rng::from_clock() }
}

pub enum Keys {
    /// Each line of input is one tick.
    Script,
    Terminal {
        tick: Duration,
        _raw: RawMode,
    },
}

impl Keys {
    /// `None` when there is no terminal to play on.
    pub fn open(term: &Term, tick: Duration) -> Result<Option<Self>> {
        if !available(term) {
            return Ok(None);
        }
        if testing() {
            return Ok(Some(Self::Script));
        }
        Ok(Some(Self::Terminal { tick, _raw: RawMode::enter()? }))
    }

    pub fn scripted(&self) -> bool {
        matches!(self, Self::Script)
    }

    /// Waits for the next tick. `None` means a script has run out.
    pub fn next(&mut self) -> Result<Option<Vec<u8>>> {
        match self {
            Self::Script => match script_line() {
                Ok(line) => Ok(Some(decode(&line))),
                Err(Quit::Eof) => Ok(None),
                Err(other) => Err(other),
            },
            Self::Terminal { tick, .. } => {
                thread::sleep(*tick);
                let mut buffer = [0; 64];
                let read = io::stdin().read(&mut buffer)?;
                let keys = decode(&buffer[..read]);
                if keys.contains(&0x03) {
                    return Err(Quit::Interrupt);
                }
                Ok(Some(keys))
            }
        }
    }
}

/// A whole line, keeping the blanks, since space is a key.
fn script_line() -> Result<Vec<u8>> {
    let mut line = Vec::new();
    io::BufRead::read_until(&mut io::stdin().lock(), b'\n', &mut line)?;
    if line.pop() != Some(b'\n') {
        return Err(Quit::Eof);
    }
    Ok(line)
}

/// Lowercases keys, and turns the arrow keys into WASD.
fn decode(mut bytes: &[u8]) -> Vec<u8> {
    let mut keys = Vec::new();
    while let Some((&first, rest)) = bytes.split_first() {
        let (key, rest) = match (first, rest) {
            (0x1b, [b'[' | b'O', arrow @ b'A'..=b'D', after @ ..]) => {
                (b"wsda"[usize::from(arrow - b'A')], after)
            }
            _ => (first.to_ascii_lowercase(), rest),
        };
        keys.push(key);
        bytes = rest;
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn arrows_act_like_wasd() {
        assert_eq!(decode(b"\x1b[A\x1bOB\x1b[C\x1b[DQ "), b"wsdaq ");
    }
}
