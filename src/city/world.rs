//! Everything that moves, and the pictures taken of it.

use std::f32::consts::TAU;

use super::flock::{Bird, Flock};
use super::math::{UP, V3, v3};
use super::render::{self, Camera, Hour};
use super::scene::{self, Mesh, Rgb, Surface, Tri};
use super::traffic::{CAR_LENGTH, Lane};

pub const BIRDS: usize = 5000;
pub const FALCONS: usize = 2;
/// What the camera circles.
const CENTER: V3 = v3(110.0, 55.0, 0.0);

/// What a picture should show, and how big it should be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub size: (usize, usize),
    /// The compass direction of the camera from the city, and its height, both
    /// as angles.
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub hour: Hour,
    /// Ride along behind a falcon instead.
    pub falcon: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            size: (960, 540),
            yaw: 4.25,
            pitch: 0.3,
            distance: 560.0,
            hour: Hour::Dusk,
            falcon: false,
        }
    }
}

pub struct World {
    pub flock: Flock,
    pub lanes: Vec<Lane>,
    pub paused: bool,
}

impl World {
    pub fn new(lanes: Vec<Lane>) -> Self {
        Self { flock: Flock::new(BIRDS, FALCONS, 412), lanes, paused: false }
    }

    pub fn step(&mut self, dt: f32, threads: usize) {
        if self.paused {
            return;
        }
        self.flock.step(dt, threads);
        for lane in &mut self.lanes {
            lane.step(dt);
        }
    }

    /// A copy of what moves, to draw while the world goes on.
    pub fn snapshot(&self) -> Snapshot {
        let cars = self
            .lanes
            .iter()
            .flat_map(|lane| {
                lane.cars.iter().map(|car| {
                    let (at, heading) = lane.place(car.at);
                    (at, heading, car.paint)
                })
            })
            .collect();
        Snapshot {
            birds: self.flock.birds.clone(),
            falcons: self.flock.falcons.clone(),
            cars,
            time: self.flock.time,
        }
    }
}

pub struct Snapshot {
    birds: Vec<Bird>,
    falcons: Vec<Bird>,
    cars: Vec<(V3, V3, usize)>,
    time: f32,
}

/// A body with two beating wings.
fn bird(mesh: &mut Mesh, Bird { pos, vel }: Bird, size: f32, beat: f32, color: Rgb, s: Surface) {
    let ahead = vel.unit();
    let side = ahead.cross(UP).unit();
    let up = side.cross(ahead);
    let nose = pos + ahead * (1.3 * size);
    let tail = pos - ahead * size;
    for way in [1.0, -1.0] {
        let tip =
            pos - ahead * (0.6 * size) + side * (1.7 * size * way) + up * (beat.sin() * 0.9 * size);
        mesh.tri(nose, tip, tail, color, s);
    }
}

fn car(mesh: &mut Mesh, (at, heading, paint): (V3, V3, usize), hour: Hour) {
    const PAINT: [Rgb; 8] = [
        [214.0, 60.0, 48.0],
        [236.0, 236.0, 232.0],
        [52.0, 92.0, 190.0],
        [32.0, 32.0, 38.0],
        [180.0, 184.0, 190.0],
        [240.0, 186.0, 40.0],
        [60.0, 140.0, 90.0],
        [130.0, 60.0, 120.0],
    ];
    let long = heading * (CAR_LENGTH * 0.5);
    let wide = heading.cross(UP).unit() * 1.3;
    let tall = v3(0.0, 2.2, 0.0);
    let base = [at + long + wide, at + long - wide, at - long - wide, at - long + wide];
    for i in 0..4 {
        let (a, b) = (base[i], base[(i + 1) % 4]);
        mesh.quad([a, b, b + tall, a + tall], PAINT[paint], Surface::Flat);
    }
    mesh.quad(base.map(|p| p + tall), PAINT[paint], Surface::Flat);
    if hour != Hour::Day {
        let lights = [(1.04, [255.0, 244.0, 200.0]), (-1.04, [255.0, 48.0, 36.0])];
        for (end, color) in lights {
            let low = at + long * end + v3(0.0, 0.7, 0.0);
            let high = low + v3(0.0, 0.9, 0.0);
            mesh.quad([low + wide, low - wide, high - wide, high + wide], color, Surface::Lamp);
        }
    }
}

impl Snapshot {
    fn moving(&self, hour: Hour) -> Vec<Tri> {
        let mut mesh = Mesh::default();
        let (starling, s) = match hour {
            Hour::Night => ([112.0, 124.0, 170.0], Surface::Lamp),
            _ => ([34.0, 30.0, 42.0], Surface::Flat),
        };
        for (i, &b) in self.birds.iter().enumerate() {
            bird(&mut mesh, b, 1.1, self.time * 14.0 + i as f32 * 1.7, starling, s);
        }
        for (i, &f) in self.falcons.iter().enumerate() {
            let beat = self.time * 6.0 + i as f32;
            bird(&mut mesh, f, 4.2, beat, [224.0, 92.0, 44.0], Surface::Lamp);
        }
        for &c in &self.cars {
            car(&mut mesh, c, hour);
        }
        // The incline cars pass each other halfway.
        let climb = (self.time * 0.06).rem_euclid(2.0);
        let climb = if climb > 1.0 { 2.0 - climb } else { climb };
        for (foot, top) in scene::inclines() {
            for (t, shift) in [(climb, -3.5), (1.0 - climb, 3.5)] {
                let at = foot.mix(top, t);
                mesh.block(
                    at.x + shift,
                    at.z,
                    (5.0, 7.0),
                    (at.y, at.y + 5.0),
                    [200.0, 40.0, 36.0],
                    Surface::Windows,
                );
            }
        }
        // The fountain at the Point.
        for i in 0..420 {
            let each = i as f32;
            let age = (self.time * 0.45 + each * 0.618).fract();
            let jet = i % 3 == 0;
            let (reach, height) = if jet { (2.0, 46.0) } else { (11.0, 14.0) };
            let angle = each * 2.4;
            let drop = v3(
                6.0 + angle.cos() * age * reach,
                5.5 + 4.0 * age * (1.0 - age) * height,
                angle.sin() * age * reach,
            );
            let spray = [drop + v3(0.6, 0.0, 0.0), drop + v3(0.0, 0.9, 0.0), drop];
            mesh.tri(spray[0], spray[1], spray[2], [206.0, 230.0, 255.0], Surface::Lamp);
        }
        mesh.0
    }

    fn camera(&self, view: View) -> Camera {
        if let Some(falcon) = self.falcons.first().filter(|_| view.falcon) {
            let ahead = falcon.vel.unit();
            let mut eye = falcon.pos - ahead * 48.0 + v3(0.0, 17.0, 0.0);
            eye.y = eye.y.max(8.0);
            return Camera::look_at(eye, falcon.pos + ahead * 30.0);
        }
        let yaw = view.yaw.rem_euclid(TAU);
        let level = view.pitch.cos();
        let from = v3(yaw.sin() * level, view.pitch.sin(), yaw.cos() * level);
        Camera::look_at(CENTER + from * view.distance, CENTER)
    }

    pub fn draw(&self, fixed: &[Tri], view: View, threads: usize) -> Vec<u8> {
        let moving = self.moving(view.hour);
        let camera = self.camera(view);
        render::render(fixed, &moving, camera, view.hour, self.time, view.size, threads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_shows_the_city_and_what_moves_in_it() {
        let (fixed, lanes) = scene::build();
        let mut world = World::new(lanes);
        world.step(1.0 / 30.0, 4);
        let view = View { size: (320, 180), ..View::default() };
        let picture = world.snapshot().draw(&fixed, view, 4);
        assert_eq!(picture.len(), 320 * 180 * 4);
        let ride = View { falcon: true, ..view };
        assert!(world.snapshot().draw(&fixed, ride, 4) != picture);
        let night = View { hour: Hour::Night, ..view };
        assert!(world.snapshot().draw(&fixed, night, 4) != picture);
    }

    #[test]
    fn pausing_stops_the_clock() {
        let mut world = World::new(scene::build().1);
        world.paused = true;
        world.step(1.0, 1);
        assert_eq!(world.snapshot().time, 0.0);
    }
}
