//! Pittsburgh in 3D: a murmuration of starlings over the city, with traffic on
//! its bridges. Simulated and drawn here, and watched in a web browser.

mod flock;
mod math;
mod render;
mod scene;
mod server;
mod traffic;
mod world;

use std::env;
use std::net::{IpAddr, Ipv4Addr};
use std::process::{Command, Stdio};
use std::thread;

use crate::term::{self, Colors, Result, Term};
use server::Server;

/// Serves the view until Enter is pressed. Returns the message for the menu.
pub fn show(term: &Term) -> Result<String> {
    let Colors { bold, dim, red, yellow, cyan, reset, .. } = term.colors;
    let port = term::var("HELLO_PORT").and_then(|port| port.parse().ok()).unwrap_or(0);
    // A mistyped address must not end up open to every computer.
    let host = match term::var("HELLO_HOST").map(|host| host.parse::<IpAddr>()) {
        None => Ipv4Addr::UNSPECIFIED.into(),
        Some(Ok(host)) => host,
        Some(Err(_)) => return Ok(format!("{red}HELLO_HOST must be an IP address.{reset}")),
    };
    let server = match Server::start(host, port) {
        Ok(server) => server,
        Err(error) => return Ok(format!("{red}Could not start the 3D view: {error}{reset}")),
    };
    let url = server.url();
    term.line("")?;
    term.clear()?;
    term.line(&format!(
        "{bold}{yellow}Pittsburgh in 3D is live at:{reset}\n\n  {cyan}{url}{reset}\n"
    ))?;
    if let Some(other) = server.network_url() {
        term.line(&format!("From another computer:\n\n  {cyan}{other}{reset}\n"))?;
    }
    term.line(&format!(
        "{dim}{}{reset}",
        if server.private() {
            "Open it in a web browser on this computer."
        } else {
            "Anyone who can reach this computer and has the link can watch and control it."
        }
    ))?;
    open_browser(term, &url);
    term.prompt("Press Enter to stop and go back.")?;
    term.read_line()?;
    Ok(String::new())
}

/// Opens the page with `HELLO_BROWSER`, or else with the desktop's own opener
/// when someone is at a desktop to see it.
fn open_browser(term: &Term, url: &str) {
    let chosen = term::var("HELLO_BROWSER");
    let opener = chosen.as_deref().or_else(|| {
        if !term.interactive() {
            None
        } else if cfg!(target_os = "macos") {
            Some("open")
        } else if env::var_os("WSL_DISTRO_NAME").is_some() {
            Some("wslview")
        } else {
            // Without a display, xdg-open may start a browser in this terminal.
            (term::flag("DISPLAY") || term::flag("WAYLAND_DISPLAY")).then_some("xdg-open")
        }
    });
    let Some(opener) = opener else { return };
    let child = Command::new(opener)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    // The address is on screen, so it does not matter if this fails.
    if let Ok(mut child) = child {
        thread::spawn(move || child.wait());
    }
}
