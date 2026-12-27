//! Shoot the aliens before they land.

use super::{Field, Game, HEIGHT, Status, WIDTH};
use crate::rng::Rng;
use crate::term::Colors;

const COLUMNS: i32 = 7;
const ROWS: i32 = 3;

type Point = (i32, i32);

pub struct Invaders {
    status: Status,
    player: i32,
    shot: Option<Point>,
    bombs: Vec<Point>,
    /// The column and row of each alien left in the wave.
    aliens: Vec<Point>,
    /// Where the wave is, and which way it is going.
    wave: Point,
    direction: i32,
}

impl Invaders {
    pub fn new() -> Self {
        let mut invaders = Self {
            status: Status::with_lives(3),
            player: 14,
            shot: None,
            bombs: Vec::new(),
            aliens: Vec::new(),
            wave: (0, 0),
            direction: 1,
        };
        invaders.new_wave();
        invaders
    }

    fn new_wave(&mut self) {
        self.aliens = (0..COLUMNS).flat_map(|c| (0..ROWS).map(move |r| (c, r))).collect();
        self.wave = (5, 1);
        self.direction = 1;
        self.shot = None;
    }

    fn position(&self, (column, row): Point) -> Point {
        (self.wave.0 + column * 3, self.wave.1 + row)
    }

    /// Removes the alien the shot is on, if any.
    fn hit(&mut self) {
        let Some(shot) = self.shot else { return };
        if let Some(i) = self.aliens.iter().position(|&alien| self.position(alien) == shot) {
            self.aliens.swap_remove(i);
            self.status.score += 10;
            self.shot = None;
        }
    }
}

impl Game for Invaders {
    const NAME: &'static str = "SPACE INVADERS";
    const HELP: &'static str = "left/right move, space fire";

    fn status(&self) -> &Status {
        &self.status
    }

    fn press(&mut self, key: u8) {
        match key {
            b'a' => self.player = (self.player - 1).max(0),
            b'd' => self.player = (self.player + 1).min(WIDTH - 1),
            b' ' if self.shot.is_none() => self.shot = Some((self.player, HEIGHT - 1)),
            _ => {}
        }
    }

    fn step(&mut self, tick: u64, rng: &mut Rng) {
        self.hit();
        if let Some((x, y)) = self.shot {
            self.shot = (y > 0).then_some((x, y - 1));
            self.hit();
        }
        // The fewer aliens there are, the faster they go.
        if tick.is_multiple_of(2 + self.aliens.len() as u64 / 3) {
            let x = self.wave.0 + self.direction;
            if (0..=WIDTH - 19).contains(&x) {
                self.wave.0 = x;
            } else {
                self.direction = -self.direction;
                self.wave.1 += 1;
            }
            self.hit();
        }
        if tick.is_multiple_of(2) {
            for (x, y) in &mut self.bombs {
                *y += 1;
                if (*x, *y) == (self.player, HEIGHT - 1) {
                    self.status.lose_life();
                }
            }
            self.bombs.retain(|&(_, y)| y < HEIGHT - 1);
        }
        if !self.aliens.is_empty() && self.bombs.len() < 3 && rng.chance(0.08) {
            let alien = self.aliens[rng.below(self.aliens.len())];
            self.bombs.push(self.position(alien));
        }
        if self.aliens.iter().any(|&alien| self.position(alien).1 >= HEIGHT - 1) {
            self.status.over = true;
        }
        if self.aliens.is_empty() {
            self.new_wave();
        }
    }

    fn draw(&self, field: &mut Field, colors: Colors) {
        for &alien in &self.aliens {
            let (x, y) = self.position(alien);
            field.put(x, y, 'W', colors.green);
        }
        for &(x, y) in &self.bombs {
            field.put(x, y, '!', colors.red);
        }
        if let Some((x, y)) = self.shot.filter(|&(_, y)| y < HEIGHT - 1) {
            field.put(x, y, '|', colors.yellow);
        }
        field.put(self.player, HEIGHT - 1, 'A', colors.cyan);
    }
}
