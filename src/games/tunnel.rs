//! Stay between the walls as the tunnel winds and narrows.

use std::collections::VecDeque;

use super::{Field, Game, HEIGHT, Status, WIDTH};
use crate::rng::Rng;
use crate::term::Colors;

/// The row the ship flies along.
const SHIP_ROW: i32 = HEIGHT - 3;

#[derive(Clone, Copy)]
struct Gap {
    left: i32,
    width: i32,
}

pub struct Tunnel {
    status: Status,
    ship: i32,
    /// The opening in each row, from the top.
    rows: VecDeque<Gap>,
}

impl Tunnel {
    pub fn new() -> Self {
        let straight = Gap { left: 8, width: 14 };
        Self { status: Status::default(), ship: 15, rows: (0..HEIGHT).map(|_| straight).collect() }
    }
}

impl Game for Tunnel {
    const NAME: &'static str = "TUNNEL RUN";
    const HELP: &'static str = "left/right steer";

    fn status(&self) -> &Status {
        &self.status
    }

    fn press(&mut self, key: u8) {
        match key {
            b'a' => self.ship = (self.ship - 1).max(0),
            b'd' => self.ship = (self.ship + 1).min(WIDTH - 1),
            _ => {}
        }
    }

    fn step(&mut self, tick: u64, rng: &mut Rng) {
        if tick.is_multiple_of(2) {
            let width = (14 - self.status.score as i32 / 30).max(6);
            let drift = rng.below(3) as i32 - 1;
            let left = (self.rows[0].left + drift).clamp(1, WIDTH - width - 1);
            self.rows.pop_back();
            self.rows.push_front(Gap { left, width });
            self.status.score += 1;
        }
        let Gap { left, width } = self.rows[SHIP_ROW as usize];
        if !(left..left + width).contains(&self.ship) {
            self.status.over = true;
        }
    }

    fn draw(&self, field: &mut Field, colors: Colors) {
        for (y, &Gap { left, width }) in (0..).zip(&self.rows) {
            for x in (0..left).chain(left + width..WIDTH) {
                field.put(x, y, '#', colors.magenta);
            }
        }
        let (symbol, color) = if self.status.over { ('X', colors.red) } else { ('A', colors.cyan) };
        field.put(self.ship, SHIP_ROW, symbol, color);
    }
}
