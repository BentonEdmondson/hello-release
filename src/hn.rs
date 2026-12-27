//! Hacker News, from its official API, downloaded with curl.

use std::process::{Command, Stdio};
use std::thread;

use crate::json::{self, Value};
use crate::motion::{self, Animation};
use crate::term::{self, Colors, Result, Term};
use crate::ui;

const API: &str = "https://hacker-news.firebaseio.com/v0";
const POSTS: usize = 5;
const COMMENTS: usize = 5;
/// A few spares, since deleted comments are skipped.
const COMMENTS_FETCHED: usize = 10;
const WIDTH: usize = 72;
const LINES: usize = 8;

struct Post {
    id: u64,
    story: Option<Value>,
    comments: Vec<Value>,
}

/// Downloads and reads one thing from the API.
fn get(api: &str, path: &str) -> Option<Value> {
    let output = Command::new("curl")
        .args(["-fsS", "--max-time", "10", &format!("{api}/{path}")])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    json::parse(&String::from_utf8_lossy(&output.stdout))
}

/// Downloads items all at once, keeping their order.
fn items(api: &str, ids: &[u64]) -> Vec<Option<Value>> {
    thread::scope(|scope| {
        let downloads: Vec<_> = ids
            .iter()
            .map(|id| scope.spawn(move || get(api, &format!("item/{id}.json"))))
            .collect();
        downloads.into_iter().map(|download| download.join().ok().flatten()).collect()
    })
}

fn ids(list: Option<&Value>, at_most: usize) -> Vec<u64> {
    let list = list.map_or(&[][..], Value::as_array);
    list.iter().filter_map(Value::as_u64).take(at_most).collect()
}

/// The top posts and the first comments of each.
fn fetch(api: &str) -> Option<Vec<Post>> {
    let top = ids(get(api, "topstories.json").as_ref(), POSTS);
    if top.is_empty() {
        return None;
    }
    let stories = items(api, &top);
    let posts = thread::scope(|scope| {
        let posts: Vec<_> = top
            .into_iter()
            .zip(stories)
            .map(|(id, story)| {
                scope.spawn(move || {
                    let kids = story.as_ref().and_then(|story| story.get("kids"));
                    let comments = items(api, &ids(kids, COMMENTS_FETCHED));
                    let comments = comments.into_iter().flatten().collect();
                    Post { id, story, comments }
                })
            })
            .collect();
        posts.into_iter().filter_map(|post| post.join().ok()).collect()
    });
    Some(posts)
}

/// Fetches, showing that something is happening.
fn load(term: &Term, api: &str) -> Result<Option<Vec<Post>>> {
    const LOADING: &str = "Loading Hacker News...";
    let Colors { dim, reset, .. } = term.colors;
    if !motion::wanted(term, 1) {
        term.line(&format!("{dim}{LOADING}{reset}"))?;
        return Ok(fetch(api));
    }
    let spinner = Animation::spinner(term.colors, LOADING);
    let posts = fetch(api);
    drop(spinner);
    term.line("")?;
    Ok(posts)
}

/// Runs the Hacker News screen, and returns the message for the menu.
pub fn menu(term: &Term) -> Result<String> {
    let Colors { dim, red, reset, .. } = term.colors;
    let failed = format!("{red}Could not load Hacker News.{reset}");
    let api = term::var("HELLO_HN_API").unwrap_or_else(|| API.to_owned());
    let Some(mut posts) = load(term, &api)? else { return Ok(failed) };
    list(term, &posts)?;
    loop {
        term.line(&format!("{dim}1-5 read comments, r reload, l list, b back{reset}"))?;
        term.prompt("❯")?;
        match term.read_line()?.as_str() {
            choice @ ("1" | "2" | "3" | "4" | "5") => {
                let number: usize = choice.parse().unwrap_or_default();
                if let Some(post) = number.checked_sub(1).and_then(|i| posts.get(i)) {
                    show(term, post)?;
                }
            }
            "r" | "R" => {
                let Some(reloaded) = load(term, &api)? else { return Ok(failed) };
                posts = reloaded;
                list(term, &posts)?;
            }
            "l" | "L" => list(term, &posts)?,
            "b" | "B" | "q" | "Q" => return Ok(String::new()),
            choice => term.line(&ui::unknown(term.colors, choice))?,
        }
    }
}

/// The top posts.
fn list(term: &Term, posts: &[Post]) -> Result {
    let Colors { bold, green, magenta, reset, .. } = term.colors;
    term.clear()?;
    term.line(&format!("{bold}{magenta}Top posts on Hacker News{reset}"))?;
    for (number, post) in (1..).zip(posts) {
        let story = post.story.as_ref().and_then(|story| headline(story, term.colors));
        let story = story.as_deref().unwrap_or("Could not load this post.");
        term.line(&format!("\n{bold}{green}{number}{reset} {story}"))?;
    }
    term.line("")
}

/// One post and its top comments.
fn show(term: &Term, post: &Post) -> Result {
    let Colors { dim, reset, .. } = term.colors;
    term.line("")?;
    if let Some(story) = post.story.as_ref().and_then(|story| headline(story, term.colors)) {
        term.line(&story)?;
    }
    term.line(&format!("{dim}https://news.ycombinator.com/item?id={}{reset}", post.id))?;
    let comments: Vec<String> = post
        .comments
        .iter()
        .filter_map(|comment| comment_text(comment, term.colors))
        .take(COMMENTS)
        .collect();
    for comment in &comments {
        term.line(&format!("\n{comment}"))?;
    }
    if comments.is_empty() {
        term.line("\nNo comments yet.")?;
    }
    term.line("")
}

fn removed(item: &Value) -> bool {
    item.get("deleted").is_some() || item.get("dead").is_some()
}

fn field<'a>(item: &'a Value, name: &str) -> &'a str {
    item.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// A post's title, score and link.
fn headline(story: &Value, colors: Colors) -> Option<String> {
    let Colors { bold, dim, reset, .. } = colors;
    let title = story.get("title").and_then(Value::as_str).filter(|_| !removed(story))?;
    let number = |name| story.get(name).and_then(Value::as_u64).unwrap_or(0);
    let mut text = format!(
        "{bold}{}{reset}\n{dim}{} points by {}, {} comments{reset}",
        clean(&decode_entities(title)),
        number("score"),
        clean(field(story, "by")),
        number("descendants"),
    );
    if let Some(url) = story.get("url").and_then(Value::as_str) {
        text += &format!("\n{dim}{}{reset}", clean(url));
    }
    Some(text)
}

/// A comment as wrapped plain text under its author, cut off after a few lines.
fn comment_text(comment: &Value, colors: Colors) -> Option<String> {
    let Colors { dim, yellow, reset, .. } = colors;
    let html = comment.get("text").and_then(Value::as_str).filter(|_| !removed(comment))?;
    let mut lines = wrap(html);
    if lines.len() > LINES {
        lines.truncate(LINES);
        lines.push(format!("{dim}[...]{reset}"));
    }
    let mut text = format!("{yellow}{}{reset}", clean(field(comment, "by")));
    for line in lines {
        text += &format!("\n  {line}");
    }
    Some(text)
}

/// The words of some comment HTML, a new line for each paragraph.
fn wrap(html: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in strip_tags(&html.replace("<p>", "\n")).split('\n') {
        let mut line = String::new();
        for word in clean(&decode_entities(paragraph)).split_whitespace() {
            if !line.is_empty() && line.chars().count() + word.chars().count() >= WIDTH {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line += word;
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

fn strip_tags(mut html: &str) -> String {
    let mut text = String::new();
    while let Some((before, rest)) = html.split_once('<') {
        text += before;
        let Some((_, after)) = rest.split_once('>') else {
            text.push('<');
            html = rest;
            break;
        };
        html = after;
    }
    text + html
}

/// Decodes the HTML entities the API uses, once.
fn decode_entities(mut text: &str) -> String {
    let mut decoded = String::new();
    while let Some((before, rest)) = text.split_once('&') {
        decoded += before;
        let entity = rest.split_once(';').and_then(|(name, after)| Some((entity(name)?, after)));
        match entity {
            Some((character, after)) => {
                decoded.push(character);
                text = after;
            }
            None => {
                decoded.push('&');
                text = rest;
            }
        }
    }
    decoded + text
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix('x') {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => number.parse(),
            };
            char::from_u32(code.ok()?)?
        }
    })
}

/// Makes control characters into spaces, so that text from the internet cannot
/// control the terminal.
fn clean(text: &str) -> String {
    text.replace(char::is_control, " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entities_are_decoded_once() {
        assert_eq!(decode_entities("&amp;lt; &#x27;&#65; & &x;"), "&lt; 'A & &x;");
    }

    #[test]
    fn tags_are_removed() {
        assert_eq!(strip_tags("<a href=\"x\">link</a> 1 < 2"), "link 1 < 2");
    }

    #[test]
    fn long_paragraphs_are_wrapped() {
        let lines = wrap(&"word ".repeat(40));
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| line.len() <= WIDTH));
    }
}
