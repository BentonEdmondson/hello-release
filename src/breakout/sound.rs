//! Sound effects: small WAV files made on the spot, handed to a system player.

use std::env;
use std::fs;
use std::io;
use std::process::{Child, Command, Stdio};

use crate::rng::Rng;
use crate::term;
use crate::tmp::TempDir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Wall,
    Paddle,
    Brick,
    Armor,
    Steel,
    Lose,
    Level,
    Win,
    Over,
}

struct Recipe {
    notes: &'static [f64],
    seconds: f64,
    slide: f64,
    noise: f64,
}

impl Sound {
    const ALL: [Self; 9] = [
        Self::Wall,
        Self::Paddle,
        Self::Brick,
        Self::Armor,
        Self::Steel,
        Self::Lose,
        Self::Level,
        Self::Win,
        Self::Over,
    ];

    fn file_name(self) -> String {
        format!("{self:?}.wav").to_ascii_lowercase()
    }

    fn recipe(self) -> Recipe {
        let (notes, seconds, slide, noise): (&[f64], _, _, _) = match self {
            Self::Wall => (&[220.0], 0.05, -0.2, 0.0),
            Self::Paddle => (&[330.0, 440.0], 0.08, 0.0, 0.0),
            Self::Brick => (&[660.0, 990.0], 0.09, 0.0, 0.25),
            Self::Armor => (&[1500.0, 1100.0], 0.07, 0.0, 0.1),
            Self::Steel => (&[1900.0], 0.05, 0.0, 0.4),
            Self::Lose => (&[440.0, 330.0, 220.0, 110.0], 0.45, -0.3, 0.1),
            Self::Level => (&[523.0, 659.0, 784.0, 1047.0], 0.45, 0.0, 0.0),
            Self::Win => {
                (&[523.0, 659.0, 784.0, 1047.0, 784.0, 1047.0, 1319.0, 1568.0], 0.9, 0.0, 0.0)
            }
            Self::Over => (&[392.0, 311.0, 262.0, 196.0], 0.8, -0.1, 0.05),
        };
        Recipe { notes, seconds, slide, noise }
    }

    /// An 8-bit mono WAV file: a square wave through the notes, sliding, mixed
    /// with noise and fading out.
    fn wav(self, rng: &mut Rng) -> Vec<u8> {
        const RATE: u32 = 8000;
        let Recipe { notes, seconds, slide, noise } = self.recipe();
        let samples = (seconds * f64::from(RATE)) as u32;

        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + samples).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes()); // PCM
        wav.extend(1_u16.to_le_bytes()); // one channel
        wav.extend(RATE.to_le_bytes()); // samples a second
        wav.extend(RATE.to_le_bytes()); // bytes a second
        wav.extend(1_u16.to_le_bytes()); // bytes a sample
        wav.extend(8_u16.to_le_bytes()); // bits a sample
        wav.extend(b"data");
        wav.extend(samples.to_le_bytes());

        let mut phase = 0.0_f64;
        for i in 0..samples {
            let done = f64::from(i) / f64::from(samples);
            let note = notes[(done * notes.len() as f64) as usize];
            phase += note * (1.0 + slide * done) / f64::from(RATE);
            let square = if phase.fract() < 0.5 { 1.0 } else { -1.0 };
            let value = square * (1.0 - noise) + (rng.float() * 2.0 - 1.0) * noise;
            wav.push((128.0 + value * 48.0 * (1.0 - done)) as u8);
        }
        wav
    }
}

/// A program that plays the WAV files, and the files.
struct Player {
    command: Vec<String>,
    files: TempDir,
    playing: Vec<Child>,
}

impl Player {
    /// The player named by `HELLO_PLAYER`, or else one found on this system.
    fn find(testing: bool) -> Option<Self> {
        let command = term::var("HELLO_PLAYER").or_else(|| {
            let path = env::var_os("PATH").filter(|_| !testing)?;
            ["afplay", "paplay", "pw-play", "aplay -q"]
                .into_iter()
                .find(|command| {
                    let program = command.split(' ').next().unwrap_or(command);
                    env::split_paths(&path).any(|dir| dir.join(program).is_file())
                })
                .map(str::to_owned)
        })?;
        let command: Vec<String> = command.split_whitespace().map(str::to_owned).collect();
        if command.is_empty() {
            return None;
        }
        let files = write_sounds().ok()?;
        Some(Self { command, files, playing: Vec::new() })
    }

    fn start(&mut self, sound: Sound) {
        // Collects the players that have finished.
        self.playing.retain_mut(|child| matches!(child.try_wait(), Ok(None)));
        let child = Command::new(&self.command[0])
            .args(&self.command[1..])
            .arg(self.files.path().join(sound.file_name()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        // A game without sound is better than no game.
        self.playing.extend(child.ok());
    }
}

fn write_sounds() -> io::Result<TempDir> {
    let dir = TempDir::new()?;
    let mut rng = Rng::new(7);
    for sound in Sound::ALL {
        fs::write(dir.path().join(sound.file_name()), sound.wav(&mut rng))?;
    }
    Ok(dir)
}

/// Plays sounds with a player, or rings the bell when there is none.
pub struct Speaker {
    pub muted: bool,
    testing: bool,
    player: Option<Player>,
    last_played: Option<u64>,
}

impl Speaker {
    pub fn new(testing: bool) -> Self {
        Self {
            muted: term::flag("HELLO_MUTE"),
            testing,
            player: Player::find(testing),
            last_played: None,
        }
    }

    /// Plays one tick's sounds. Returns what to print, for the bell.
    pub fn play(&mut self, sounds: Vec<Sound>, tick: u64) -> String {
        let mut bells = String::new();
        if self.muted {
            return bells;
        }
        for sound in sounds {
            let bounce = matches!(sound, Sound::Wall | Sound::Paddle);
            if let Some(player) = &mut self.player {
                // One bounce sound per tick is enough.
                if bounce && self.last_played == Some(tick) {
                    continue;
                }
                self.last_played = Some(tick);
                player.start(sound);
            } else if !self.testing && !bounce && sound != Sound::Steel {
                bells.push('\x07');
            }
        }
        bells
    }
}
