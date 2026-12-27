//! A very small web server, for this computer only. It hands out one page, the
//! pictures that the page shows, and takes the page's controls. Every address
//! starts with a secret, so that other web sites cannot use it.

use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::render::Hour;
use super::scene::{self, Tri};
use super::world::{View, World};

const PAGE: &str = include_str!("page.html");
const STEP: Duration = Duration::from_millis(33);
/// The world rests when nobody has looked at it for this long.
const WATCHED: Duration = Duration::from_secs(3);
const CONNECTIONS: usize = 16;

struct Shared {
    token: String,
    fixed: Vec<Tri>,
    world: Mutex<World>,
    seen: Mutex<Option<Instant>>,
    step_time: Mutex<Duration>,
    stop: AtomicBool,
    open: AtomicUsize,
    threads: usize,
}

/// Locks, carrying on if another thread panicked while it held the lock.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Serves until dropped.
pub struct Server {
    shared: Arc<Shared>,
    address: SocketAddr,
    running: Vec<JoinHandle<()>>,
}

fn secret() -> io::Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

impl Server {
    /// Listens on this computer's own address. Port 0 means any free one.
    pub fn start(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let address = listener.local_addr()?;
        let (fixed, lanes) = scene::build();
        let shared = Arc::new(Shared {
            token: secret()?,
            fixed,
            world: Mutex::new(World::new(lanes)),
            seen: Mutex::new(None),
            step_time: Mutex::default(),
            stop: AtomicBool::new(false),
            open: AtomicUsize::new(0),
            threads: thread::available_parallelism().map_or(2, |n| n.get()),
        });
        let simulation = {
            let shared = Arc::clone(&shared);
            thread::spawn(move || simulate(&shared))
        };
        let door = {
            let shared = Arc::clone(&shared);
            thread::spawn(move || accept(&listener, &shared))
        };
        Ok(Self { shared, address, running: vec![simulation, door] })
    }

    pub fn url(&self) -> String {
        format!("http://{}/{}/", self.address, self.shared.token)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        // Wakes the thread that waits for connections.
        let woken = TcpStream::connect_timeout(&self.address, Duration::from_secs(1)).is_ok();
        for thread in self.running.drain(..) {
            if woken || thread.is_finished() {
                // A panic has already been reported.
                let _ = thread.join();
            }
        }
    }
}

fn simulate(shared: &Shared) {
    while !shared.stop.load(Ordering::Relaxed) {
        let start = Instant::now();
        if lock(&shared.seen).is_some_and(|seen| seen.elapsed() < WATCHED) {
            lock(&shared.world).step(STEP.as_secs_f32(), shared.threads);
            *lock(&shared.step_time) = start.elapsed();
        }
        // Always rests a little, so that pictures can be taken.
        thread::sleep(STEP.saturating_sub(start.elapsed()).max(Duration::from_millis(3)));
    }
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    for stream in listener.incoming() {
        if shared.stop.load(Ordering::Relaxed) {
            break;
        }
        let Ok(stream) = stream else {
            thread::sleep(STEP);
            continue;
        };
        if shared.open.fetch_add(1, Ordering::Relaxed) >= CONNECTIONS {
            shared.open.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        let shared = Arc::clone(shared);
        thread::spawn(move || {
            // A browser that goes away is nothing to report.
            let _ = serve(stream, &shared);
            shared.open.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

/// The first part of a request, up to the blank line.
fn read_head(stream: &mut TcpStream) -> io::Result<String> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut head = Vec::new();
    let mut chunk = [0; 1024];
    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
        let read = stream.read(&mut chunk)?;
        if read == 0 || head.len() + read > 8192 {
            return Err(io::Error::other("not a request"));
        }
        head.extend_from_slice(&chunk[..read]);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

/// Whether the request was made to this computer by its own name. A web site
/// that points its own name here is turned away.
fn local(head: &str) -> bool {
    head.lines().any(|line| {
        line.split_once(':').is_some_and(|(name, value)| {
            let host = value.trim().rsplit_once(':').map_or(value.trim(), |(host, _)| host);
            name.eq_ignore_ascii_case("host") && (host == "127.0.0.1" || host == "localhost")
        })
    })
}

fn respond(
    stream: &mut TcpStream,
    status: &str,
    kind: &str,
    extra: &str,
    body: &[u8],
) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n{extra}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)
}

fn pairs(query: &str) -> impl Iterator<Item = (&str, &str)> {
    query.split('&').filter_map(|pair| pair.split_once('='))
}

/// Reads the view from the query, keeping everything within reason.
fn view(query: &str) -> View {
    let mut view = View::default();
    for (name, value) in pairs(query) {
        let number = value.parse::<f32>().ok().filter(|n| n.is_finite());
        match (name, number) {
            ("w", Some(n)) => view.size.0 = (n as usize).clamp(160, 1280),
            ("h", Some(n)) => view.size.1 = (n as usize).clamp(90, 720),
            ("yaw", Some(n)) => view.yaw = n,
            ("pitch", Some(n)) => view.pitch = n.clamp(0.04, 1.45),
            ("dist", Some(n)) => view.distance = n.clamp(90.0, 1400.0),
            ("hour", _) => {
                view.hour = match value {
                    "day" => Hour::Day,
                    "night" => Hour::Night,
                    _ => Hour::Dusk,
                }
            }
            ("cam", _) => view.falcon = value == "falcon",
            _ => {}
        }
    }
    view
}

/// Does what the page's controls ask.
fn control(world: &mut World, query: &str) {
    let (mut birds, mut falcons) = (world.flock.birds.len(), world.flock.falcons.len());
    for (name, value) in pairs(query) {
        match name {
            "birds" => birds = value.parse().unwrap_or(birds),
            "falcons" => falcons = value.parse().unwrap_or(falcons),
            "pause" => world.paused = value == "1",
            "scatter" => world.flock.scatter(),
            _ => {}
        }
    }
    world.flock.resize(birds, falcons);
}

fn serve(mut stream: TcpStream, shared: &Shared) -> io::Result<()> {
    let head = read_head(&mut stream)?;
    let mut words = head.split(' ');
    let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let page = path
        .strip_prefix('/')
        .and_then(|path| path.strip_prefix(shared.token.as_str()))
        .filter(|_| local(&head));
    match (method, page) {
        ("GET", Some("/")) => {
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", "", PAGE.as_bytes())
        }
        ("GET", Some("/frame")) => {
            *lock(&shared.seen) = Some(Instant::now());
            let start = Instant::now();
            let snapshot = lock(&shared.world).snapshot();
            let view = view(query);
            let picture = snapshot.draw(&shared.fixed, view, shared.threads);
            let stats = format!(
                "X-Size: {}x{}\r\nX-Stats: step {:.1} ms, draw {:.1} ms, {} threads\r\n",
                view.size.0,
                view.size.1,
                lock(&shared.step_time).as_secs_f64() * 1000.0,
                start.elapsed().as_secs_f64() * 1000.0,
                shared.threads,
            );
            respond(&mut stream, "200 OK", "application/octet-stream", &stats, &picture)
        }
        ("POST", Some("/set")) => {
            control(&mut lock(&shared.world), query);
            respond(&mut stream, "200 OK", "text/plain", "", b"ok\n")
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", "", b"not found\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_stay_within_reason() {
        let asked = view("w=999999&h=-4&pitch=9&dist=NaN&yaw=inf&hour=night&cam=falcon&x=1&y");
        let kept = View::default();
        assert_eq!(asked.size, (1280, 90));
        assert_eq!((asked.pitch, asked.distance, asked.yaw), (1.45, kept.distance, kept.yaw));
        assert_eq!((asked.hour, asked.falcon), (Hour::Night, true));
    }

    #[test]
    fn only_this_computer_by_name_is_answered() {
        assert!(local("GET / HTTP/1.1\r\nHost: 127.0.0.1:8000\r\n\r\n"));
        assert!(local("GET / HTTP/1.1\r\nhost: localhost\r\n\r\n"));
        assert!(!local("GET / HTTP/1.1\r\nHost: evil.example:8000\r\n\r\n"));
        assert!(!local("GET / HTTP/1.1\r\n\r\n"));
    }

    #[test]
    fn controls_change_the_world() {
        let mut world = World::new(Vec::new());
        control(&mut world, "birds=700&falcons=5&pause=1&scatter=1");
        assert_eq!((world.flock.birds.len(), world.flock.falcons.len()), (700, 5));
        assert!(world.paused);
        control(&mut world, "birds=lots&pause=0");
        assert_eq!((world.flock.birds.len(), world.paused), (700, false));
    }
}
