//! The menus.

use crate::breakout;
use crate::city;
use crate::games::{self, Kind};
use crate::hn;
use crate::oldos;
use crate::solve;
use crate::term::{Colors, Result, Term};
use crate::ui::{self, Item};

const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub fn run(term: &Term) -> Result {
    let Colors { bold, dim, red, green, yellow, magenta, cyan, reset } = term.colors;
    let title = format!("hello {VERSION}");
    let items = [
        Item { color: green, key: '1', label: "Say hello" },
        Item { color: yellow, key: '2', label: "Show version" },
        Item { color: magenta, key: '3', label: "Games" },
        Item { color: cyan, key: '4', label: "Hacker News" },
        Item { color: green, key: '5', label: "Old OS translator" },
        Item { color: yellow, key: '6', label: "Pittsburgh in 3D" },
        Item { color: cyan, key: '7', label: "Solve for x" },
        Item { color: red, key: 'q', label: "Quit" },
    ];
    let mut message = String::new();
    loop {
        match ui::choose(term, &title, &items, &message)?.as_str() {
            "1" => {
                term.prompt("Your name:")?;
                let name = term.read_line()?;
                let name = if name.is_empty() { "world" } else { &name };
                message = format!("{bold}{green}Hello, {name}!{reset}");
            }
            "2" => message = format!("{yellow}You are running hello {VERSION}{reset}"),
            "3" => {
                games_menu(term)?;
                message.clear();
            }
            "4" => message = hn::menu(term)?,
            "5" => {
                oldos::menu(term)?;
                message.clear();
            }
            "6" => message = city::show(term)?,
            "7" => {
                solve::menu(term)?;
                message.clear();
            }
            "q" | "Q" => return term.line(&format!("{dim}Bye!{reset}")),
            choice => message = ui::unknown(term.colors, choice),
        }
    }
}

fn games_menu(term: &Term) -> Result {
    let Colors { red, green, yellow, magenta, cyan, .. } = term.colors;
    let items = [
        Item { color: green, key: '1', label: "Snake" },
        Item { color: yellow, key: '2', label: "Space invaders" },
        Item { color: magenta, key: '3', label: "Breakout 3D" },
        Item { color: cyan, key: '4', label: "Star catcher" },
        Item { color: green, key: '5', label: "Tunnel run" },
        Item { color: red, key: 'b', label: "Back" },
    ];
    let mut message = String::new();
    loop {
        message = match ui::choose(term, "games", &items, &message)?.as_str() {
            "1" => games::play(term, Kind::Snake)?,
            "2" => games::play(term, Kind::Invaders)?,
            "3" => breakout::play(term)?,
            "4" => games::play(term, Kind::Catcher)?,
            "5" => games::play(term, Kind::Tunnel)?,
            "b" | "B" | "q" | "Q" => return Ok(()),
            choice => ui::unknown(term.colors, choice),
        };
    }
}
