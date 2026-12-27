//! A murmuration: starlings that follow their neighbors, and falcons that hunt
//! them. Every bird is updated from the last step's positions only, so the birds
//! can be shared out between threads, and the result is the same for any number
//! of them.

use std::thread;

use super::math::{V3, v3};
use crate::rng::Rng;

pub const MAX_BIRDS: usize = 20_000;
pub const MAX_FALCONS: usize = 8;
/// How far a bird sees, and the size of a cell of the grid.
const SIGHT: f32 = 10.0;
/// A real starling keeps track of only a few neighbors.
const NEIGHBORS: usize = 12;
/// Birds looked at in one cell, so that a crowd does not cost more.
const PER_CELL: usize = 12;
const GRID: [usize; 3] = [96, 32, 96];
const ORIGIN: V3 = v3(-420.0, 0.0, -480.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bird {
    pub pos: V3,
    pub vel: V3,
}

/// The birds sorted by the cell of space they are in, to find neighbors fast.
#[derive(Default)]
struct Grid {
    /// Where each cell's birds begin in `sorted`, and one more for the end.
    starts: Vec<u32>,
    sorted: Vec<Bird>,
}

fn cell_of(pos: V3) -> [usize; 3] {
    let at = |value: f32, size: usize| ((value / SIGHT).max(0.0) as usize).min(size - 1);
    let p = pos - ORIGIN;
    [at(p.x, GRID[0]), at(p.y, GRID[1]), at(p.z, GRID[2])]
}

fn index([x, y, z]: [usize; 3]) -> usize {
    (z * GRID[1] + y) * GRID[0] + x
}

impl Grid {
    /// A counting sort of the birds by cell.
    fn fill(&mut self, birds: &[Bird]) {
        self.starts.clear();
        self.starts.resize(GRID[0] * GRID[1] * GRID[2] + 1, 0);
        for bird in birds {
            self.starts[index(cell_of(bird.pos))] += 1;
        }
        let mut total = 0;
        for start in &mut self.starts {
            total += *start;
            *start = total;
        }
        self.sorted.clear();
        self.sorted.extend_from_slice(birds);
        for bird in birds.iter().rev() {
            let start = &mut self.starts[index(cell_of(bird.pos))];
            *start -= 1;
            self.sorted[*start as usize] = *bird;
        }
    }

    fn cell(&self, at: [usize; 3]) -> &[Bird] {
        let i = index(at);
        &self.sorted[self.starts[i] as usize..self.starts[i + 1] as usize]
    }
}

pub struct Flock {
    pub birds: Vec<Bird>,
    pub falcons: Vec<Bird>,
    /// Seconds of flight so far.
    pub time: f32,
    grid: Grid,
    rng: Rng,
}

/// Where the flock is drawn to: a slow loop over the Point and downtown.
fn roost(time: f32) -> V3 {
    v3(
        70.0 + 190.0 * (time * 0.11).sin(),
        125.0 + 35.0 * (time * 0.23).sin(),
        110.0 * (time * 0.17).sin(),
    )
}

impl Flock {
    pub fn new(birds: usize, falcons: usize, seed: u64) -> Self {
        let mut flock = Self {
            birds: Vec::new(),
            falcons: Vec::new(),
            time: 0.0,
            grid: Grid::default(),
            rng: Rng::new(seed),
        };
        flock.resize(birds, falcons);
        flock
    }

    fn newcomer(&mut self, around: V3, spread: f32) -> Bird {
        let mut random = || self.rng.float() as f32 * 2.0 - 1.0;
        let pos = around + v3(random(), random() * 0.4, random()) * spread;
        let vel = v3(18.0 + random() * 4.0, random() * 3.0, random() * 8.0);
        Bird { pos, vel }
    }

    pub fn resize(&mut self, birds: usize, falcons: usize) {
        let home = roost(self.time);
        self.birds.truncate(birds.min(MAX_BIRDS));
        while self.birds.len() < birds.min(MAX_BIRDS) {
            let bird = self.newcomer(home, 70.0);
            self.birds.push(bird);
        }
        self.falcons.truncate(falcons.min(MAX_FALCONS));
        while self.falcons.len() < falcons.min(MAX_FALCONS) {
            // Falcons come in from high up.
            let mut falcon = self.newcomer(home + v3(0.0, 90.0, 0.0), 150.0);
            falcon.vel = falcon.vel * 1.5;
            self.falcons.push(falcon);
        }
    }

    pub fn center(&self) -> V3 {
        let sum = self.birds.iter().fold(V3::default(), |sum, bird| sum + bird.pos);
        sum * (1.0 / self.birds.len().max(1) as f32)
    }

    /// Bursts the flock apart.
    pub fn scatter(&mut self) {
        let center = self.center();
        for bird in &mut self.birds {
            bird.vel += (bird.pos - center).unit() * 40.0;
        }
    }

    pub fn step(&mut self, dt: f32, threads: usize) {
        self.time += dt;
        self.grid.fill(&self.birds);
        let (grid, falcons, home) = (&self.grid, &self.falcons, roost(self.time));
        let share = self.birds.len().div_ceil(threads.max(1)).max(1);
        // Each thread gets its own birds to change, and all of them read the
        // grid. The compiler checks that nothing is read while being written.
        thread::scope(|scope| {
            for (n, chunk) in self.birds.chunks_mut(share).enumerate() {
                scope.spawn(move || {
                    for (i, bird) in chunk.iter_mut().enumerate() {
                        *bird = fly(*bird, n * share + i, grid, falcons, home, dt);
                    }
                });
            }
        });
        self.hunt(dt);
    }

    /// Each falcon chases a bird for a few seconds, then picks another.
    fn hunt(&mut self, dt: f32) {
        let count = self.birds.len();
        for (n, falcon) in self.falcons.iter_mut().enumerate() {
            let target = if count == 0 {
                roost(self.time)
            } else {
                let pick = (self.time / 4.0 + n as f32 * 0.37) as usize;
                self.birds[(pick * 7919 + n * 1009) % count].pos
            };
            let pull = (target - falcon.pos).unit() * 45.0;
            falcon.vel = limit(falcon.vel + pull * dt, 30.0, 52.0);
            if falcon.pos.y < 50.0 {
                falcon.vel.y += 60.0 * dt;
            }
            falcon.pos += falcon.vel * dt;
        }
    }
}

fn limit(vel: V3, slowest: f32, fastest: f32) -> V3 {
    let speed = vel.len();
    if speed > fastest {
        vel * (fastest / speed)
    } else if speed < slowest {
        // A bird that has stopped heads east.
        let ahead = if speed > 1e-3 { vel * (1.0 / speed) } else { v3(1.0, 0.0, 0.0) };
        ahead * slowest
    } else {
        vel
    }
}

/// One bird's next position: keep apart, line up, stay together, stay near
/// home, clear the roofs and flee the falcons.
fn fly(bird: Bird, id: usize, grid: &Grid, falcons: &[Bird], home: V3, dt: f32) -> Bird {
    let Bird { pos, vel } = bird;
    let [cx, cy, cz] = cell_of(pos);
    let (mut apart, mut heading, mut middle) = (V3::default(), V3::default(), V3::default());
    let mut seen = 0;
    // The bird's own cell first, then the 26 around it, starting with a
    // different one for each bird so that no direction is favored.
    'search: for k in 0..27 {
        let near = if k == 0 { 13 } else { (id * 7 + k) % 26 };
        let near = if k > 0 && near >= 13 { near + 1 } else { near };
        let offset = [near % 3, near / 3 % 3, near / 9];
        let at = [cx + offset[0], cy + offset[1], cz + offset[2]];
        if (0..3).any(|axis| at[axis] < 1 || at[axis] > GRID[axis]) {
            continue;
        }
        let at = at.map(|c| c - 1);
        let birds = grid.cell(at);
        // Starts somewhere different for each bird, so no bird is favored.
        for k in 0..birds.len().min(PER_CELL) {
            let other = birds[(id + k) % birds.len()];
            let to = other.pos - pos;
            let distance = to.dot(to);
            if distance > 1e-6 && distance < SIGHT * SIGHT {
                if distance < 25.0 {
                    apart = apart - to * (1.0 / distance);
                }
                heading += other.vel;
                middle += to;
                seen += 1;
                if seen == NEIGHBORS {
                    break 'search;
                }
            }
        }
    }

    let mut push = apart * 65.0;
    if seen > 0 {
        let share = 1.0 / seen as f32;
        push += (heading * share - vel) * 2.2 + middle * (share * 1.6);
    }
    let homeward = home - pos;
    push += homeward.unit() * (6.0 + (homeward.len() - 60.0).max(0.0) * 0.12);
    // A swirl around home, which folds the flock into ribbons.
    push += v3(-homeward.z, 0.0, homeward.x).unit() * 7.0;
    if pos.y < 75.0 {
        push.y += (75.0 - pos.y) * 1.5;
    }
    for falcon in falcons {
        let away = pos - falcon.pos;
        let distance = away.len();
        if distance < 45.0 {
            push += away.unit() * ((45.0 - distance) * 9.0);
        }
    }

    let vel = limit(vel + push * dt, 17.0, 34.0);
    let mut pos = pos + vel * dt;
    pos.y = pos.y.max(8.0);
    Bird { pos, vel }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_do_not_change_the_flight() {
        let fly = |threads| {
            let mut flock = Flock::new(600, 2, 1);
            for _ in 0..40 {
                flock.step(1.0 / 30.0, threads);
            }
            (flock.birds, flock.falcons)
        };
        assert_eq!(fly(1), fly(7));
    }

    #[test]
    fn birds_stay_over_the_city_and_at_bird_speeds() {
        let mut flock = Flock::new(1500, 3, 2);
        for _ in 0..900 {
            flock.step(1.0 / 30.0, 4);
        }
        for bird in &flock.birds {
            assert!((bird.pos - roost(flock.time)).len() < 400.0, "{bird:?}");
            assert!(bird.pos.y >= 8.0);
            assert!((16.9..34.1).contains(&bird.vel.len()), "{bird:?}");
        }
    }

    #[test]
    fn the_flock_flees_a_falcon() {
        let mut flock = Flock::new(1, 1, 3);
        flock.birds[0] = Bird { pos: v3(0.0, 120.0, 0.0), vel: v3(20.0, 0.0, 0.0) };
        flock.falcons[0] = Bird { pos: v3(0.0, 120.0, -10.0), vel: v3(20.0, 0.0, 0.0) };
        flock.step(0.1, 1);
        assert!(flock.birds[0].vel.z > 10.0, "{:?}", flock.birds[0]);
    }

    #[test]
    fn the_grid_keeps_every_bird() {
        let flock = Flock::new(500, 0, 4);
        let mut grid = Grid::default();
        grid.fill(&flock.birds);
        let found: usize = flock.birds.iter().map(|b| grid.cell(cell_of(b.pos)).len()).sum();
        assert!(found >= 500);
        assert_eq!(grid.sorted.len(), 500);
        assert!(flock.birds.iter().all(|b| grid.cell(cell_of(b.pos)).contains(b)));
    }

    #[test]
    fn numbers_are_capped() {
        let mut flock = Flock::new(10, 1, 5);
        flock.resize(usize::MAX, usize::MAX);
        assert_eq!((flock.birds.len(), flock.falcons.len()), (MAX_BIRDS, MAX_FALCONS));
        flock.resize(0, 0);
        flock.step(0.03, 4);
    }
}
