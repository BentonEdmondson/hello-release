//! The small games. Each runs on a 30 by 15 field, ten ticks a second.

mod catcher;
pub mod input;
mod invaders;
mod snake;
mod tunnel;

use std::time::Duration;

use crate::rng::Rng;
use crate::term::{Colors, Result, Term};
use catcher::Catcher;
use input::Keys;
use invaders::Invaders;
use snake::Snake;
use tunnel::Tunnel;

pub const WIDTH: i32 = 30;
pub const HEIGHT: i32 = 15;

/// What every game keeps count of.
#[derive(Debug, Default)]
pub struct Status {
    pub score: u32,
    /// Zero in games without lives, and once they are used up.
    pub lives: u32,
    pub over: bool,
}

impl Status {
    pub fn with_lives(lives: u32) -> Self {
        Self { lives, ..Self::default() }
    }

    pub fn lose_life(&mut self) {
        self.lives = self.lives.saturating_sub(1);
        self.over |= self.lives == 0;
    }
}

/// The picture of the field.
pub struct Field {
    cells: Vec<Option<(char, &'static str)>>,
}

impl Field {
    fn new() -> Self {
        Self { cells: vec![None; (WIDTH * HEIGHT) as usize] }
    }

    /// Draws a character, unless it is off the field.
    pub fn put(&mut self, x: i32, y: i32, symbol: char, color: &'static str) {
        if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
            self.cells[(y * WIDTH + x) as usize] = Some((symbol, color));
        }
    }
}

trait Game {
    const NAME: &'static str;
    const HELP: &'static str;

    fn status(&self) -> &Status;
    fn press(&mut self, key: u8);
    /// Moves the game on. `tick` counts from 1.
    fn step(&mut self, tick: u64, rng: &mut Rng);
    fn draw(&self, field: &mut Field, colors: Colors);
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Snake,
    Invaders,
    Catcher,
    Tunnel,
}

/// Plays a game, and returns the message for the menu.
pub fn play(term: &Term, kind: Kind) -> Result<String> {
    let Some(keys) = Keys::open(term, Duration::from_millis(100))? else {
        let Colors { red, reset, .. } = term.colors;
        return Ok(format!("{red}Games need a terminal.{reset}"));
    };
    let mut rng = input::rng();
    match kind {
        Kind::Snake => run(term, keys, Snake::new(&mut rng), rng),
        Kind::Invaders => run(term, keys, Invaders::new(), rng),
        Kind::Catcher => run(term, keys, Catcher::new(), rng),
        Kind::Tunnel => run(term, keys, Tunnel::new(), rng),
    }?;
    Ok(String::new())
}

fn run<G: Game>(term: &Term, mut keys: Keys, mut game: G, mut rng: Rng) -> Result {
    let scripted = keys.scripted();
    let mut tick = 0;
    term.print(&frame(&game, term.colors, scripted))?;
    while let Some(pressed) = keys.next()? {
        if pressed.contains(&b'q') {
            break;
        }
        if game.status().over {
            continue;
        }
        for key in pressed {
            game.press(key);
        }
        tick += 1;
        game.step(tick, &mut rng);
        term.print(&frame(&game, term.colors, scripted))?;
    }
    Ok(())
}

fn frame<G: Game>(game: &G, colors: Colors, scripted: bool) -> String {
    let Colors { bold, dim, red, magenta, cyan, reset, .. } = colors;
    let status = game.status();
    let mut field = Field::new();
    game.draw(&mut field, colors);

    // On a terminal each frame is drawn over the last.
    let (home, eol) = if scripted { ("", "\n") } else { ("\x1b[H", "\x1b[K\n") };
    let bar = "─".repeat(WIDTH as usize);
    let mut out = format!("{home}{bold}{magenta}{}{reset}  Score: {}", G::NAME, status.score);
    if status.lives > 0 {
        out += &format!("  Lives: {}", status.lives);
    }
    out += &format!("{eol}{cyan}╭{bar}╮{reset}{eol}");
    for row in field.cells.chunks(WIDTH as usize) {
        out += &format!("{cyan}│{reset}");
        for cell in row {
            match cell {
                Some((symbol, color)) => out += &format!("{color}{symbol}{reset}"),
                None => out.push(' '),
            }
        }
        out += &format!("{cyan}│{reset}{eol}");
    }
    out += &format!("{cyan}╰{bar}╯{reset}{eol}");
    if status.over {
        out += &format!("{bold}{red}Game over!{reset} Press q to go back.{eol}");
    } else {
        out += &format!("{dim}{}, q quit{reset}{eol}", G::HELP);
    }
    out
}
