//! Breakout on a table seen in perspective, with five levels and sound.

mod game;
mod render;
mod sound;

use std::time::Duration;

use crate::games::input::{self, Keys};
use crate::term::{self, Result, Term};
use game::{Game, LEVELS};
use render::Screen;
use sound::Speaker;

/// The smallest window the picture fits in.
const MIN_COLS: usize = 64;
const MIN_ROWS: usize = 22;

/// Plays the game, and returns the message for the menu.
pub fn play(term: &Term) -> Result<String> {
    let problem = |text: &str| Ok(format!("{}{text}{}", term.colors.red, term.colors.reset));
    if !input::available(term) {
        return problem("Games need a terminal.");
    }
    let testing = input::testing();
    let size = if testing {
        term::var("HELLO_SIZE").and_then(|size| term::parse_size(&size))
    } else {
        term::size()
    };
    // Some terminals do not say how big they are.
    let (rows, cols) = size.filter(|&(rows, cols)| rows > 0 && cols > 0).unwrap_or((24, 80));
    if cols < MIN_COLS || rows < MIN_ROWS {
        return problem("Breakout 3D needs a 64x22 window.");
    }

    let start = term::var("HELLO_LEVEL")
        .and_then(|level| level.parse().ok())
        .filter(|level| (1..=LEVELS.len()).contains(level))
        .unwrap_or(1);
    let mut game = Game::new(start - 1, input::rng(), term::flag("HELLO_AUTO"));
    let mut screen = Screen::new(rows, cols, term.colors.enabled(), testing);
    let mut speaker = Speaker::new(testing);
    let Some(mut keys) = Keys::open(term, Duration::from_millis(50))? else {
        return problem("Games need a terminal.");
    };

    term.print(&screen.draw(&game, speaker.muted))?;
    while let Some(pressed) = keys.next()? {
        for &key in &pressed {
            match key {
                b'm' => speaker.muted = !speaker.muted,
                _ => game.press(key),
            }
        }
        if pressed.contains(&b'q') {
            break;
        }
        let before = (game.outcome, game.level);
        game.tick();
        term.print(&speaker.play(game.take_sounds(), game.ticks))?;
        // Tests only look at the first frame, new levels, the end and the last one.
        if !testing || before != (game.outcome, game.level) {
            term.print(&screen.draw(&game, speaker.muted))?;
        }
    }
    if testing {
        term.print(&screen.draw(&game, speaker.muted))?;
    }
    if term.colors.enabled() {
        term.print(term.colors.reset)?;
    }
    Ok(String::new())
}
