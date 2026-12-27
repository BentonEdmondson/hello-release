//! A model of downtown Pittsburgh: the three rivers, the Golden Triangle, Mount
//! Washington, the landmarks, the bridges and the roads. Built from triangles.

use std::f32::consts::TAU;

use super::math::{UP, V3, v3};
use super::traffic::Lane;
use crate::rng::Rng;

/// How high the river banks and the bridge decks stand above the water.
const BANK: f32 = 4.0;
const DECK: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Flat,
    /// A wall with rows of windows, lit at night.
    Windows,
    Water,
    /// Shines by itself.
    Lamp,
}

#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub p: [V3; 3],
    pub color: [f32; 3],
    pub surface: Surface,
}

pub type Rgb = [f32; 3];

const GRASS: Rgb = [62.0, 92.0, 48.0];
const PAVING: Rgb = [112.0, 108.0, 100.0];
const ASPHALT: Rgb = [48.0, 48.0, 54.0];
const STONE: Rgb = [150.0, 140.0, 122.0];
/// The yellow of Pittsburgh's bridges, known as Aztec gold.
const GOLD: Rgb = [240.0, 180.0, 24.0];
const STEEL: Rgb = [96.0, 122.0, 140.0];
const LAMP: Rgb = [255.0, 214.0, 140.0];

/// How far north a river bank is, at a distance east.
type Shore = fn(f32) -> f32;

/// A list of triangles being built.
#[derive(Default)]
pub struct Mesh(pub Vec<Tri>);

impl Mesh {
    pub fn tri(&mut self, a: V3, b: V3, c: V3, color: Rgb, surface: Surface) {
        self.0.push(Tri { p: [a, b, c], color, surface });
    }

    /// Four corners, going around.
    pub fn quad(&mut self, [a, b, c, d]: [V3; 4], color: Rgb, surface: Surface) {
        self.tri(a, b, c, color, surface);
        self.tri(a, c, d, color, surface);
    }

    /// Walls standing on a convex outline, with a flat roof.
    pub fn prism(
        &mut self,
        outline: &[(f32, f32)],
        (low, high): (f32, f32),
        color: Rgb,
        s: Surface,
    ) {
        let at = |(x, z): (f32, f32), y| v3(x, y, z);
        for (i, &a) in outline.iter().enumerate() {
            let b = outline[(i + 1) % outline.len()];
            self.quad([at(a, low), at(b, low), at(b, high), at(a, high)], color, s);
        }
        let roof = color.map(|c| c * 0.75);
        for pair in outline[1..].windows(2) {
            let (a, b, c) = (at(outline[0], high), at(pair[0], high), at(pair[1], high));
            self.tri(a, b, c, roof, Surface::Flat);
        }
    }

    pub fn spire(&mut self, outline: &[(f32, f32)], (low, high): (f32, f32), color: Rgb) {
        let n = outline.len() as f32;
        let (x, z) = outline.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
        for (i, &a) in outline.iter().enumerate() {
            let b = outline[(i + 1) % outline.len()];
            self.tri(v3(a.0, low, a.1), v3(b.0, low, b.1), v3(x, high, z), color, Surface::Flat);
        }
    }

    pub fn block(
        &mut self,
        x: f32,
        z: f32,
        size: (f32, f32),
        y: (f32, f32),
        color: Rgb,
        s: Surface,
    ) {
        self.prism(&ring(x, z, size, 4, TAU / 8.0), y, color, s);
    }

    /// A square bar from one point to another.
    pub fn beam(&mut self, a: V3, b: V3, thick: f32, color: Rgb) {
        let along = (b - a).unit();
        let helper = if along.y.abs() > 0.9 { v3(1.0, 0.0, 0.0) } else { UP };
        let side = along.cross(helper).unit() * (thick * 0.5);
        let other = along.cross(side).unit() * (thick * 0.5);
        let corners = [side + other, other - side, v3(0.0, 0.0, 0.0) - side - other, side - other];
        for i in 0..4 {
            let (p, q) = (corners[i], corners[(i + 1) % 4]);
            self.quad([a + p, a + q, b + q, b + p], color, Surface::Flat);
        }
    }
}

/// The corners of a regular shape. With four sides and an eighth of a turn, a
/// rectangle of the given width and depth.
pub fn ring(x: f32, z: f32, size: (f32, f32), sides: usize, turn: f32) -> Vec<(f32, f32)> {
    let reach = if sides == 4 { std::f32::consts::SQRT_2 } else { 1.0 };
    (0..sides)
        .map(|i| {
            let angle = turn + TAU * i as f32 / sides as f32;
            (x + angle.cos() * size.0 * 0.5 * reach, z + angle.sin() * size.1 * 0.5 * reach)
        })
        .collect()
}

// The banks of the rivers, as how far north they are at each distance east. The
// Allegheny and the Monongahela meet at the Point to form the Ohio.

/// The Golden Triangle's side of the Allegheny.
fn point_north(x: f32) -> f32 {
    (x + 20.0).max(0.0) * 0.403
}

/// The Golden Triangle's side of the Monongahela.
fn point_south(x: f32) -> f32 {
    -(x + 20.0).max(0.0) * 0.361
}

fn north_shore(x: f32) -> f32 {
    if x >= -60.0 { 70.0 + (x + 60.0) * 0.421 } else { 70.0 + (-60.0 - x) * 0.25 }
}

fn south_shore(x: f32) -> f32 {
    if x >= -60.0 { -75.0 - (x + 60.0) * 0.388 } else { -75.0 + (-60.0 - x) * 0.258 }
}

/// The height of the ground this far south of the south shore.
fn mount_washington(x: f32, inland: f32) -> f32 {
    let climb = ((inland - 42.0) / 58.0).clamp(0.0, 1.0);
    let east = 1.0 - 0.65 * ((x - 250.0) / 400.0).clamp(0.0, 1.0);
    let lumps = (x * 0.023).sin() * 6.0 + (inland * 0.031 + x * 0.011).sin() * 5.0;
    BANK + climb * climb * (3.0 - 2.0 * climb) * (62.0 + lumps) * east
}

fn north_hills(x: f32, inland: f32) -> f32 {
    let climb = ((inland - 200.0) / 220.0).clamp(0.0, 1.0);
    BANK + climb * (45.0 + (x * 0.017).sin() * 20.0 + (inland * 0.02).cos() * 9.0)
}

/// Land on one side of the rivers, following its shore, with a wall at the water.
fn country(mesh: &mut Mesh, shore: Shore, away: f32, height: fn(f32, f32) -> f32) {
    const INLAND: [f32; 14] = [
        0.0, 22.0, 42.0, 56.0, 70.0, 85.0, 100.0, 140.0, 200.0, 260.0, 330.0, 420.0, 600.0, 2000.0,
    ];
    let mut xs: Vec<f32> = vec![-2500.0, -1800.0, -1200.0, -900.0];
    xs.extend((0..=55).map(|i| -720.0 + i as f32 * 30.0));
    xs.extend([-60.0, 1200.0, 1600.0, 2500.0]);
    xs.sort_by(f32::total_cmp);
    xs.dedup();
    let at = |x: f32, inland: f32| v3(x, height(x, inland), shore(x) + away * inland);
    for (i, pair) in xs.windows(2).enumerate() {
        let [a, b] = [pair[0], pair[1]];
        let wall = [v3(a, 0.0, shore(a)), v3(b, 0.0, shore(b)), at(b, 0.0), at(a, 0.0)];
        mesh.quad(wall, STONE, Surface::Flat);
        for (j, row) in INLAND.windows(2).enumerate() {
            let corners = [at(a, row[0]), at(b, row[0]), at(b, row[1]), at(a, row[1])];
            let steep = corners[3].y - corners[0].y > 2.0;
            // Patches of lighter and darker trees.
            let wooded = steep || row[0] > 120.0;
            let patch = ((i * 7 + j * 13) % 9) as f32;
            let shade = if wooded { 0.82 + patch * 0.045 } else { 0.94 + patch * 0.012 };
            let color = if wooded { GRASS } else { PAVING };
            mesh.quad(corners, color.map(|c| c * shade), Surface::Flat);
        }
    }
}

fn water_and_land(mesh: &mut Mesh) {
    let w = |x, z| v3(x, 0.0, z);
    mesh.quad(
        [w(-2500.0, -2000.0), w(2500.0, -2000.0), w(2500.0, 2000.0), w(-2500.0, 2000.0)],
        [20.0, 44.0, 52.0],
        Surface::Water,
    );
    country(mesh, south_shore, -1.0, mount_washington);
    country(mesh, north_shore, 1.0, north_hills);

    // The Golden Triangle, with Point State Park at its tip.
    let at = |x, z| v3(x, BANK, z);
    let (tip, far) = (at(-20.0, 0.0), 2500.0);
    mesh.tri(tip, at(far, point_north(far)), at(far, point_south(far)), PAVING, Surface::Flat);
    for shore in [point_north as Shore, point_south] {
        let wall = [v3(-20.0, 0.0, 0.0), v3(far, 0.0, shore(far)), at(far, shore(far)), tip];
        mesh.quad(wall, STONE, Surface::Flat);
    }
    let park = |x, z| v3(x, BANK + 0.3, z);
    mesh.tri(park(-16.0, 0.0), park(82.0, 37.0), park(82.0, -33.0), GRASS, Surface::Flat);
    mesh.prism(&ring(6.0, 0.0, (18.0, 18.0), 12, 0.0), (BANK, BANK + 1.4), STONE, Surface::Flat);
    for i in 0..26 {
        let (x, side) = (26.0 + (i / 2) as f32 * 4.4, if i % 2 == 0 { 1.0 } else { -1.0 });
        let z = side * (x + 20.0) * 0.2;
        let tree = ring(x, z, (4.0, 4.0), 6, i as f32);
        mesh.spire(&tree, (BANK, BANK + 8.0 + (i % 3) as f32), [44.0, 86.0, 42.0]);
    }
}

/// The famous towers, and roughly where they stand.
const LANDMARKS: [(f32, f32, f32); 6] = [
    (320.0, 4.0, 32.0),
    (262.0, -40.0, 24.0),
    (175.0, -20.0, 34.0),
    (130.0, 14.0, 18.0),
    (335.0, 66.0, 22.0),
    (248.0, 34.0, 20.0),
];

fn landmarks(mesh: &mut Mesh) {
    use Surface::{Flat, Lamp, Windows};
    // U.S. Steel Tower: a dark triangle with its corners cut off.
    let steel: Vec<(f32, f32)> = (0..6)
        .map(|i| {
            let third = TAU * ((i + 1) / 2) as f32 / 3.0;
            let angle = third + if i % 2 == 0 { 0.28 } else { -0.28 };
            (320.0 + angle.cos() * 27.0, 4.0 + angle.sin() * 27.0)
        })
        .collect();
    mesh.prism(&steel, (BANK, 150.0), [104.0, 62.0, 46.0], Windows);
    mesh.prism(&ring(320.0, 4.0, (20.0, 20.0), 3, 0.0), (150.0, 157.0), [80.0, 50.0, 40.0], Flat);
    // BNY Mellon Center.
    mesh.block(262.0, -40.0, (26.0, 26.0), (BANK, 124.0), [176.0, 178.0, 182.0], Windows);
    // PPG Place: black glass with a crown of spikes.
    let glass = [44.0, 58.0, 82.0];
    mesh.block(175.0, -20.0, (24.0, 24.0), (BANK, 104.0), glass, Windows);
    mesh.spire(&ring(175.0, -20.0, (14.0, 14.0), 4, TAU / 8.0), (104.0, 122.0), glass);
    for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = ring(175.0 + dx * 12.0, -20.0 + dz * 12.0, (7.0, 7.0), 4, TAU / 8.0);
        mesh.prism(&corner, (BANK, 108.0), glass, Windows);
        mesh.spire(&corner, (108.0, 124.0), glass);
        let low = ring(175.0 + dx * 24.0, -20.0 + dz * 18.0, (11.0, 11.0), 4, TAU / 8.0);
        mesh.prism(&low, (BANK, 34.0), glass, Windows);
        mesh.spire(&low, (34.0, 46.0), glass);
    }
    // Fifth Avenue Place, with its spike.
    let red = [168.0, 108.0, 92.0];
    mesh.block(130.0, 14.0, (22.0, 22.0), (BANK, 84.0), red, Windows);
    mesh.spire(&ring(130.0, 14.0, (22.0, 22.0), 4, TAU / 8.0), (84.0, 104.0), red);
    mesh.beam(v3(130.0, 98.0, 14.0), v3(130.0, 134.0, 14.0), 1.2, [210.0, 214.0, 220.0]);
    // Gulf Tower: a stepped pyramid with the weather beacon on top.
    let sand = [186.0, 164.0, 126.0];
    mesh.block(335.0, 66.0, (24.0, 24.0), (BANK, 88.0), sand, Windows);
    for (i, size) in [18.0, 13.0, 8.0].into_iter().enumerate() {
        let low = 88.0 + i as f32 * 7.0;
        mesh.block(335.0, 66.0, (size, size), (low, low + 7.0), sand, Flat);
    }
    mesh.spire(&ring(335.0, 66.0, (8.0, 8.0), 4, TAU / 8.0), (109.0, 118.0), [255.0, 90.0, 60.0]);
    mesh.block(335.0, 66.0, (3.0, 3.0), (109.0, 113.0), [90.0, 180.0, 255.0], Lamp);
    // One Oxford Centre.
    let oxford = ring(248.0, 34.0, (30.0, 30.0), 8, TAU / 16.0);
    mesh.prism(&oxford, (BANK, 112.0), [146.0, 160.0, 170.0], Windows);
    // The Cathedral of Learning, out east in Oakland.
    for (size, low, high) in [(46.0, BANK, 50.0), (30.0, 50.0, 95.0), (20.0, 95.0, 132.0)] {
        mesh.block(760.0, 40.0, (size, size), (low, high), [190.0, 176.0, 148.0], Windows);
    }
    mesh.spire(&ring(760.0, 40.0, (20.0, 20.0), 4, TAU / 8.0), (132.0, 158.0), STONE);
}

fn downtown(mesh: &mut Mesh, rng: &mut Rng) {
    const PAINT: [Rgb; 6] = [
        [172.0, 150.0, 128.0],
        [128.0, 132.0, 142.0],
        [150.0, 96.0, 76.0],
        [196.0, 188.0, 170.0],
        [86.0, 110.0, 132.0],
        [116.0, 100.0, 92.0],
    ];
    let mut x = 96.0;
    while x < 720.0 {
        let mut z = point_south(x) + 30.0;
        while z < point_north(x) - 26.0 {
            let crowded = LANDMARKS.iter().any(|&(lx, lz, r)| (lx - x).hypot(lz - z) < r + 12.0);
            // Leaves room for the bridge ramps.
            let ramp = [140.0, 210.0, 200.0, 360.0].iter().any(|b: &f32| (b - x).abs() < 13.0);
            if !crowded && !ramp {
                let core = (1.0 - (x - 260.0).abs() / 240.0).max(0.0);
                let height = 12.0 + rng.float() as f32 * (22.0 + core * 52.0);
                let size = (14.0 + rng.float() as f32 * 10.0, 14.0 + rng.float() as f32 * 10.0);
                let paint = PAINT[rng.below(PAINT.len())];
                mesh.block(x, z, size, (BANK, BANK + height), paint, Surface::Windows);
                if rng.chance(0.5) {
                    let top = BANK + height;
                    mesh.block(x, z, (6.0, 6.0), (top, top + 4.0), PAVING, Surface::Flat);
                }
            }
            z += 29.0;
        }
        x += 29.0;
    }
}

/// Low buildings in the Strip District, east of downtown.
fn strip_district(mesh: &mut Mesh, rng: &mut Rng) {
    for _ in 0..260 {
        let x = 740.0 + rng.float() as f32 * 600.0;
        let (south, north) = (point_south(x) + 30.0, point_north(x) - 30.0);
        let z = south + rng.float() as f32 * (north - south);
        // Not on top of the Cathedral of Learning.
        if (x - 760.0).hypot(z - 40.0) < 45.0 {
            continue;
        }
        let tall = 6.0 + rng.float() as f32 * 14.0;
        let brick = [130.0 + rng.float() as f32 * 50.0, 98.0, 84.0];
        mesh.block(x, z, (18.0, 14.0), (BANK, BANK + tall), brick, Surface::Windows);
    }
}

/// Small houses with pitched roofs.
fn neighborhoods(mesh: &mut Mesh, rng: &mut Rng) {
    const ROOFS: [Rgb; 4] =
        [[150.0, 66.0, 52.0], [74.0, 76.0, 90.0], [112.0, 82.0, 62.0], [70.0, 106.0, 98.0]];
    type Spot = (Shore, f32, fn(f32, f32) -> f32, (f32, f32), usize);
    // The last number is how many houses there are.
    let spots: [Spot; 4] = [
        (south_shore, -1.0, mount_washington, (18.0, 40.0), 150),
        (south_shore, -1.0, mount_washington, (102.0, 250.0), 230),
        (north_shore, 1.0, north_hills, (105.0, 330.0), 300),
        (north_shore, 1.0, north_hills, (28.0, 62.0), 90),
    ];
    for (shore, away, height, (near, far), count) in spots {
        for _ in 0..count {
            let x = -450.0 + rng.float() as f32 * 1100.0;
            let inland = near + rng.float() as f32 * (far - near);
            let z = shore(x) + away * inland;
            // Leaves room for the stadiums.
            let stadium = [(175.0, 222.0), (-120.0, 140.0)];
            if stadium.iter().any(|&(sx, sz): &(f32, f32)| (sx - x).hypot(sz - z) < 62.0) {
                continue;
            }
            let y = height(x, inland) - 1.0;
            let tall = 5.0 + rng.float() as f32 * 7.0;
            let size = (7.0 + rng.float() as f32 * 5.0, 7.0 + rng.float() as f32 * 5.0);
            let wall = [150.0 + rng.float() as f32 * 60.0, 130.0, 112.0];
            mesh.block(x, z, size, (y, y + tall), wall, Surface::Windows);
            let roof = ring(x, z, size, 4, TAU / 8.0);
            mesh.spire(&roof, (y + tall, y + tall + 4.0), ROOFS[rng.below(ROOFS.len())]);
        }
    }
}

fn stadiums(mesh: &mut Mesh) {
    // PNC Park and Acrisure Stadium: stands around a field.
    type Park = (f32, f32, (f32, f32), usize, Rgb);
    let parks: [Park; 2] = [
        (175.0, 222.0, (84.0, 76.0), 10, [46.0, 92.0, 70.0]),
        (-120.0, 140.0, (100.0, 72.0), 14, [232.0, 176.0, 30.0]),
    ];
    for (x, z, size, sides, seats) in parks {
        let outer = ring(x, z, size, sides, 0.0);
        let inner = ring(x, z, (size.0 * 0.6, size.1 * 0.6), sides, 0.0);
        let at = |(x, z): (f32, f32), y| v3(x, y, z);
        for i in 0..sides {
            // The side facing the river and downtown is left low, for the view.
            let low = outer[i].1 < z - size.1 * 0.25;
            let top = if low { BANK + 9.0 } else { BANK + 24.0 };
            let (a, b, c, d) = (outer[i], outer[(i + 1) % sides], inner[(i + 1) % sides], inner[i]);
            let wall = [at(a, BANK), at(b, BANK), at(b, top), at(a, top)];
            mesh.quad(wall, STONE, Surface::Windows);
            let stand = [at(a, top), at(b, top), at(c, BANK + 2.0), at(d, BANK + 2.0)];
            mesh.quad(stand, seats, Surface::Flat);
            let turf = [at(d, BANK + 1.0), at(c, BANK + 1.0), at((x, z), BANK + 1.0)];
            mesh.tri(turf[0], turf[1], turf[2], [64.0, 128.0, 52.0], Surface::Flat);
        }
        for i in [1, sides / 2 - 1, sides / 2 + 1, sides - 1] {
            let (px, pz) = outer[i];
            mesh.beam(v3(px, BANK, pz), v3(px, 52.0, pz), 1.2, STEEL);
            mesh.block(px, pz, (7.0, 3.0), (52.0, 56.0), [255.0, 250.0, 224.0], Surface::Lamp);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Suspension,
    Arch,
    Truss,
}

/// A bridge from the Golden Triangle at `x`, straight across to the far shore.
/// Returns its two ends, the near one first.
fn span(x: f32, north: bool) -> (V3, V3) {
    let (near, out, far): (_, _, Shore) = if north {
        (point_north(x), v3(-0.374, 0.0, 0.928), north_shore)
    } else {
        (point_south(x), v3(-0.34, 0.0, -0.94), south_shore)
    };
    let start = v3(x, BANK, near);
    // Walks out over the water until it reaches land.
    let mut end = start;
    for _ in 0..400 {
        let beyond = if north { end.z >= far(end.x) } else { end.z <= far(end.x) };
        if beyond {
            break;
        }
        end += out;
    }
    (start, end)
}

fn bridge(mesh: &mut Mesh, (a, b): (V3, V3), style: Style) {
    let along = (b - a).unit();
    let side = along.cross(UP).unit() * 7.0;
    let deck = |t: f32| v3(a.x, DECK, a.z).mix(v3(b.x, DECK, b.z), t);
    let paint = if style == Style::Truss { STEEL } else { GOLD };
    let road = [deck(0.0) + side, deck(1.0) + side, deck(1.0) - side, deck(0.0) - side];
    mesh.quad(road, ASPHALT, Surface::Flat);
    // Ramps up from each bank.
    for (end, top, out) in [(a, deck(0.0), along * -26.0), (b, deck(1.0), along * 26.0)] {
        let foot = end + out;
        mesh.quad([foot + side, top + side, top - side, foot - side], ASPHALT, Surface::Flat);
    }
    for s in [side, side * -1.0] {
        mesh.beam(deck(0.0) + s, deck(1.0) + s, 2.0, paint);
        for t in [0.12, 0.36, 0.64, 0.88] {
            let lamp = deck(t) + s;
            mesh.block(lamp.x, lamp.z, (1.4, 1.4), (DECK + 4.0, DECK + 5.4), LAMP, Surface::Lamp);
            mesh.beam(lamp, lamp + v3(0.0, 4.0, 0.0), 0.5, STEEL);
        }
        // The curve above the deck, and the rods between the two.
        let height = |t: f32| match style {
            Style::Suspension if t < 0.28 => 24.0 * (t / 0.28),
            Style::Suspension if t > 0.72 => 24.0 * ((1.0 - t) / 0.28),
            Style::Suspension => 3.0 + 21.0 * ((t - 0.5) / 0.22).powi(2),
            Style::Arch => 30.0 * 4.0 * t * (1.0 - t),
            Style::Truss => 20.0 * (t * std::f32::consts::TAU / 2.0 * 2.0).sin().abs(),
        };
        const PARTS: usize = 24;
        for i in 0..PARTS {
            let [t, u] = [i, i + 1].map(|i| i as f32 / PARTS as f32);
            let [p, q] = [t, u].map(|t| deck(t) + s + v3(0.0, height(t), 0.0));
            mesh.beam(p, q, 1.3, paint);
            if i % 2 == 0 && height(u) > 2.0 {
                mesh.beam(q, deck(u) + s, 0.45, paint);
            }
        }
        if style == Style::Suspension {
            for t in [0.28, 0.72] {
                let foot = deck(t) + s;
                mesh.beam(v3(foot.x, 0.0, foot.z), foot + v3(0.0, 26.0, 0.0), 2.4, paint);
            }
        }
    }
    for t in [0.28, 0.72] {
        let pier = deck(t);
        mesh.block(pier.x, pier.z, (8.0, 8.0), (0.0, DECK - 0.5), STONE, Surface::Flat);
    }
}

/// A flat strip of road along a line of points.
fn paving(mesh: &mut Mesh, points: &[V3]) {
    for pair in points.windows(2) {
        let side = (pair[1] - pair[0]).cross(UP).unit() * 3.0;
        let lift = v3(0.0, -0.2, 0.0);
        let [a, b] = [pair[0] + lift, pair[1] + lift];
        mesh.quad([a + side, b + side, b - side, a - side], ASPHALT, Surface::Flat);
    }
}

/// Adds a lane each way along a road.
fn two_way(lanes: &mut Vec<Lane>, road: &[V3], slow: Option<(f32, f32)>, rng: &mut Rng) {
    for way in [1.0, -1.0] {
        let mut points: Vec<V3> = (0..road.len())
            .map(|i| {
                let (from, to) = (road[i.saturating_sub(1)], road[(i + 1).min(road.len() - 1)]);
                road[i] + (to - from).cross(UP).unit() * (3.4 * way)
            })
            .collect();
        if way < 0.0 {
            points.reverse();
        }
        // Traffic slows on the way into the tunnel, not on the way out.
        let slow = slow.filter(|_| way > 0.0);
        lanes.push(Lane::new(points, 24.0, slow, rng));
    }
}

fn bridges_and_roads(mesh: &mut Mesh, lanes: &mut Vec<Lane>, rng: &mut Rng) {
    let crossings = [
        (24.0, true, Style::Arch),        // Fort Duquesne
        (90.0, true, Style::Suspension),  // Roberto Clemente
        (140.0, true, Style::Suspension), // Andy Warhol
        (210.0, true, Style::Suspension), // Rachel Carson
        (34.0, false, Style::Arch),       // Fort Pitt
        (200.0, false, Style::Truss),     // Smithfield Street
        (360.0, false, Style::Arch),      // Liberty
    ];
    let lift = v3(0.0, 0.5, 0.0);
    for (x, north, style) in crossings {
        let (a, b) = span(x, north);
        bridge(mesh, (a, b), style);
        let along = (b - a).unit();
        let up = v3(0.0, DECK - BANK, 0.0);
        let tunnel = !north && x < 100.0;
        let inland = if tunnel { 44.0 } else { 90.0 };
        let road = [a - along * 26.0, a + up, b + up, b + along * 26.0, b + along * inland]
            .map(|p| p + lift);
        let slow = tunnel.then(|| {
            let length: f32 = road.windows(2).map(|p| (p[1] - p[0]).len()).sum();
            (length - 70.0, length - 8.0)
        });
        paving(mesh, &road[3..]);
        two_way(lanes, &road, slow, rng);
        if tunnel {
            // The mouth of the Fort Pitt Tunnel, in the side of the hill.
            let mouth = b + along * (inland + 2.0);
            mesh.block(mouth.x, mouth.z, (22.0, 8.0), (BANK, BANK + 15.0), STONE, Surface::Flat);
            mesh.block(
                mouth.x,
                mouth.z + 4.0,
                (13.0, 1.0),
                (BANK, BANK + 9.0),
                LAMP,
                Surface::Lamp,
            );
        }
    }
    let riversides: [(Shore, f32); 4] =
        [(point_north, -13.0), (point_south, 13.0), (north_shore, 16.0), (south_shore, -13.0)];
    for (shore, inset) in riversides {
        let road: Vec<V3> =
            [70.0, 250.0, 450.0, 700.0].map(|x| v3(x, BANK, shore(x) + inset) + lift).to_vec();
        paving(mesh, &road);
        two_way(lanes, &road, None, rng);
    }
}

/// The two inclines up Mount Washington, as the foot and top of each track.
pub fn inclines() -> [(V3, V3); 2] {
    [-70.0, 150.0].map(|x: f32| {
        let at = |inland| v3(x, mount_washington(x, inland) + 2.0, south_shore(x) - inland);
        (at(40.0), at(104.0))
    })
}

/// Everything that stays put, and the lanes that the cars drive along.
pub fn build() -> (Vec<Tri>, Vec<Lane>) {
    let mut mesh = Mesh::default();
    let mut lanes = Vec::new();
    let mut rng = Rng::new(1758); // the year the city was named
    water_and_land(&mut mesh);
    landmarks(&mut mesh);
    downtown(&mut mesh, &mut rng);
    strip_district(&mut mesh, &mut rng);
    neighborhoods(&mut mesh, &mut rng);
    stadiums(&mut mesh);
    bridges_and_roads(&mut mesh, &mut lanes, &mut rng);
    for (foot, top) in inclines() {
        mesh.beam(foot, top, 3.0, [110.0, 60.0, 50.0]);
        mesh.block(top.x, top.z, (12.0, 9.0), (top.y - 2.0, top.y + 8.0), GOLD, Surface::Windows);
    }
    (mesh.0, lanes)
}
