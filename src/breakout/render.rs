//! The picture: the table in perspective, two pixels to a character cell, of
//! which only the cells that changed are sent.

use super::game::{
    COLUMNS, Game, LEVELS, Material, Outcome, PADDLE_HALF_WIDTH, ROWS, TABLE_DEPTH, TABLE_WIDTH,
    row_z,
};
use crate::term;

/// A pixel: one of the 256 terminal colors, and what to show without color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shade {
    code: u8,
    glyph: char,
}

/// From levels 0 to 5 of red, green and blue.
const fn rgb(r: u8, g: u8, b: u8, glyph: char) -> Shade {
    Shade { code: 16 + 36 * r + 6 * g + b, glyph }
}

const fn gray(level: u8, glyph: char) -> Shade {
    Shade { code: 232 + level, glyph }
}

/// The colors of the three faces of a block that can be seen.
#[derive(Clone, Copy)]
struct Faces {
    top: Shade,
    front: Shade,
    side: Shade,
}

const fn faces(top: Shade, front: Shade, side: Shade) -> Faces {
    Faces { top, front, side }
}

const WHITE: Shade = rgb(5, 5, 5, 'O');
const BALL_MID: Shade = rgb(4, 4, 5, 'O');
const BALL_DARK: Shade = rgb(2, 2, 4, 'O');
const TRAIL: [Shade; 5] =
    [rgb(3, 4, 5, 'o'), rgb(1, 3, 5, '.'), rgb(1, 2, 4, '.'), rgb(0, 1, 3, '.'), rgb(0, 0, 2, '.')];
const SHADOW: Shade = gray(0, ' ');
const CRACK: Shade = gray(3, ' ');
const STAR: Shade = gray(20, '.');
const FLOOR: [Shade; 3] = [gray(1, ' '), gray(2, ' '), gray(3, ' ')];
const GRID: [Shade; 2] = [rgb(1, 0, 2, ' '), rgb(2, 0, 3, ' ')];
const SKY: [Shade; 5] =
    [gray(0, ' '), rgb(0, 0, 1, ' '), rgb(1, 0, 1, ' '), rgb(2, 0, 2, ' '), rgb(3, 0, 2, ' ')];
const WALL: Faces = faces(rgb(1, 4, 5, '|'), rgb(0, 2, 3, '|'), rgb(0, 1, 2, '|'));
const PADDLE: Faces = faces(rgb(3, 5, 5, '='), rgb(0, 4, 5, '='), rgb(0, 2, 3, '='));
/// The paddle just after the ball hits it.
const HOT_PADDLE: Faces = faces(WHITE, rgb(3, 5, 5, '='), rgb(1, 4, 5, '='));

const fn brick_faces(material: Material) -> Faces {
    match material {
        Material::Red => faces(rgb(5, 2, 2, '#'), rgb(4, 0, 0, '%'), rgb(2, 0, 0, ':')),
        Material::Orange => faces(rgb(5, 4, 1, '#'), rgb(5, 2, 0, '%'), rgb(3, 1, 0, ':')),
        Material::Yellow => faces(rgb(5, 5, 2, '#'), rgb(4, 4, 0, '%'), rgb(2, 2, 0, ':')),
        Material::Green => faces(rgb(2, 5, 2, '#'), rgb(0, 4, 0, '%'), rgb(0, 2, 0, ':')),
        Material::Blue => faces(rgb(2, 4, 5, '#'), rgb(0, 2, 5, '%'), rgb(0, 1, 3, ':')),
        Material::Magenta => faces(rgb(5, 2, 5, '#'), rgb(4, 0, 4, '%'), rgb(2, 0, 2, ':')),
        Material::Armor => faces(gray(22, '#'), gray(17, '%'), gray(11, ':')),
        Material::Gold => faces(rgb(5, 5, 3, '#'), rgb(4, 3, 0, '%'), rgb(2, 1, 0, ':')),
        Material::Steel => faces(gray(13, 'X'), gray(8, 'X'), gray(5, 'x')),
    }
}

/// Where things in the world land in the picture.
#[derive(Clone, Copy)]
struct Camera {
    width: f64,
    focal: f64,
    horizon: f64,
    height: f64,
}

impl Camera {
    const DISTANCE: f64 = 50.0;

    fn new(width: usize, height: usize) -> Self {
        let near = 0.9 * width as f64 / TABLE_WIDTH;
        let focal = near * Self::DISTANCE;
        let near_row = height as f64 - 2.0;
        let far_row = height as f64 * 0.12;
        let camera_height = (near_row - far_row) / (near - focal / (TABLE_DEPTH + Self::DISTANCE));
        Self {
            width: width as f64,
            focal,
            horizon: near_row - camera_height * near,
            height: camera_height,
        }
    }

    fn scale(&self, z: f64) -> f64 {
        self.focal / (z + Self::DISTANCE)
    }

    fn x(&self, x: f64, z: f64) -> f64 {
        self.width / 2.0 + (x - TABLE_WIDTH / 2.0) * self.scale(z)
    }

    fn y(&self, y: f64, z: f64) -> f64 {
        self.horizon + (self.height - y) * self.scale(z)
    }
}

/// A block standing on the table.
struct Block {
    x: (f64, f64),
    z: (f64, f64),
    height: f64,
}

#[derive(Clone)]
struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<Shade>,
}

impl Canvas {
    fn new(width: usize, height: usize) -> Self {
        Self { width, height, pixels: vec![SKY[0]; width * height] }
    }

    fn dot(&mut self, x: i32, y: i32, shade: Shade) {
        let (x, y) = (x as usize, y as usize); // negatives wrap to out of range
        if x < self.width && y < self.height {
            self.pixels[y * self.width + x] = shade;
        }
    }

    fn point(&mut self, camera: Camera, [x, y, z]: [f64; 3], shade: Shade) {
        self.dot(camera.x(x, z) as i32, camera.y(y, z) as i32, shade);
    }

    /// A quad with level top and bottom edges, each given as its left and right.
    fn flat(&mut self, y: (f64, f64), top: (f64, f64), bottom: (f64, f64), shade: Shade) {
        let mut row = (y.0 + 0.5) as i32;
        while f64::from(row) + 0.5 < y.1 {
            let along = (f64::from(row) + 0.5 - y.0) / (y.1 - y.0);
            let left = top.0 + (bottom.0 - top.0) * along;
            let right = top.1 + (bottom.1 - top.1) * along;
            let mut column = (left + 0.5) as i32;
            while f64::from(column) + 0.5 < right {
                self.dot(column, row, shade);
                column += 1;
            }
            row += 1;
        }
    }

    /// A quad with upright left and right edges, each given as its top and bottom.
    fn upright(&mut self, x: (f64, f64), left: (f64, f64), right: (f64, f64), shade: Shade) {
        let mut column = (x.0 + 0.5) as i32;
        while f64::from(column) + 0.5 < x.1 {
            let along = (f64::from(column) + 0.5 - x.0) / (x.1 - x.0);
            let top = left.0 + (right.0 - left.0) * along;
            let bottom = left.1 + (right.1 - left.1) * along;
            let mut row = (top + 0.5) as i32;
            while f64::from(row) + 0.5 < bottom {
                self.dot(column, row, shade);
                row += 1;
            }
            column += 1;
        }
    }

    /// The camera sees a block's top, front and inner side.
    fn block(&mut self, camera: Camera, block: &Block, faces: Faces) {
        let &Block { x: (x0, x1), z: (z0, z1), height } = block;
        let edge = |x, z| (camera.y(height, z), camera.y(0.0, z), camera.x(x, z));
        if x1 < TABLE_WIDTH / 2.0 {
            let (near, far) = (edge(x1, z0), edge(x1, z1));
            self.upright((near.2, far.2), (near.0, near.1), (far.0, far.1), faces.side);
        }
        if x0 > TABLE_WIDTH / 2.0 {
            let (near, far) = (edge(x0, z0), edge(x0, z1));
            self.upright((far.2, near.2), (far.0, far.1), (near.0, near.1), faces.side);
        }
        let (left, right, top) = (camera.x(x0, z0), camera.x(x1, z0), camera.y(height, z0));
        self.flat(
            (camera.y(height, z1), top),
            (camera.x(x0, z1), camera.x(x1, z1)),
            (left, right),
            faces.top,
        );
        self.flat((top, camera.y(0.0, z0)), (left, right), (left, right), faces.front);
    }

    fn brick(&mut self, camera: Camera, game: &Game, column: usize, row: usize) {
        let Some(brick) = game.brick(column, row) else { return };
        let x = column as f64 * 5.0 + 0.4;
        let z = row_z(row);
        let mut colors = brick_faces(brick.material);
        let side = colors.side;
        if brick.flash > 0 {
            (colors.top, colors.front) = (WHITE, colors.top);
        }
        let block = Block { x: (x, x + 4.2), z: (z, z + 2.8), height: 2.0 };
        self.block(camera, &block, colors);

        // A dark edge keeps neighbors apart.
        let left = camera.x(x, z);
        let top = camera.y(2.0, z);
        let edge = (left, left + 1.0);
        self.flat((top, camera.y(0.0, z)), edge, edge, CRACK);
        let far = camera.x(x, z + 2.8);
        self.flat((camera.y(2.0, z + 2.8), top), (far, far + 1.0), edge, side);

        // Damaged armor shows cracks.
        if brick.material != Material::Steel && brick.hits_left < brick.material.strength() {
            self.point(camera, [x + 1.4, 1.6, z], CRACK);
            self.point(camera, [x + 2.2, 0.8, z], CRACK);
            if brick.hits_left < 2 {
                self.point(camera, [x + 3.2, 1.6, z], CRACK);
            }
        }
    }

    /// A lit sphere.
    fn ball(&mut self, camera: Camera, (x, z): (f64, f64)) {
        let radius = 1.2 * camera.scale(z);
        let (cx, cy) = (camera.x(x, z), camera.y(1.4, z));
        for row in (cy - radius) as i32..=(cy + radius).floor() as i32 {
            for column in (cx - radius) as i32..=(cx + radius).floor() as i32 {
                let dx = (f64::from(column) + 0.5 - cx) / radius;
                let dy = (f64::from(row) + 0.5 - cy) / radius;
                if dx * dx + dy * dy <= 1.0 {
                    let shade = match dx + dy {
                        light if light > 0.6 => BALL_DARK,
                        light if light > -0.4 => BALL_MID,
                        _ => WHITE,
                    };
                    self.dot(column, row, shade);
                }
            }
        }
        self.dot(cx as i32, cy as i32, WHITE);
    }
}

/// The sky and the floor, which never move.
fn backdrop(camera: Camera, width: usize, height: usize) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    let horizon = camera.y(0.0, TABLE_DEPTH);
    for j in 0..height {
        for i in 0..width {
            let mut shade = SKY[((j as f64 / horizon).clamp(0.0, 0.99) * 5.0) as usize];
            if j as f64 + 0.5 >= horizon {
                // Dark ground around the table, with neon lines running away.
                shade = if j % 6 == 0 { SKY[1] } else { SKY[0] };
                let scale = (j as f64 + 0.5 - camera.horizon) / camera.height;
                let z = camera.focal / scale - Camera::DISTANCE;
                let x = (i as f64 + 0.5 - camera.width / 2.0) / scale + TABLE_WIDTH / 2.0;
                if (0.0..=TABLE_WIDTH).contains(&x) && z >= 0.0 {
                    let line = z % 8.0 < 0.9 / scale || (x + 0.5 / scale) % 10.0 < 1.0 / scale;
                    shade = match () {
                        () if line => GRID[usize::from(z <= 20.0)],
                        () if z > 30.0 => FLOOR[0],
                        () if z > 14.0 => FLOOR[1],
                        () => FLOOR[2],
                    };
                }
            }
            canvas.pixels[j * width + i] = shade;
        }
    }
    canvas
}

/// What one character cell shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Text(char),
    /// The upper and lower pixel.
    Pixels(Shade, Shade),
}

pub struct Screen {
    camera: Camera,
    /// Character cells across and down the picture.
    width: usize,
    height: usize,
    /// Blank columns to the left of the picture.
    margin: usize,
    color: bool,
    /// For tests, whole frames without cursor movement.
    testing: bool,
    /// Stars stay put and the picture does not shake.
    calm: bool,
    backdrop: Canvas,
    /// The backdrop, walls and bricks: all that only changes when a brick does.
    scene: Option<Canvas>,
    /// What the terminal is showing.
    shown: Vec<Option<Cell>>,
}

impl Screen {
    pub fn new(rows: usize, cols: usize, color: bool, testing: bool) -> Self {
        let width = cols.min(100);
        let height = (rows - 2).min((width as f64 * 0.34) as usize);
        let camera = Camera::new(width, height * 2);
        Self {
            camera,
            width,
            height,
            margin: (cols - width) / 2,
            color,
            testing,
            calm: term::flag("HELLO_STILL"),
            backdrop: backdrop(camera, width, height * 2),
            scene: None,
            shown: vec![None; width * height],
        }
    }

    fn build_scene(&self, game: &Game) -> Canvas {
        let camera = self.camera;
        let mut canvas = self.backdrop.clone();
        let walls = [
            Block { x: (-1.6, 41.6), z: (TABLE_DEPTH, TABLE_DEPTH + 1.5), height: 3.0 },
            Block { x: (-1.6, 0.0), z: (0.0, TABLE_DEPTH), height: 2.0 },
            Block { x: (TABLE_WIDTH, 41.6), z: (0.0, TABLE_DEPTH), height: 2.0 },
        ];
        for wall in &walls {
            canvas.block(camera, wall, WALL);
        }
        // Far rows first, and in each the outside before the middle, so that
        // nearer blocks cover farther ones.
        for row in 0..ROWS {
            for column in 0..COLUMNS / 2 {
                canvas.brick(camera, game, column, row);
                canvas.brick(camera, game, COLUMNS - 1 - column, row);
            }
        }
        canvas
    }

    fn paint(&mut self, game: &Game) -> Canvas {
        if game.bricks_changed {
            self.scene = None;
        }
        let camera = self.camera;
        let mut canvas = match &self.scene {
            Some(scene) => scene.clone(),
            None => {
                let scene = self.build_scene(game);
                self.scene.insert(scene).clone()
            }
        };

        // Twinkling stars.
        if !self.calm {
            let phase = (game.ticks / 6) as usize;
            for i in 0..3 {
                let x = (phase * 37 + i * 29) % canvas.width;
                let y = (phase * 3 + i * 2) % (canvas.height / 10 + 1);
                canvas.dot(x as i32, y as i32, STAR);
            }
        }

        let (x, z) = game.ball;
        let (cx, cy, half) = (camera.x(x, z), camera.y(0.0, z), 1.1 * camera.scale(z));
        let shadow = (cx - half, cx + half);
        canvas.flat((cy - 1.0, cy + 1.0), shadow, shadow, SHADOW);
        // Oldest first.
        for (&(x, z), &shade) in game.trail.iter().zip(&TRAIL).rev() {
            canvas.point(camera, [x, 1.4, z], shade);
        }

        let paddle = Block {
            x: (game.paddle - PADDLE_HALF_WIDTH, game.paddle + PADDLE_HALF_WIDTH),
            z: (0.8, 2.8),
            height: 2.0,
        };
        let colors = if game.glow > 0 { HOT_PADDLE } else { PADDLE };
        // A ball that has passed the paddle is drawn in front of it.
        if z >= 2.0 {
            canvas.ball(camera, game.ball);
            canvas.block(camera, &paddle, colors);
        } else {
            canvas.block(camera, &paddle, colors);
            canvas.ball(camera, game.ball);
        }

        for particle in game.particles.iter().flatten() {
            let shade = particle.tint.map_or(WHITE, |material| brick_faces(material).top);
            canvas.point(camera, particle.position, shade);
        }
        canvas
    }

    /// Text laid over the middle of the picture.
    fn overlay(&self, game: &Game) -> Vec<Option<char>> {
        let middle = self.height / 2;
        let score = format!("final score {}", game.score);
        let labels = match game.outcome {
            Some(Outcome::Lost) => {
                vec![(middle - 1, "G A M E   O V E R".to_owned()), (middle + 1, score)]
            }
            Some(Outcome::Won) => {
                vec![(middle - 1, "Y O U   W I N !".to_owned()), (middle + 1, score)]
            }
            None if game.banner > 0 => vec![
                (middle, format!("LEVEL {} - {}", game.level + 1, LEVELS[game.level].0)),
                (middle + 2, "space to launch".to_owned()),
            ],
            None => Vec::new(),
        };
        let mut text = vec![None; self.width * self.height];
        for (row, label) in labels {
            let label = format!(" {label} ");
            let start = row * self.width + self.width.saturating_sub(label.len()) / 2;
            for (cell, letter) in text.iter_mut().skip(start).zip(label.chars()) {
                *cell = Some(letter);
            }
        }
        text
    }

    /// The character for a cell, and its SGR parameters.
    fn style(&self, cell: Cell) -> (char, String) {
        match cell {
            Cell::Text(letter) => (letter, "0;1;97".to_owned()),
            Cell::Pixels(upper, lower) if !self.color => {
                let glyph = if lower.glyph == ' ' { upper.glyph } else { lower.glyph };
                (glyph, String::new())
            }
            Cell::Pixels(upper, lower) if upper.code == lower.code => {
                (' ', format!("0;48;5;{}", upper.code))
            }
            Cell::Pixels(upper, lower) => {
                ('▀', format!("0;38;5;{};48;5;{}", upper.code, lower.code))
            }
        }
    }

    /// Returns what to print to bring the terminal up to date.
    pub fn draw(&mut self, game: &Game, muted: bool) -> String {
        let canvas = self.paint(game);
        let text = self.overlay(game);
        let shake: isize = match game.shake {
            0 => 0,
            _ if self.calm => 0,
            odd if odd % 2 == 1 => 1,
            _ => -1,
        };

        let mut hud = format!(
            "BREAKOUT 3D  Score: {}  Lives: {}  Level {}/{}  {}",
            game.score,
            game.lives,
            game.level + 1,
            LEVELS.len(),
            LEVELS[game.level].0,
        );
        if self.color {
            hud = format!("\x1b[0;1;35m{hud}\x1b[0m");
        }
        let mut out = if self.testing { hud + "\n" } else { format!("\x1b[H{hud}\x1b[K") };

        for row in 0..self.height {
            let mut style = String::new();
            // The column the cursor is in, once it has been put on this row.
            let mut cursor = None;
            for column in 0..self.width {
                let index = row * self.width + column;
                let from = column
                    .checked_add_signed(shake)
                    .filter(|&from| from < self.width)
                    .unwrap_or(column);
                let upper = 2 * row * self.width + from;
                let cell = text[index].map_or_else(
                    || Cell::Pixels(canvas.pixels[upper], canvas.pixels[upper + self.width]),
                    Cell::Text,
                );
                if !self.testing {
                    if self.shown[index] == Some(cell) {
                        continue;
                    }
                    self.shown[index] = Some(cell);
                    if cursor != Some(column) {
                        out += &format!("\x1b[{};{}H", row + 2, self.margin + column + 1);
                    }
                    cursor = Some(column + 1);
                }
                let (symbol, wanted) = self.style(cell);
                if self.color && wanted != style {
                    out += &format!("\x1b[{wanted}m");
                    style = wanted;
                }
                out.push(symbol);
            }
            if self.color {
                out += "\x1b[0m";
            }
            if self.testing {
                out.push('\n');
            }
        }

        let line = match game.outcome {
            Some(Outcome::Lost) => "Game over! Press q to go back.".to_owned(),
            Some(Outcome::Won) => "You win! Press q to go back.".to_owned(),
            None => format!(
                "left/right or A/D move, space launch, m {}, q quit",
                if muted { "unmute" } else { "mute" }
            ),
        };
        if self.testing {
            out + &line + "\n"
        } else {
            format!("{out}\x1b[{};1H{line}\x1b[K", self.height + 2)
        }
    }
}
