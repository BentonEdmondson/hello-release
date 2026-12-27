//! Eat the food, avoid the walls and yourself.

use std::collections::VecDeque;

use super::{Field, Game, HEIGHT, Status, WIDTH};
use crate::rng::Rng;
use crate::term::Colors;

type Point = (i32, i32);

pub struct Snake {
    status: Status,
    /// From the tail at the front to the head at the back.
    body: VecDeque<Point>,
    heading: Point,
    /// Turns typed but not yet made.
    turns: VecDeque<Point>,
    food: Point,
}

impl Snake {
    pub fn new(rng: &mut Rng) -> Self {
        let mut snake = Self {
            status: Status::default(),
            body: (12..15).map(|x| (x, 7)).collect(),
            heading: (1, 0),
            turns: VecDeque::new(),
            food: (0, 0),
        };
        snake.place_food(rng);
        snake
    }

    fn place_food(&mut self, rng: &mut Rng) {
        if self.body.len() >= (WIDTH * HEIGHT) as usize {
            self.status.over = true;
            return;
        }
        loop {
            self.food = (rng.below(WIDTH as usize) as i32, rng.below(HEIGHT as usize) as i32);
            if !self.body.contains(&self.food) {
                break;
            }
        }
    }

    /// Takes the next turn that is not straight ahead or straight back.
    fn turn(&mut self) {
        while let Some((x, y)) = self.turns.pop_front() {
            if (x == 0) != (self.heading.0 == 0) {
                self.heading = (x, y);
                break;
            }
        }
    }
}

impl Game for Snake {
    const NAME: &'static str = "SNAKE";
    const HELP: &'static str = "arrows/WASD turn";

    fn status(&self) -> &Status {
        &self.status
    }

    fn press(&mut self, key: u8) {
        let turn = match key {
            b'w' => (0, -1),
            b's' => (0, 1),
            b'a' => (-1, 0),
            b'd' => (1, 0),
            _ => return,
        };
        if self.turns.len() < 2 {
            self.turns.push_back(turn);
        }
    }

    fn step(&mut self, tick: u64, rng: &mut Rng) {
        if !tick.is_multiple_of(2) {
            return;
        }
        self.turn();
        let Some(&(x, y)) = self.body.back() else { return };
        let next = (x + self.heading.0, y + self.heading.1);
        if !(0..WIDTH).contains(&next.0) || !(0..HEIGHT).contains(&next.1) {
            self.status.over = true;
            return;
        }
        let grows = next == self.food;
        if !grows {
            self.body.pop_front();
        }
        if self.body.contains(&next) {
            self.status.over = true;
            return;
        }
        self.body.push_back(next);
        if grows {
            self.status.score += 1;
            self.place_food(rng);
        }
    }

    fn draw(&self, field: &mut Field, colors: Colors) {
        field.put(self.food.0, self.food.1, '*', colors.red);
        for (i, &(x, y)) in self.body.iter().enumerate() {
            let symbol = if i + 1 == self.body.len() { '@' } else { 'o' };
            field.put(x, y, symbol, colors.green);
        }
    }
}
