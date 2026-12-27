//! The rules. `x` runs 0 to 40 across the table, `z` from 0 (near) to
//! `TABLE_DEPTH` (far), and `y` is up.

use std::collections::VecDeque;
use std::mem;

use super::sound::Sound;
use crate::rng::Rng;

pub const TABLE_WIDTH: f64 = 40.0;
pub const TABLE_DEPTH: f64 = 46.0;
pub const PADDLE_HALF_WIDTH: f64 = 4.0;
pub const COLUMNS: usize = 8;
pub const ROWS: usize = 6;
const PADDLE_MIN: f64 = PADDLE_HALF_WIDTH;
const PADDLE_MAX: f64 = TABLE_WIDTH - PADDLE_HALF_WIDTH;
/// How far the near edge of the nearest row of bricks is.
const BRICKS_NEAR: f64 = 20.0;
const PARTICLES: usize = 60;

/// Rows are listed far to near. Letters are colors, `S` takes two hits, `G`
/// three, and `#` is steel that never breaks.
pub const LEVELS: [(&str, &[&str]); 5] = [
    ("NEON GATE", &["mmmmmmmm", "bbbbbbbb", "gggggggg", "yyyyyyyy"]),
    ("PYRAMID", &["...SS...", "..rrrr..", ".oooooo.", "yyyyyyyy"]),
    ("CHECKERS", &["m.m.m.m.", ".b.b.b.b", "g.g.g.g.", ".y.y.y.y", "r.r.r.r."]),
    ("FORTRESS", &["SSSSSSSS", "bbbbbbbb", "bbGGGGbb", "........", "#..##..#"]),
    ("THE CORE", &["SSSSSSSS", "rrrrrrrr", "#mmGGmm#", "#mGGGGm#", "#oooooo#", ".#....#."]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Magenta,
    Armor,
    Gold,
    Steel,
}

impl Material {
    fn from_symbol(symbol: u8) -> Option<Self> {
        Some(match symbol {
            b'r' => Self::Red,
            b'o' => Self::Orange,
            b'y' => Self::Yellow,
            b'g' => Self::Green,
            b'b' => Self::Blue,
            b'm' => Self::Magenta,
            b'S' => Self::Armor,
            b'G' => Self::Gold,
            b'#' => Self::Steel,
            _ => return None,
        })
    }

    /// The hits a new brick takes. Steel ignores them.
    pub fn strength(self) -> u8 {
        match self {
            Self::Gold => 3,
            Self::Armor => 2,
            _ => 1,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Brick {
    pub material: Material,
    pub hits_left: u8,
    /// Ticks left to light up for after being struck.
    pub flash: u8,
}

/// A piece of debris.
#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub position: [f64; 3],
    velocity: [f64; 3],
    life: u32,
    /// Debris is mostly the color of its brick, with some white.
    pub tint: Option<Material>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Lost,
    Won,
}

/// A brick's column and row, the farthest row being 0.
type Place = (usize, usize);

/// The near edge of a row.
pub fn row_z(row: usize) -> f64 {
    BRICKS_NEAR + (ROWS - 1 - row) as f64 * 4.0
}

pub struct Game {
    pub score: u32,
    pub lives: u32,
    /// Counted from 0.
    pub level: usize,
    pub outcome: Option<Outcome>,
    pub ticks: u64,
    pub paddle: f64,
    /// Where the paddle is heading.
    target: f64,
    /// Across and along the table.
    pub ball: (f64, f64),
    velocity: (f64, f64),
    speed: f64,
    /// Ticks until the ball launches itself, or 0 when it is in play.
    hold: u32,
    /// Where the ball has just been, newest first.
    pub trail: VecDeque<(f64, f64)>,
    bricks: [[Option<Brick>; COLUMNS]; ROWS],
    /// Bricks look different from the last time this was cleared.
    pub bricks_changed: bool,
    pub particles: [Option<Particle>; PARTICLES],
    next_particle: usize,
    pub shake: u32,
    pub glow: u32,
    pub banner: u32,
    sounds: Vec<Sound>,
    rng: Rng,
    /// The test player keeps the paddle under the ball, this far off center.
    auto: Option<f64>,
}

impl Game {
    pub fn new(level: usize, rng: Rng, auto: bool) -> Self {
        let mut game = Self {
            score: 0,
            lives: 3,
            level,
            outcome: None,
            ticks: 0,
            paddle: 20.0,
            target: 20.0,
            ball: (20.0, 4.0),
            velocity: (0.0, 0.0),
            speed: 0.0,
            hold: 0,
            trail: VecDeque::new(),
            bricks: [[None; COLUMNS]; ROWS],
            bricks_changed: true,
            particles: [None; PARTICLES],
            next_particle: 0,
            shake: 0,
            glow: 0,
            banner: 0,
            sounds: Vec::new(),
            rng,
            auto: auto.then_some(0.0),
        };
        game.load_level();
        game
    }

    pub fn brick(&self, column: usize, row: usize) -> Option<Brick> {
        self.bricks[row][column]
    }

    pub fn take_sounds(&mut self) -> Vec<Sound> {
        mem::take(&mut self.sounds)
    }

    pub fn press(&mut self, key: u8) {
        if self.outcome.is_some() {
            return;
        }
        // Turning around forgets the rest of the old move.
        let target = match key {
            b'a' => self.target.min(self.paddle) - 4.0,
            b'd' => self.target.max(self.paddle) + 4.0,
            b' ' if self.hold > 0 => return self.launch(),
            _ => return,
        };
        self.target = target.clamp(PADDLE_MIN, PADDLE_MAX);
    }

    pub fn tick(&mut self) {
        self.ticks += 1;
        if self.outcome.is_none() {
            self.step();
        }
        self.fade_effects();
    }

    fn load_level(&mut self) {
        let (_, rows) = LEVELS[self.level];
        self.bricks = [[None; COLUMNS]; ROWS];
        for (row, symbols) in self.bricks.iter_mut().zip(rows) {
            for (brick, symbol) in row.iter_mut().zip(symbols.bytes()) {
                *brick = Material::from_symbol(symbol).map(|material| Brick {
                    material,
                    hits_left: material.strength(),
                    flash: 0,
                });
            }
        }
        self.bricks_changed = true;
        self.banner = 40;
        self.serve();
    }

    fn serve(&mut self) {
        self.hold = 40;
        self.ball = (self.paddle, 4.0);
        self.velocity = (0.0, 0.0);
        self.trail.clear();
    }

    /// Sets the ball moving away at `angle` from straight ahead.
    fn aim(&mut self, angle: f64) {
        self.velocity = (self.speed * angle.sin(), self.speed * angle.cos());
    }

    fn launch(&mut self) {
        self.speed = 0.95 + 0.1 * (self.level + 1) as f64;
        let side = if self.rng.chance(0.5) { -1.0 } else { 1.0 };
        let angle = (0.2 + self.rng.float() * 0.4) * side;
        self.aim(angle);
        self.hold = 0;
        self.banner = 0;
        self.sounds.push(Sound::Paddle);
    }

    fn brick_at(&self, x: f64, z: f64) -> Option<Place> {
        if !(BRICKS_NEAR..row_z(0) + 4.0).contains(&z) {
            return None;
        }
        let column = (x / 5.0) as usize;
        let row = ROWS - 1 - ((z - BRICKS_NEAR) / 4.0) as usize;
        self.bricks.get(row)?.get(column)?.map(|_| (column, row))
    }

    fn strike(&mut self, (column, row): Place) {
        let Some(mut brick) = self.bricks[row][column] else { return };
        self.bricks_changed = true;
        brick.flash = 3;
        if brick.material == Material::Steel {
            self.sounds.push(Sound::Steel);
        } else {
            brick.hits_left -= 1;
            if brick.hits_left > 0 {
                self.score += 5;
                self.sounds.push(Sound::Armor);
                self.burst((column, row), brick.material, 4);
            } else {
                self.burst((column, row), brick.material, 14);
                self.score += 10;
                self.shake = 2;
                self.sounds.push(Sound::Brick);
                self.bricks[row][column] = None;
                return;
            }
        }
        self.bricks[row][column] = Some(brick);
    }

    /// Debris that flies out of a brick.
    fn burst(&mut self, (column, row): Place, material: Material, count: usize) {
        for i in 0..count {
            let rng = &mut self.rng;
            let position = [
                column as f64 * 5.0 + rng.float() * 5.0,
                2.0 + rng.float() * 2.0,
                row_z(row) + rng.float() * 2.8,
            ];
            let velocity = [rng.float() * 1.6 - 0.8, 0.4 + rng.float(), rng.float() * 1.6 - 1.0];
            let life = 8 + rng.below(10) as u32;
            let tint = (i % 4 != 0).then_some(material);
            self.particles[self.next_particle] = Some(Particle { position, velocity, life, tint });
            self.next_particle = (self.next_particle + 1) % PARTICLES;
        }
    }

    fn cleared(&self) -> bool {
        self.bricks.iter().flatten().flatten().all(|brick| brick.material == Material::Steel)
    }

    fn step(&mut self) {
        if let Some(aim) = self.auto {
            let aim =
                if self.ticks.is_multiple_of(50) { self.rng.float() * 8.0 - 4.0 } else { aim };
            self.auto = Some(aim);
            self.paddle = (self.ball.0 + aim).clamp(PADDLE_MIN, PADDLE_MAX);
            self.target = self.paddle;
        }
        self.paddle += (self.target - self.paddle).clamp(-2.5, 2.5);
        if self.hold > 0 {
            self.ball.0 = self.paddle;
            self.hold -= 1;
            if self.hold == 0 {
                self.launch();
            }
            return;
        }
        self.trail.push_front(self.ball);
        self.trail.truncate(5);

        // Short moves, so that the ball never jumps through anything.
        let moves = (self.speed / 0.4) as u32 + 1;
        for _ in 0..moves {
            self.advance(f64::from(moves));
            if self.ball.1 < -1.0 {
                self.miss();
                return;
            }
            if self.cleared() {
                self.finish_level();
                return;
            }
        }
    }

    /// Moves the ball one `parts`th of a tick, bouncing off whatever is there.
    fn advance(&mut self, parts: f64) {
        let next_x = self.ball.0 + self.velocity.0 / parts;
        if !(0.6..=TABLE_WIDTH - 0.6).contains(&next_x) {
            self.velocity.0 = -self.velocity.0;
            self.sounds.push(Sound::Wall);
        } else if let Some(place) = self.brick_at(next_x, self.ball.1) {
            self.strike(place);
            self.velocity.0 = -self.velocity.0;
        } else {
            self.ball.0 = next_x;
        }

        let next_z = self.ball.1 + self.velocity.1 / parts;
        let reach = PADDLE_HALF_WIDTH + 0.8;
        if next_z > TABLE_DEPTH - 0.6 {
            self.velocity.1 = -self.velocity.1;
            self.sounds.push(Sound::Wall);
        } else if let Some(place) = self.brick_at(self.ball.0, next_z) {
            self.strike(place);
            self.velocity.1 = -self.velocity.1;
        } else if self.velocity.1 < 0.0
            && (1.5..=3.4).contains(&next_z)
            && (self.ball.0 - self.paddle).abs() <= reach
        {
            // Where it lands on the paddle decides where it goes.
            let off_center = ((self.ball.0 - self.paddle) / reach).clamp(-1.0, 1.0);
            self.aim(off_center * 1.1);
            self.glow = 4;
            self.sounds.push(Sound::Paddle);
        } else {
            self.ball.1 = next_z;
        }
    }

    fn miss(&mut self) {
        self.shake = 8;
        self.lives = self.lives.saturating_sub(1);
        if self.lives == 0 {
            self.outcome = Some(Outcome::Lost);
            self.sounds.push(Sound::Over);
        } else {
            self.sounds.push(Sound::Lose);
            self.serve();
        }
    }

    fn finish_level(&mut self) {
        if self.level + 1 == LEVELS.len() {
            self.outcome = Some(Outcome::Won);
            self.sounds.push(Sound::Win);
        } else {
            self.level += 1;
            self.sounds.push(Sound::Level);
            self.load_level();
        }
    }

    fn fade_effects(&mut self) {
        for slot in &mut self.particles {
            let Some(particle) = slot else { continue };
            for (position, velocity) in particle.position.iter_mut().zip(particle.velocity) {
                *position += velocity;
            }
            particle.velocity[1] -= 0.16;
            if particle.position[1] < 0.0 {
                particle.position[1] = 0.0;
                particle.velocity[1] = -particle.velocity[1] / 2.0;
            }
            particle.life -= 1;
            if particle.life == 0 {
                *slot = None;
            }
        }
        for brick in self.bricks.iter_mut().flatten().flatten() {
            if brick.flash > 0 {
                brick.flash -= 1;
                self.bricks_changed |= brick.flash == 0;
            }
        }
        self.shake = self.shake.saturating_sub(1);
        self.glow = self.glow.saturating_sub(1);
        self.banner = self.banner.saturating_sub(1);
    }
}
