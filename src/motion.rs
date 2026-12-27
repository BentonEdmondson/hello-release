//! Live motion, drawn by a background thread while the app waits.

use std::io::{self, Write};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::term::{self, Colors, Term};

const FRAME: Duration = Duration::from_millis(100);

/// Motion is on only when someone is watching. `HELLO_STILL` turns it off,
/// `HELLO_MOTION` on.
pub fn wanted(term: &Term, rows_needed: usize) -> bool {
    if term::flag("HELLO_STILL") {
        return false;
    }
    term::flag("HELLO_MOTION")
        || term.interactive()
            && term::size().is_some_and(|(rows, cols)| rows >= rows_needed && cols >= 34)
}

/// A running animation. Dropping it stops it, and nothing is drawn after that.
pub struct Animation {
    running: Option<(Sender<()>, JoinHandle<()>)>,
}

impl Animation {
    fn start(frame: impl Fn(usize) -> String + Send + 'static) -> Self {
        let (stop, stopped) = mpsc::channel();
        let thread = thread::spawn(move || {
            for f in 0.. {
                let mut out = io::stdout().lock();
                if out.write_all(frame(f).as_bytes()).and_then(|()| out.flush()).is_err() {
                    break;
                }
                drop(out);
                if stopped.recv_timeout(FRAME) != Err(RecvTimeoutError::Timeout) {
                    break;
                }
            }
        });
        Self { running: Some((stop, thread)) }
    }

    /// Brings the menu on screen to life. A frame draws over the box, then puts
    /// the cursor back where typing happens.
    pub fn menu(colors: Colors, title: String, bottom_row: usize) -> Self {
        Self::start(move |f| {
            format!(
                "\x1b7\x1b[1;2H{}\x1b[2;4H{}\x1b[{bottom_row};2H{}\x1b8",
                comet(colors, f % 30, 1),
                shine(colors, &title, f),
                comet(colors, 29 - f % 30, -1),
            )
        })
    }

    pub fn spinner(colors: Colors, text: &'static str) -> Self {
        const FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
        let Colors { dim, magenta, reset, .. } = colors;
        Self::start(move |f| {
            format!("\r{magenta}{}{reset} {dim}{text}{reset}", FRAMES[f % FRAMES.len()])
        })
    }
}

impl Drop for Animation {
    fn drop(&mut self) {
        if let Some((stop, thread)) = self.running.take() {
            // Both fail only if the thread has already ended.
            let _ = stop.send(());
            let _ = thread.join();
        }
    }
}

/// A border with a comet on it, `head` cells along. `step` is -1 to fly leftwards.
fn comet(colors: Colors, head: usize, step: isize) -> String {
    let Colors { bold, yellow, magenta, cyan, reset, .. } = colors;
    let cells: String = (0..30_isize)
        .map(|i| match ((head as isize - i) * step).rem_euclid(30) {
            0 | 1 => format!("{reset}{bold}{yellow}━"),
            2..=5 => format!("{reset}{magenta}━"),
            _ => format!("{reset}{cyan}─"),
        })
        .collect();
    cells + reset
}

/// The title, with a glint sweeping across it.
fn shine(colors: Colors, title: &str, f: usize) -> String {
    let Colors { bold, yellow, magenta, reset, .. } = colors;
    let at = (f % (title.len() + 12)) as isize - 2;
    let letters: String = title
        .chars()
        .enumerate()
        .map(|(i, letter)| {
            let lit = (at..at + 3).contains(&(i as isize));
            format!("{reset}{bold}{}{letter}", if lit { yellow } else { magenta })
        })
        .collect();
    letters + reset
}
