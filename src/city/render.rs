//! A software 3D renderer. Triangles are first rasterized into a buffer that
//! records which one is seen at each pixel and how far off it is, then every
//! pixel is shaded from that. The rows of the picture are shared out between
//! threads. The rivers reflect the city: it is drawn a second time, upside down.

use std::thread;

use super::math::{UP, V3, v3};
use super::scene::{Rgb, Surface, Tri};

const NEAR: f32 = 2.0;
/// The id of a pixel where nothing but sky is seen.
const SKY: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: V3,
    right: V3,
    up: V3,
    ahead: V3,
}

impl Camera {
    pub fn look_at(eye: V3, target: V3) -> Self {
        let ahead = (target - eye).unit();
        let right = UP.cross(ahead).unit();
        Self { eye, right, up: ahead.cross(right), ahead }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hour {
    Day,
    #[default]
    Dusk,
    Night,
}

struct Light {
    sun: V3,
    sunlight: Rgb,
    ambient: Rgb,
    horizon: Rgb,
    zenith: Rgb,
    /// The share of windows with a light on.
    lit: f32,
}

impl Hour {
    fn light(self) -> Light {
        match self {
            Self::Day => Light {
                sun: v3(-0.4, 0.75, -0.5).unit(),
                sunlight: [0.78, 0.75, 0.68],
                ambient: [0.46, 0.5, 0.58],
                horizon: [188.0, 214.0, 236.0],
                zenith: [70.0, 128.0, 214.0],
                lit: 0.04,
            },
            Self::Dusk => Light {
                sun: v3(-0.93, 0.17, 0.32).unit(),
                sunlight: [1.0, 0.62, 0.34],
                ambient: [0.38, 0.34, 0.5],
                horizon: [244.0, 142.0, 96.0],
                zenith: [52.0, 56.0, 120.0],
                lit: 0.38,
            },
            Self::Night => Light {
                sun: v3(0.3, 0.55, 0.78).unit(),
                sunlight: [0.12, 0.15, 0.24],
                ambient: [0.16, 0.18, 0.3],
                horizon: [34.0, 36.0, 68.0],
                zenith: [5.0, 7.0, 20.0],
                lit: 0.55,
            },
        }
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// A number from 0 to 1 that looks random but is the same every time.
fn hash(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    (h >> 8) as f32 / (1 << 24) as f32
}

fn sky(light: &Light, hour: Hour, dir: V3) -> Rgb {
    let height = dir.y.max(0.0);
    let mut color = mix(light.horizon, light.zenith, (height * 2.6).min(1.0).powf(0.7));
    let toward = dir.dot(light.sun).max(0.0);
    if hour == Hour::Night {
        if toward > 0.9995 {
            return [232.0, 232.0, 214.0];
        }
        let cell = |v: f32| (v * 420.0) as i32;
        if dir.y > 0.02 && hash(cell(dir.x) + 977 * cell(dir.y), cell(dir.z)) > 0.9975 {
            return [200.0, 205.0, 230.0];
        }
    } else {
        let glow = toward.powi(12) * 0.55;
        color = mix(color, [255.0, 196.0, 120.0], glow);
        if toward > 0.9993 {
            color = [255.0, 236.0, 190.0];
        }
    }
    color
}

/// A triangle on the screen: x, y and one over the distance for each corner.
#[derive(Clone, Copy)]
struct Flat {
    v: [[f32; 3]; 3],
    id: u32,
    rows: (f32, f32),
}

#[derive(Clone, Copy)]
struct Pixel {
    /// One over the distance ahead, so bigger is nearer and zero is the sky.
    near: f32,
    id: u32,
}

#[derive(Clone, Copy)]
struct Lens {
    width: usize,
    height: usize,
    focal: f32,
}

impl Lens {
    fn new(width: usize, height: usize) -> Self {
        // A field of view of 50 degrees from top to bottom.
        Self { width, height, focal: height as f32 * 0.5 / 25.0_f32.to_radians().tan() }
    }

    /// The direction through a pixel, one unit ahead.
    fn ray(self, camera: &Camera, x: usize, y: usize) -> V3 {
        let across = (x as f32 + 0.5 - self.width as f32 * 0.5) / self.focal;
        let above = (self.height as f32 * 0.5 - y as f32 - 0.5) / self.focal;
        camera.ahead + camera.right * across + camera.up * above
    }

    /// Moves a triangle onto the screen, cutting off what is behind the camera.
    fn project(self, camera: &Camera, corners: [V3; 3], id: u32, out: &mut Vec<Flat>) {
        let seen = corners.map(|p| {
            let d = p - camera.eye;
            v3(d.dot(camera.right), d.dot(camera.up), d.dot(camera.ahead))
        });
        let mut cut = [V3::default(); 4];
        let mut count = 0;
        for i in 0..3 {
            let (a, b) = (seen[i], seen[(i + 1) % 3]);
            if a.z >= NEAR {
                cut[count] = a;
                count += 1;
            }
            if (a.z >= NEAR) != (b.z >= NEAR) {
                cut[count] = a.mix(b, (NEAR - a.z) / (b.z - a.z));
                count += 1;
            }
        }
        let screen = cut.map(|p| {
            let near = 1.0 / p.z.max(NEAR);
            [
                self.width as f32 * 0.5 + self.focal * p.x * near,
                self.height as f32 * 0.5 - self.focal * p.y * near,
                near,
            ]
        });
        for i in 2..count {
            let v = [screen[0], screen[i - 1], screen[i]];
            let [left, right] = [0, 1].map(|side| {
                let pick = if side == 0 { f32::min } else { f32::max };
                pick(v[0][0], pick(v[1][0], v[2][0]))
            });
            let top = v[0][1].min(v[1][1]).min(v[2][1]);
            let bottom = v[0][1].max(v[1][1]).max(v[2][1]);
            if right >= 0.0 && left < self.width as f32 && bottom >= 0.0 && top < self.height as f32
            {
                out.push(Flat { v, id, rows: (top, bottom) });
            }
        }
    }
}

/// Draws triangles into the rows of the buffer that begin at row `first`.
fn rasterize(flats: &[Flat], rows: &mut [Pixel], width: usize, first: usize) {
    let height = rows.len() / width;
    let (top, bottom) = (first as f32, (first + height) as f32);
    for flat in flats {
        if flat.rows.1 < top || flat.rows.0 >= bottom {
            continue;
        }
        let [a, b, c] = flat.v.map(|p| p.map(f64::from));
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        // Too small to cover the middle of a pixel, but a far bird or a drop of
        // water should still be seen.
        if area.abs() < 3.0 {
            let x = (a[0] + b[0] + c[0]) / 3.0;
            let y = (a[1] + b[1] + c[1]) / 3.0 - first as f64;
            if x >= 0.0 && x < width as f64 && y >= 0.0 && y < height as f64 {
                let pixel = &mut rows[y as usize * width + x as usize];
                let near = a[2] as f32;
                if near > pixel.near {
                    *pixel = Pixel { near, id: flat.id };
                }
            }
        }
        if area.abs() < 1e-9 {
            continue;
        }
        let low = |axis: usize| a[axis].min(b[axis]).min(c[axis]);
        let high = |axis: usize| a[axis].max(b[axis]).max(c[axis]);
        let from_y = (low(1) - 0.5).ceil().max(first as f64) as usize;
        let to_y = (high(1) - 0.5).floor().min((first + height) as f64 - 1.0);
        let from_x = (low(0) - 0.5).ceil().max(0.0) as usize;
        let to_x = (high(0) - 0.5).floor().min(width as f64 - 1.0);
        if to_y < from_y as f64 || to_x < from_x as f64 {
            continue;
        }
        // How much each corner counts at a point, and how that changes a step
        // to the right.
        let edge = |p: [f64; 3], q: [f64; 3], x: f64, y: f64| {
            ((q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0])) / area
        };
        let step = [-(c[1] - b[1]) / area, -(a[1] - c[1]) / area, -(b[1] - a[1]) / area];
        for y in from_y..=to_y as usize {
            let (px, py) = (from_x as f64 + 0.5, y as f64 + 0.5);
            let mut w = [edge(b, c, px, py), edge(c, a, px, py), edge(a, b, px, py)];
            let row = &mut rows[(y - first) * width..][..width];
            for pixel in &mut row[from_x..=to_x as usize] {
                if w[0] >= -1e-7 && w[1] >= -1e-7 && w[2] >= -1e-7 {
                    let near = (w[0] * a[2] + w[1] * b[2] + w[2] * c[2]) as f32;
                    if near > pixel.near {
                        *pixel = Pixel { near, id: flat.id };
                    }
                }
                w = [w[0] + step[0], w[1] + step[1], w[2] + step[2]];
            }
        }
    }
}

/// Runs `work` on bands of rows, each on its own thread. There are more bands
/// than processors, as the sky is much quicker to draw than the city.
fn in_bands<T: Send>(
    buffer: &mut [T],
    width: usize,
    threads: usize,
    work: impl Fn(usize, &mut [T]) + Sync,
) {
    let rows = (buffer.len() / width).div_ceil(threads.max(1) * 3).max(1);
    thread::scope(|scope| {
        for (n, band) in buffer.chunks_mut(rows * width).enumerate() {
            let work = &work;
            scope.spawn(move || work(n * rows, band));
        }
    });
}

struct Shot<'a> {
    fixed: &'a [Tri],
    moving: &'a [Tri],
    camera: Camera,
    hour: Hour,
    light: Light,
}

impl Shot<'_> {
    fn tri(&self, id: u32) -> &Tri {
        let id = id as usize;
        self.fixed.get(id).unwrap_or_else(|| &self.moving[id - self.fixed.len()])
    }

    fn geometry(&self, lens: Lens, mirrored: bool, threads: usize) -> Vec<Pixel> {
        let mut flats = Vec::with_capacity(self.fixed.len() + self.moving.len());
        for (id, tri) in self.fixed.iter().chain(self.moving).enumerate() {
            if mirrored && tri.surface == Surface::Water {
                continue;
            }
            let corners = if mirrored { tri.p.map(|p| v3(p.x, -p.y, p.z)) } else { tri.p };
            lens.project(&self.camera, corners, id as u32, &mut flats);
        }
        let mut buffer = vec![Pixel { near: 0.0, id: SKY }; lens.width * lens.height];
        in_bands(&mut buffer, lens.width, threads, |first, rows| {
            rasterize(&flats, rows, lens.width, first);
        });
        buffer
    }

    /// The color of a triangle at a point, seen looking along `dir`.
    fn surface(&self, id: u32, point: V3, dir: V3, distance: f32) -> Rgb {
        let tri = self.tri(id);
        let light = &self.light;
        let mut color = tri.color;
        if tri.surface != Surface::Lamp {
            let mut normal = (tri.p[1] - tri.p[0]).cross(tri.p[2] - tri.p[0]).unit();
            if normal.dot(dir) > 0.0 {
                normal = normal * -1.0;
            }
            let direct = normal.dot(light.sun).max(0.0);
            let open = 0.75 + 0.25 * normal.y;
            for (i, channel) in color.iter_mut().enumerate() {
                *channel *= light.ambient[i] * open + light.sunlight[i] * direct;
            }
            if tri.surface == Surface::Windows && normal.y.abs() < 0.5 {
                color = self.windows(color, point, UP.cross(normal).unit(), distance);
            }
        }
        let haze = 1.0 - (-(distance - 150.0).max(0.0) * 0.00045).exp();
        mix(color, light.horizon, haze)
    }

    fn windows(&self, wall: Rgb, point: V3, along: V3, distance: f32) -> Rgb {
        let (u, v) = (point.dot(along) / 3.4, point.y / 4.2);
        let (column, floor) = (u.floor(), v.floor());
        let seed = (along.x * 31.0 + along.z * 57.0) as i32;
        let glass = mix(self.light.zenith, [20.0, 24.0, 36.0], 0.55);
        let warm = [255.0, 206.0, 118.0];
        // Far off, windows are smaller than pixels, so they are blurred together.
        let blur = ((distance - 420.0) / 300.0).clamp(0.0, 1.0);
        let average = mix(mix(wall, glass, 0.3), warm, self.light.lit * 0.3);
        let inside = (0.18..0.82).contains(&(u - column)) && (0.25..0.8).contains(&(v - floor));
        let near = if !inside {
            wall
        } else if hash(column as i32 + seed, floor as i32) < self.light.lit {
            warm
        } else {
            glass
        };
        mix(near, average, blur)
    }

    /// What is seen in still water: the upside down picture, at half size.
    fn reflection(&self, lens: Lens, threads: usize) -> Vec<Rgb> {
        let hits = self.geometry(lens, true, threads);
        let mut colors = vec![[0.0; 3]; hits.len()];
        in_bands(&mut colors, lens.width, threads, |first, rows| {
            for (i, color) in rows.iter_mut().enumerate() {
                let (x, y) = (i % lens.width, first + i / lens.width);
                let ray = lens.ray(&self.camera, x, y);
                let hit = hits[y * lens.width + x];
                let back = v3(ray.x, -ray.y, ray.z);
                *color = if hit.id == SKY {
                    sky(&self.light, self.hour, back.unit())
                } else {
                    let ahead = 1.0 / hit.near;
                    let p = self.camera.eye + ray * ahead;
                    self.surface(hit.id, v3(p.x, -p.y, p.z), back, ahead * ray.len())
                };
            }
        });
        colors
    }
}

/// Draws the picture, as rows of red, green, blue and alpha bytes.
pub fn render(
    fixed: &[Tri],
    moving: &[Tri],
    camera: Camera,
    hour: Hour,
    time: f32,
    (width, height): (usize, usize),
    threads: usize,
) -> Vec<u8> {
    let shot = Shot { fixed, moving, camera, hour, light: hour.light() };
    let lens = Lens::new(width, height);
    let half = Lens::new(width.div_ceil(2), height.div_ceil(2));
    let hits = shot.geometry(lens, false, threads);
    let mirror = shot.reflection(half, threads);
    let mut picture = vec![[0_u8; 4]; width * height];
    in_bands(&mut picture, width, threads, |first, rows| {
        for (i, out) in rows.iter_mut().enumerate() {
            let (x, y) = (i % width, first + i / width);
            let ray = lens.ray(&shot.camera, x, y);
            let hit = hits[y * width + x];
            let color = if hit.id == SKY {
                sky(&shot.light, hour, ray.unit())
            } else {
                let ahead = 1.0 / hit.near;
                let point = shot.camera.eye + ray * ahead;
                let distance = ahead * ray.len();
                if shot.tri(hit.id).surface == Surface::Water {
                    // Ripples, which shift what is reflected.
                    let wave = (point.x * 0.19 + time * 1.7).sin()
                        + (point.z * 0.31 - time * 1.3 + point.x * 0.07).sin();
                    let swell = ((point.x - point.z) * 0.11 + time * 1.1).sin()
                        + (point.z * 0.23 + point.x * 0.29 + time * 2.3).sin();
                    let strength = 4.0 / (1.0 + distance * 0.004);
                    let at = |value: f32, size: usize| (value.max(0.0) as usize).min(size - 1);
                    let sx = at((x as f32 + wave * strength) * 0.5, half.width);
                    let sy = at((y as f32 + swell * strength * 1.6) * 0.5, half.height);
                    let dir = ray.unit();
                    let shine = 0.8 - (-dir.y).clamp(0.0, 1.0) * 0.5;
                    let deep = shot.surface(hit.id, point, dir, distance);
                    let mut color = mix(deep, mirror[sy * half.width + sx], shine);
                    let bounced = v3(dir.x + wave * 0.025, -dir.y, dir.z + swell * 0.025).unit();
                    let glint = bounced.dot(shot.light.sun).max(0.0).powi(220);
                    for (c, sun) in color.iter_mut().zip(shot.light.sunlight) {
                        *c += glint * sun * 230.0;
                    }
                    color
                } else {
                    shot.surface(hit.id, point, ray, distance)
                }
            };
            *out = [color[0] as u8, color[1] as u8, color[2] as u8, 255];
        }
    });
    picture.into_flattened()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(z: f32, color: Rgb) -> Tri {
        let p = [v3(-50.0, -50.0, z), v3(50.0, -50.0, z), v3(0.0, 80.0, z)];
        Tri { p, color, surface: Surface::Lamp }
    }

    fn middle(picture: &[u8], width: usize, height: usize) -> &[u8] {
        &picture[(height / 2 * width + width / 2) * 4..][..4]
    }

    #[test]
    fn the_nearer_triangle_hides_the_farther_one() {
        let camera = Camera::look_at(v3(0.0, 10.0, 0.0), v3(0.0, 10.0, 1.0));
        let tris = [wall(20.0, [200.0, 0.0, 0.0]), wall(40.0, [0.0, 200.0, 0.0])];
        for order in [[0, 1], [1, 0]] {
            let tris = order.map(|i| tris[i]);
            let picture = render(&tris, &[], camera, Hour::Day, 0.0, (64, 48), 3);
            assert_eq!(picture.len(), 64 * 48 * 4);
            assert_eq!(middle(&picture, 64, 48), [200, 0, 0, 255]);
        }
    }

    #[test]
    fn threads_do_not_change_the_picture() {
        let (tris, _) = super::super::scene::build();
        let camera = Camera::look_at(v3(-300.0, 200.0, -250.0), v3(90.0, 40.0, 0.0));
        let draw = |threads| render(&tris, &[], camera, Hour::Dusk, 2.0, (160, 90), threads);
        assert!(draw(1) == draw(5));
    }

    #[test]
    fn what_is_behind_the_camera_is_cut_off() {
        let camera = Camera::look_at(v3(0.0, 10.0, 0.0), v3(0.0, 10.0, 1.0));
        let behind = wall(-20.0, [200.0, 0.0, 0.0]);
        let picture = render(&[behind], &[], camera, Hour::Day, 0.0, (32, 32), 2);
        assert_ne!(middle(&picture, 32, 32), [200, 0, 0, 255]);
        // A floor that reaches behind the camera is still drawn in front of it.
        let floor = [v3(-99.0, 0.0, -99.0), v3(99.0, 0.0, -99.0), v3(0.0, 0.0, 99.0)];
        let floor = Tri { p: floor, color: [0.0, 0.0, 200.0], surface: Surface::Lamp };
        let down = Camera::look_at(v3(0.0, 10.0, 0.0), v3(0.0, 0.0, 10.0));
        let picture = render(&[floor], &[], down, Hour::Day, 0.0, (32, 32), 2);
        assert_eq!(middle(&picture, 32, 32), [0, 0, 200, 255]);
    }
}
