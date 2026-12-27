//! Screens made of a title box with a menu in it.

use crate::motion::{self, Animation};
use crate::term::{Colors, Result, Term};

pub struct Item {
    pub color: &'static str,
    pub key: char,
    pub label: &'static str,
}

fn border(colors: Colors, left: char, right: char) -> String {
    let Colors { cyan, reset, .. } = colors;
    format!("{cyan}{left}{}{right}{reset}\n", "─".repeat(30))
}

/// Draws a menu, with the last result under it, then waits for a choice.
pub fn choose(term: &Term, title: &str, items: &[Item], message: &str) -> Result<String> {
    let colors = term.colors;
    let Colors { bold, magenta, cyan, reset, .. } = colors;
    let side = format!("{cyan}│{reset}");

    term.line("")?;
    term.clear()?;
    let mut screen = border(colors, '╭', '╮');
    screen += &format!("{side}  {bold}{magenta}{title:<26}{reset}  {side}\n");
    screen += &border(colors, '├', '┤');
    for Item { color, key, label } in items {
        screen += &format!("{side}  {bold}{color}{key}{reset}  {label:<23}  {side}\n");
    }
    screen += &border(colors, '╰', '╯');
    if !message.is_empty() {
        screen += &format!("{message}\n");
    }
    term.print(&screen)?;
    term.prompt("❯")?;

    // Dropped, and so stopped, as soon as there is a choice.
    let _animation = motion::wanted(term, items.len() + 7)
        .then(|| Animation::menu(colors, title.to_owned(), items.len() + 4));
    term.read_line()
}

/// Says that a choice is not on the menu.
pub fn unknown(colors: Colors, choice: &str) -> String {
    format!("{}Unknown choice: {choice}{}", colors.red, colors.reset)
}
