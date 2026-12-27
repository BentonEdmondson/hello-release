//! A small JSON reader, for what the Hacker News API sends.

use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Self::Object(members) => members.iter().find(|(name, _)| name == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    /// The number, if it is a whole one that is not negative.
    pub fn as_u64(&self) -> Option<u64> {
        match *self {
            Self::Number(n) if n >= 0.0 && n.fract() == 0.0 => Some(n as u64),
            _ => None,
        }
    }

    pub fn as_array(&self) -> &[Value] {
        match self {
            Self::Array(items) => items,
            _ => &[],
        }
    }
}

/// How deeply arrays and objects may nest, so that hostile input cannot
/// overflow the stack.
const MAX_DEPTH: u32 = 32;

/// `None` if the text is not one JSON value.
pub fn parse(text: &str) -> Option<Value> {
    let mut parser = Parser { chars: text.chars().peekable() };
    let value = parser.value(0)?;
    parser.skip_blanks();
    parser.chars.next().is_none().then_some(value)
}

struct Parser<'a> {
    chars: Peekable<Chars<'a>>,
}

impl Parser<'_> {
    fn skip_blanks(&mut self) {
        while self.chars.next_if(|c| matches!(c, ' ' | '\t' | '\r' | '\n')).is_some() {}
    }

    /// Takes the next character after any blanks if it is `wanted`.
    fn eat(&mut self, wanted: char) -> bool {
        self.skip_blanks();
        self.chars.next_if_eq(&wanted).is_some()
    }

    /// Fails unless the next character is `wanted`.
    fn expect(&mut self, wanted: char) -> Option<()> {
        self.eat(wanted).then_some(())
    }

    fn value(&mut self, depth: u32) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.skip_blanks();
        match *self.chars.peek()? {
            '"' => self.string().map(Value::String),
            '[' => {
                self.chars.next();
                let mut items = Vec::new();
                if !self.eat(']') {
                    loop {
                        items.push(self.value(depth + 1)?);
                        if self.eat(']') {
                            break;
                        }
                        self.expect(',')?;
                    }
                }
                Some(Value::Array(items))
            }
            '{' => {
                self.chars.next();
                let mut members = Vec::new();
                if !self.eat('}') {
                    loop {
                        self.skip_blanks();
                        let name = self.string()?;
                        self.expect(':')?;
                        members.push((name, self.value(depth + 1)?));
                        if self.eat('}') {
                            break;
                        }
                        self.expect(',')?;
                    }
                }
                Some(Value::Object(members))
            }
            _ => self.word(),
        }
    }

    /// `null`, `true`, `false` or a number.
    fn word(&mut self) -> Option<Value> {
        let mut word = String::new();
        while let Some(c) = self.chars.next_if(|&c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        {
            word.push(c);
        }
        match word.as_str() {
            "null" => Some(Value::Null),
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            number => number.parse().ok().map(Value::Number),
        }
    }

    fn string(&mut self) -> Option<String> {
        self.chars.next_if_eq(&'"')?;
        let mut text = String::new();
        loop {
            match self.chars.next()? {
                '"' => return Some(text),
                '\\' => text.push(match self.chars.next()? {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    'b' => '\x08',
                    'f' => '\x0c',
                    'u' => self.unicode()?,
                    other => other,
                }),
                other => text.push(other),
            }
        }
    }

    /// The rest of a `\u` escape, joining the two halves of a surrogate pair.
    fn unicode(&mut self) -> Option<char> {
        let mut code = self.hex()?;
        if (0xd800..0xdc00).contains(&code) {
            self.chars.next_if_eq(&'\\')?;
            self.chars.next_if_eq(&'u')?;
            let low = self.hex()?.checked_sub(0xdc00).filter(|&low| low < 0x400)?;
            code = 0x10000 + ((code - 0xd800) << 10) + low;
        }
        Some(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    fn hex(&mut self) -> Option<u32> {
        (0..4).try_fold(0, |code, _| Some(code * 16 + self.chars.next()?.to_digit(16)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_values() {
        let value = parse(r#" {"a":[1,true,null],"b":"é😀\n"} "#);
        let value = value.unwrap();
        assert_eq!(value.get("a").unwrap().as_array().len(), 3);
        assert_eq!(value.get("b").and_then(Value::as_str), Some("é😀\n"));
    }

    #[test]
    fn rejects_what_is_not_json() {
        for text in ["", "{", "[1,]", "1 2", "\"open", &"[".repeat(100_000)] {
            assert_eq!(parse(text), None, "{:.20}", text);
        }
    }
}
