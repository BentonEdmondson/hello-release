//! Reads a Linux command line and fills in the templates.

use super::book::{self, Entry, SYSTEMS};
use crate::term::Colors;

/// What was found in the words after the command.
#[derive(Default)]
struct Command<'a> {
    name: &'a str,
    /// Option letters that matter.
    flags: Vec<char>,
    /// The words that are not options.
    names: Vec<&'a str>,
    /// Options that have no translation.
    skipped: Vec<String>,
    /// What `find -name` looks for.
    pattern: Option<&'a str>,
    /// An OpenVMS protection for `chmod`.
    protection: String,
    /// Everything after `find`.
    typed: String,
}

/// Splits a line into words, keeping quoted text together.
fn split_words(line: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut rest = line.trim_start_matches(' ');
    while !rest.is_empty() {
        let mut end = 0;
        while let Some(c) = rest[end..].chars().next().filter(|&c| c != ' ') {
            end += c.len_utf8();
            // A quote with no partner is an ordinary character.
            if let Some(close) = matches!(c, '"' | '\'').then(|| rest[end..].find(c)).flatten() {
                end += close + 1;
            }
        }
        words.push(&rest[..end]);
        rest = rest[end..].trim_start_matches(' ');
    }
    words
}

fn unquote(word: &str) -> &str {
    ['"', '\'']
        .into_iter()
        .find_map(|quote| word.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(word)
}

/// Whether there are pipes, redirects or the like outside quotes.
fn compound(line: &str) -> bool {
    let bare: String = split_words(line)
        .iter()
        .flat_map(|word| {
            let mut outside = Vec::new();
            let mut rest = *word;
            while let Some(c) = rest.chars().next() {
                rest = &rest[c.len_utf8()..];
                match matches!(c, '"' | '\'').then(|| rest.split_once(c)).flatten() {
                    Some((_, after)) => rest = after,
                    None => outside.push(c),
                }
            }
            outside.push(' ');
            outside
        })
        .collect();
    bare.contains(['|', ';', '&', '<', '>', '`']) || bare.contains("$(")
}

impl<'a> Command<'a> {
    fn new(name: &'a str) -> Self {
        Self { name, ..Self::default() }
    }

    fn has(&self, flag: char) -> bool {
        self.flags.contains(&flag)
    }

    /// Sorts the words after the command into names and options, and returns
    /// the entry to look up.
    fn read(&mut self, args: &[&'a str]) -> String {
        if self.name == "tar" {
            return self.read_tar(args);
        }
        let known = [book::vary(self.name), book::covered(self.name)].concat();
        let mut everyone = false;
        let mut args_left = args.iter().copied();
        while let Some(word) = args_left.next() {
            let option = word.strip_prefix('-').filter(|option| !option.is_empty());
            match (self.name, word) {
                ("ps", "aux" | "ax" | "-ef" | "-e" | "-A") => everyone = true,
                ("kill", "-9" | "-KILL" | "-SIGKILL") => self.flags.push('9'),
                ("head" | "tail" | "ping", "-n" | "-c" | "-i") if args_left.len() > 0 => {
                    let value = args_left.next().unwrap_or_default();
                    self.skipped.push(format!("{word} {value}"));
                }
                ("find", "-name") if args_left.len() > 0 => {
                    self.pattern = args_left.next().map(unquote);
                }
                ("find", _) if option.is_some() => self.skipped.push(word.to_owned()),
                _ if word.starts_with("--")
                    || option.is_some_and(|o| o.chars().all(|c| c.is_ascii_digit()))
                    || self.name == "chmod"
                        && option.is_some_and(|o| o.chars().all(|c| "Rvfc".contains(c))) =>
                {
                    self.skipped.push(word.to_owned());
                }
                _ => match option.filter(|_| self.name != "chmod") {
                    Some(letters) => {
                        for letter in letters.chars() {
                            if known.contains(letter) {
                                self.flags.push(letter);
                            } else {
                                self.skipped.push(format!("-{letter}"));
                            }
                        }
                    }
                    None => self.names.push(word),
                },
            }
        }
        if self.has('R') && matches!(self.name, "cp" | "rm") {
            self.flags.push('r');
        }
        if self.name == "find" {
            self.typed = if args.is_empty() { ".".to_owned() } else { args.join(" ") };
        }
        if self.name == "chmod"
            && let Some(key) = self.chmod_key()
        {
            return key.to_owned();
        }
        if everyone { "ps all".to_owned() } else { self.key_for_flags() }
    }

    /// Drops options from the end until the book has an entry.
    fn key_for_flags(&mut self) -> String {
        let mut letters: Vec<char> =
            book::vary(self.name).chars().filter(|&letter| self.has(letter)).collect();
        loop {
            let key = if letters.is_empty() {
                self.name.to_owned()
            } else {
                format!("{} -{}", self.name, String::from_iter(&letters))
            };
            if book::entry(&key).is_some() {
                return key;
            }
            match letters.pop() {
                Some(letter) => self.skipped.push(format!("-{letter}")),
                None => return key,
            }
        }
    }

    /// DOS and CP/M had no execute bit, only a read-only flag.
    fn chmod_key(&mut self) -> Option<&'static str> {
        let mode = *self.names.first()?;
        if let Some((who, what)) = mode.split_once('+')
            && who.chars().all(|c| "ugoa".contains(c))
        {
            if what.trim_start_matches(['r', 'w', 'X']).starts_with('x') {
                return Some("chmod +x");
            }
            if what == "w" {
                return Some("chmod +w");
            }
        }
        let octal = match mode.len() {
            3 => mode,
            4 => mode.strip_prefix('0')?,
            _ => return None,
        };
        let digits: Vec<u32> = octal.chars().filter_map(|c| c.to_digit(8)).collect();
        if digits.len() != 3 {
            return None;
        }
        self.protection = protection(&digits);
        Some(if digits[0] & 2 != 0 { "chmod =w" } else { "chmod =r" })
    }

    /// tar takes its options with or without a dash.
    fn read_tar(&mut self, args: &[&'a str]) -> String {
        let Some((mode, files)) = args.split_first() else { return String::new() };
        let mode = mode.strip_prefix('-').unwrap_or(mode);
        if !mode.contains('f') || !mode.contains(['x', 'c']) {
            return String::new();
        }
        let unknown = mode.chars().filter(|&c| !"xcfz".contains(c));
        self.skipped.extend(unknown.map(|c| format!("-{c}")));
        self.names.extend(files);
        let action = if mode.contains('x') { "x" } else { "c" };
        let gzip = if mode.contains('z') { "z" } else { "" };
        format!("tar {action}{gzip}")
    }

    fn stand_in(&self, i: usize) -> &str {
        if i == 1 && self.name == "grep" && self.has('r') {
            return ".";
        }
        book::stand_ins(self.name).split(' ').nth(i).unwrap_or_default()
    }

    /// The name typed at position `i`, counting from 0, or a stand-in.
    fn arg(&self, i: usize) -> &str {
        self.names.get(i).copied().unwrap_or_else(|| self.stand_in(i))
    }

    /// The names from position `i` on, or a stand-in.
    fn args_from(&self, i: usize) -> String {
        match self.names.get(i..) {
            Some(names) if !names.is_empty() => names.join(" "),
            _ if i == 0 => book::stand_ins(self.name).to_owned(),
            _ => self.stand_in(i).to_owned(),
        }
    }

    /// Fills in a template. `line` says which name `@e` and `@s` stand for.
    fn fill(&self, template: &str, line: usize) -> String {
        let mut parts = template.split('@');
        let mut out = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let mut rest = part.chars();
            match rest.next() {
                Some('0') => out += &self.typed,
                Some('1') => out += self.arg(0),
                Some('2') => out += self.arg(1),
                Some('*') => out += &self.args_from(0),
                Some('+') => out += &self.args_from(1),
                Some('e' | 's') => out += self.arg(line),
                Some('d') => match self.names.as_slice() {
                    [_, .., last] => out += last,
                    _ => out += self.stand_in(1),
                },
                Some('p') => out += &format!("\"{}\"", unquote(self.arg(0))),
                Some('n') => out += self.pattern.unwrap_or("*.*"),
                Some('v') => out += &self.protection,
                // Not a placeholder, as in @SYS$SYSTEM.
                _ => {
                    out.push('@');
                    rest = part.chars();
                }
            }
            out += rest.as_str();
        }
        out.trim_end_matches(' ').to_owned()
    }

    /// How many lines a template takes.
    fn lines(&self, template: &str) -> usize {
        match self.names.len() {
            names if names > 1 && template.contains("@e") => names,
            names if names > 2 && template.contains("@s") => names - 1,
            _ => 1,
        }
    }

    fn table(&self, entry: Entry, colors: Colors) -> String {
        let Colors { bold, dim, yellow, reset, .. } = colors;
        let mut out = "\n".to_owned();
        for (system, template) in SYSTEMS.into_iter().zip(entry) {
            for line in 0..self.lines(template) {
                let label = if line == 0 { system } else { "" };
                let text = if template == "-" {
                    format!("{dim}(nothing like it){reset}")
                } else {
                    format!("{bold}{}{reset}", self.fill(template, line))
                };
                out += &format!("  {yellow}{label:<12}{reset}{text}\n");
            }
        }
        out + "\n"
    }
}

/// An octal mode such as 750 as OpenVMS protection, `(O:RWED,G:RE,W)`.
fn protection(digits: &[u32]) -> String {
    let classes: Vec<String> = ['O', 'G', 'W']
        .into_iter()
        .zip(digits)
        .map(|(class, &digit)| {
            let rights: String = [(4, 'R'), (2, 'W'), (1, 'E'), (2, 'D')]
                .into_iter()
                .filter_map(|(bit, right)| (digit & bit != 0).then_some(right))
                .collect();
            if rights.is_empty() { class.to_string() } else { format!("{class}:{rights}") }
        })
        .collect();
    format!("({})", classes.join(","))
}

/// What to show for a line typed at the translator.
pub fn translate(line: &str, colors: Colors) -> String {
    let Colors { dim, reset, .. } = colors;
    let note = |text: &str| format!("{dim}{text}{reset}\n");
    let line = line.replace(|c: char| c.is_ascii_control(), " ");
    if compound(&line) {
        return "One command at a time, without pipes or redirects.\n".to_owned();
    }

    let words = split_words(&line);
    let (sudo, words) = match words.as_slice() {
        ["sudo", rest @ ..] if !rest.is_empty() => (true, rest),
        all => (false, all),
    };
    let Some((&first, mut args)) = words.split_first() else { return String::new() };
    let mut name = first.rsplit('/').next().unwrap_or(first);
    let mut long = false;
    match (name, args.first()) {
        ("less", _) => name = "more",
        ("ll", _) => (name, long) = ("ls", true),
        ("ip", Some(&("a" | "addr" | "address"))) => (name, args) = ("ifconfig", &args[1..]),
        _ => {}
    }
    let mut command = Command::new(name);
    command.flags.extend(long.then_some('l'));

    let key = command.read(args);
    let Some(entry) = book::entry(&key) else {
        return format!("Not in the book: {line}\n")
            + &note("Try: ls cp mv rm cat grep find ps kill top df du free")
            + &note("     tar ping chmod uname man, and other everyday ones");
    };

    let mut out = command.table(entry, colors);
    if sudo {
        out += &note("None of these had sudo: log in as root or an administrator.");
    }
    if !command.skipped.is_empty() {
        out += &note(&format!("Options not translated: {}", command.skipped.join(" ")));
    }
    if command.names.iter().any(|name| name.contains('/') || name.starts_with("..")) {
        out += &note("Paths are shown as typed; each system wrote them its own way.");
    }
    out
}
