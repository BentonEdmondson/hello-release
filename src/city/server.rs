//! A very small web server. It hands out one page, the pictures that the page
//! shows, and takes the page's controls. Every address starts with a secret, so
//! that only those who have been given it can use it.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::process::Command;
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
    /// This computer's name, in lower case.
    name: Option<String>,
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
    host: IpAddr,
    /// Where this computer reaches the server.
    address: SocketAddr,
    running: Vec<JoinHandle<()>>,
}

fn secret() -> io::Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// This computer's name, in lower case.
fn own_name() -> Option<String> {
    let name = fs::read_to_string("/proc/sys/kernel/hostname").ok().or_else(|| {
        let output = Command::new("hostname").output().ok()?;
        String::from_utf8(output.stdout).ok()
    })?;
    Some(name.trim().to_ascii_lowercase()).filter(|name| !name.is_empty())
}

/// The address that this computer sends from, which other computers can
/// usually reach it at. Nothing is sent to find it.
fn outward() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // An address set aside for documentation: only the route to it matters.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

impl Server {
    /// Listens on `host`, where an unspecified address means every interface.
    /// Port 0 means any free one.
    pub fn start(host: IpAddr, port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind((host, port))?;
        let mut address = listener.local_addr()?;
        if host.is_unspecified() {
            address.set_ip(match host {
                IpAddr::V4(_) => Ipv4Addr::LOCALHOST.into(),
                IpAddr::V6(_) => Ipv6Addr::LOCALHOST.into(),
            });
        }
        let (fixed, lanes) = scene::build();
        let shared = Arc::new(Shared {
            token: secret()?,
            name: own_name(),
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
        Ok(Self { shared, host, address, running: vec![simulation, door] })
    }

    /// The address to open on this computer.
    pub fn url(&self) -> String {
        self.link(self.address)
    }

    /// Whether no other computer can connect.
    pub fn private(&self) -> bool {
        self.host.is_loopback()
    }

    /// The address to open on another computer, when listening on every
    /// interface and there is a network.
    pub fn network_url(&self) -> Option<String> {
        let ip = outward().filter(|_| self.host.is_unspecified())?;
        Some(self.link(SocketAddr::new(ip, self.address.port())))
    }

    fn link(&self, address: SocketAddr) -> String {
        format!("http://{address}/{}/", self.shared.token)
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

/// Whether the request was made to an IP address, to `localhost`, or to this
/// computer by its own name. A web site that points its own name here is turned
/// away.
fn addressed_here(head: &str, own: Option<&str>) -> bool {
    head.lines().any(|line| {
        line.split_once(':').is_some_and(|(field, value)| {
            field.eq_ignore_ascii_case("host") && known(value.trim(), own)
        })
    })
}

/// Whether `value`, with or without a port, is a way to name this computer.
fn known(value: &str, own: Option<&str>) -> bool {
    let bare = value.trim_start_matches('[').trim_end_matches(']');
    if value.parse::<SocketAddr>().is_ok() || bare.parse::<IpAddr>().is_ok() {
        return true;
    }
    let host = value.rsplit_once(':').map_or(value, |(host, _)| host).to_ascii_lowercase();
    host == "localhost"
        || own.is_some_and(|own| {
            let short = own.split('.').next().unwrap_or(own);
            host == own || host == short || host.strip_suffix(".local") == Some(short)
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
        .filter(|_| addressed_here(&head, shared.name.as_deref()));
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
    fn only_this_computer_by_name_or_address_is_answered() {
        let asked = |host: &str| {
            addressed_here(&format!("GET / HTTP/1.1\r\nhost: {host}\r\n\r\n"), Some("box.lan"))
        };
        for host in ["127.0.0.1:8000", "192.168.64.3:8000", "10.0.0.2", "[::1]:8000", "[fd00::2]"] {
            assert!(asked(host), "{host}");
        }
        for host in ["localhost", "box.lan:8000", "BOX:8000", "box.local"] {
            assert!(asked(host), "{host}");
        }
        for host in ["evil.example:8000", "box.evil.example", "127.0.0.1.evil.example", ""] {
            assert!(!asked(host), "{host}");
        }
        assert!(!addressed_here("GET / HTTP/1.1\r\n\r\n", None));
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
