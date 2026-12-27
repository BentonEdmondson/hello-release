//! Cars on the bridges and river roads, driven by the Intelligent Driver Model:
//! each speeds up on an open road and brakes for the car in front, so queues
//! and stop-and-go waves form by themselves.

use super::math::V3;
use crate::rng::Rng;

pub const CAR_LENGTH: f32 = 5.0;

#[derive(Clone, Copy, Debug)]
pub struct Car {
    /// Distance along the road.
    pub at: f32,
    pub speed: f32,
    /// The speed this driver likes.
    wish: f32,
    pub paint: usize,
}

/// One lane, as a line of points. Cars leaving the end come back at the start.
pub struct Lane {
    points: Vec<V3>,
    pub length: f32,
    /// A stretch where drivers slow down, as they do at a tunnel.
    slow: Option<(f32, f32)>,
    /// In the order they drive: the car after `i` is in front of it.
    pub cars: Vec<Car>,
}

impl Lane {
    pub fn new(points: Vec<V3>, spacing: f32, slow: Option<(f32, f32)>, rng: &mut Rng) -> Self {
        let length: f32 = points.windows(2).map(|p| (p[1] - p[0]).len()).sum();
        let count = (length / spacing) as usize;
        let cars = (0..count)
            .map(|i| {
                let wish = 16.0 + rng.float() as f32 * 10.0;
                let at = (i as f32 + rng.float() as f32 * 0.5) * (length / count as f32);
                Car { at, speed: wish * 0.6, wish, paint: rng.below(8) }
            })
            .collect();
        Self { points, length, slow, cars }
    }

    /// The place and heading at a distance along the lane.
    pub fn place(&self, mut at: f32) -> (V3, V3) {
        for pair in self.points.windows(2) {
            let step = pair[1] - pair[0];
            let length = step.len();
            if at <= length {
                return (pair[0] + step * (at / length.max(1e-6)), step.unit());
            }
            at -= length;
        }
        let end = self.points[self.points.len() - 1];
        (end, (end - self.points[self.points.len() - 2]).unit())
    }

    pub fn step(&mut self, dt: f32) {
        const ACCELERATE: f32 = 6.0;
        const BRAKE: f32 = 8.0;
        const JAM_GAP: f32 = 2.0;
        const HEADWAY: f32 = 1.2;
        let count = self.cars.len();
        // Where everyone was, so that the order of updates does not matter.
        let before = self.cars.clone();
        for (i, car) in self.cars.iter_mut().enumerate() {
            let ahead = before[(i + 1) % count];
            let gap = if count == 1 {
                self.length
            } else {
                (ahead.at - car.at).rem_euclid(self.length) - CAR_LENGTH
            };
            let slowed = self.slow.is_some_and(|(from, to)| (from..to).contains(&car.at));
            let wish = if slowed { car.wish * 0.25 } else { car.wish };
            let closing = car.speed - ahead.speed;
            let wanted = JAM_GAP
                + (car.speed * HEADWAY + car.speed * closing / (2.0 * (ACCELERATE * BRAKE).sqrt()))
                    .max(0.0);
            let change =
                ACCELERATE * (1.0 - (car.speed / wish).powi(4) - (wanted / gap.max(0.5)).powi(2));
            car.speed = (car.speed + change.max(-30.0) * dt).max(0.0);
            // Never through the car in front, however long the step.
            car.at = (car.at + (car.speed * dt).min(gap.max(0.0))).rem_euclid(self.length);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::math::v3;
    use super::*;

    #[test]
    fn cars_keep_their_distance_and_queue_where_it_is_slow() {
        let road = vec![v3(0.0, 0.0, 0.0), v3(600.0, 0.0, 0.0)];
        let mut lane = Lane::new(road, 20.0, Some((300.0, 380.0)), &mut Rng::new(1));
        let mut slowest = f32::MAX;
        for _ in 0..3000 {
            lane.step(1.0 / 30.0);
            for (i, car) in lane.cars.iter().enumerate() {
                let ahead = lane.cars[(i + 1) % lane.cars.len()];
                assert!((ahead.at - car.at).rem_euclid(lane.length) >= CAR_LENGTH - 0.1);
                slowest = slowest.min(car.speed);
            }
        }
        assert!(slowest < 6.0, "{slowest}");
    }

    #[test]
    fn places_follow_the_road_around_corners() {
        let road = vec![v3(0.0, 0.0, 0.0), v3(10.0, 0.0, 0.0), v3(10.0, 0.0, 10.0)];
        let lane = Lane::new(road, 100.0, None, &mut Rng::new(1));
        assert_eq!(lane.place(15.0), (v3(10.0, 0.0, 5.0), v3(0.0, 0.0, 1.0)));
        assert_eq!(lane.place(99.0).0, v3(10.0, 0.0, 10.0));
    }
}
