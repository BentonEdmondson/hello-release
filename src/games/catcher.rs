//! Catch the stars, dodge the bombs.

use super::{Field, Game, HEIGHT, Status, WIDTH};
use crate::rng::Rng;
use crate::term::Colors;

struct Falling {
    x: i32,
    y: i32,
    bomb: bool,
}

pub struct Catcher {
    status: Status,
    /// The left edge of the three wide basket.
    basket: i32,
    falling: Vec<Falling>,
    moves: u64,
}

impl Catcher {
    pub fn new() -> Self {
        Self { status: Status::with_lives(3), basket: 13, falling: Vec::new(), moves: 0 }
    }
}

impl Game for Catcher {
    const NAME: &'static str = "STAR CATCHER";
    const HELP: &'static str = "catch *, dodge @";

    fn status(&self) -> &Status {
        &self.status
    }

    fn press(&mut self, key: u8) {
        match key {
            b'a' => self.basket = (self.basket - 1).max(0),
            b'd' => self.basket = (self.basket + 1).min(WIDTH - 3),
            _ => {}
        }
    }

    fn step(&mut self, tick: u64, rng: &mut Rng) {
        // Things fall faster after 15 stars.
        if !tick.is_multiple_of(if self.status.score < 15 { 3 } else { 2 }) {
            return;
        }
        for item in &mut self.falling {
            item.y += 1;
            if item.y >= HEIGHT - 1 && (self.basket..self.basket + 3).contains(&item.x) {
                if item.bomb {
                    self.status.lose_life();
                } else {
                    self.status.score += 1;
                }
            }
        }
        self.falling.retain(|item| item.y < HEIGHT - 1);
        if self.moves.is_multiple_of(4) {
            let x = rng.below(WIDTH as usize) as i32;
            self.falling.push(Falling { x, y: 0, bomb: rng.chance(0.3) });
        }
        self.moves += 1;
    }

    fn draw(&self, field: &mut Field, colors: Colors) {
        for &Falling { x, y, bomb } in &self.falling {
            let (symbol, color) = if bomb { ('@', colors.red) } else { ('*', colors.yellow) };
            field.put(x, y, symbol, color);
        }
        for (x, symbol) in (self.basket..).zip(['\\', '_', '/']) {
            field.put(x, HEIGHT - 1, symbol, colors.cyan);
        }
    }
}
