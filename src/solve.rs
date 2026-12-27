//! Solves linear and quadratic equations in x.

use crate::term::{Colors, Result, Term};

/// The longest equation that is read, which also limits how deep brackets can nest.
const LONGEST: usize = 200;

pub fn menu(term: &Term) -> Result {
    let Colors { bold, dim, green, red, reset, .. } = term.colors;
    term.clear()?;
    term.line(&format!("{bold}{green}Solve for x{reset}"))?;
    term.line("Type a linear or quadratic equation.")?;
    loop {
        term.line(&format!("\n{dim}for example: 5x - 1 = 14, or b to go back{reset}"))?;
        term.prompt("❯")?;
        match term.read_line()?.as_str() {
            "" => {}
            "b" | "B" | "q" | "Q" => return Ok(()),
            line => match solve(line) {
                Ok(answer) => term.line(&format!("{bold}{answer}{reset}"))?,
                Err(problem) => term.line(&format!("{red}{problem}{reset}"))?,
            },
        }
    }
}

/// The answer to an equation, or why there is none to give.
fn solve(equation: &str) -> std::result::Result<String, String> {
    if equation.chars().count() > LONGEST {
        return Err(format!("That is too long. The limit is {LONGEST} characters."));
    }
    let Some((left, right)) = equation.split_once('=').filter(|(_, right)| !right.contains('='))
    else {
        return Err("An equation needs one = sign.".to_owned());
    };
    let difference = Parser::side(left)?.add(Parser::side(right)?.negate())?;
    if !equation.contains(['x', 'X']) {
        return Err("There is no x to solve for.".to_owned());
    }
    let Poly([c, b, a]) = difference;
    Ok(if a != 0.0 {
        quadratic(a, b, c)?
    } else if b != 0.0 {
        format!("x {}", equals(finite(-c / b)?))
    } else if c != 0.0 {
        "No value of x works.".to_owned()
    } else {
        "Every value of x works.".to_owned()
    })
}

/// Solves ax² + bx + c = 0, where a is not zero.
fn quadratic(a: f64, b: f64, c: f64) -> std::result::Result<String, String> {
    let discriminant = finite(sum(b * b, -4.0 * a * c))?;
    if discriminant < 0.0 {
        return Ok("No real value of x works.".to_owned());
    }
    if discriminant == 0.0 {
        return Ok(format!("x {}", equals(finite(-b / (2.0 * a))?)));
    }
    // Adding numbers of the same sign keeps the small root accurate.
    let q = -(b + discriminant.sqrt().copysign(b)) / 2.0;
    let (first, second) = (finite(q / a)?, finite(c / q)?);
    Ok(format!("x {} or x {}", equals(first.min(second)), equals(first.max(second))))
}

/// Adds, taking what is left over from rounding to be zero.
fn sum(a: f64, b: f64) -> f64 {
    let total = a + b;
    if total.abs() <= 16.0 * f64::EPSILON * a.abs().max(b.abs()) { 0.0 } else { total }
}

fn finite(number: f64) -> std::result::Result<f64, String> {
    if number.is_finite() { Ok(number) } else { Err("Those numbers are too big.".to_owned()) }
}

/// "= 3", or "≈ 0.3333333333" when ten digits are not the whole number.
fn equals(number: f64) -> String {
    let short: f64 = format!("{number:.9e}").parse().unwrap_or(number);
    let sign = if (short - number).abs() <= 1e-14 * number.abs() { '=' } else { '≈' };
    // Adding zero turns -0 into 0.
    format!("{sign} {}", short + 0.0)
}

/// c + bx + ax², kept as [c, b, a].
#[derive(Clone, Copy)]
struct Poly([f64; 3]);

impl Poly {
    fn number(value: f64) -> Self {
        Self([value, 0.0, 0.0])
    }

    /// The value, if there is no x in this.
    fn constant(self) -> Option<f64> {
        let Self([c, b, a]) = self;
        (b == 0.0 && a == 0.0).then_some(c)
    }

    fn negate(self) -> Self {
        Self(self.0.map(|n| -n))
    }

    fn add(self, other: Self) -> std::result::Result<Self, String> {
        let mut total = self.0;
        for (n, more) in total.iter_mut().zip(other.0) {
            *n = finite(sum(*n, more))?;
        }
        Ok(Self(total))
    }

    fn multiply(self, other: Self) -> std::result::Result<Self, String> {
        let mut product = Self::number(0.0);
        for (i, a) in self.0.into_iter().enumerate() {
            for (j, b) in other.0.into_iter().enumerate() {
                if a == 0.0 || b == 0.0 {
                    continue;
                }
                let n = product.0.get_mut(i + j).ok_or("I can only go up to x^2.")?;
                *n = finite(sum(*n, a * b))?;
            }
        }
        Ok(product)
    }

    fn divide(self, other: Self) -> std::result::Result<Self, String> {
        let by = other.constant().ok_or("I cannot divide by x.")?;
        if by == 0.0 {
            return Err("I cannot divide by zero.".to_owned());
        }
        let mut quotient = self.0;
        for n in &mut quotient {
            *n = finite(*n / by)?;
        }
        Ok(Self(quotient))
    }

    fn power(self, other: Self) -> std::result::Result<Self, String> {
        let exponent = other.constant().ok_or("I cannot solve with x in an exponent.")?;
        if let Some(base) = self.constant() {
            let value = base.powf(exponent);
            return if value.is_finite() {
                Ok(Self::number(value))
            } else {
                Err(format!("I cannot work out {base}^{exponent}."))
            };
        }
        if exponent == 0.0 {
            Ok(Self::number(1.0))
        } else if exponent == 1.0 {
            Ok(self)
        } else if exponent == 2.0 {
            self.multiply(self)
        } else {
            Err("I can only raise x to the power 0, 1 or 2.".to_owned())
        }
    }
}

/// Reads one side of an equation.
struct Parser<'a> {
    rest: &'a str,
}

impl Parser<'_> {
    fn side(text: &str) -> std::result::Result<Poly, String> {
        let mut parser = Parser { rest: text };
        let value = parser.terms()?;
        match parser.peek() {
            None => Ok(value),
            Some(c) => Err(format!("I did not expect '{c}'.")),
        }
    }

    /// The next character that is not a space.
    fn peek(&mut self) -> Option<char> {
        self.rest = self.rest.trim_start();
        self.rest.chars().next()
    }

    fn take(&mut self, wanted: char) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.rest = &self.rest[wanted.len_utf8()..];
        }
        found
    }

    fn terms(&mut self) -> std::result::Result<Poly, String> {
        let mut total = self.factors()?;
        loop {
            if self.take('+') {
                total = total.add(self.factors()?)?;
            } else if self.take('-') {
                total = total.add(self.factors()?.negate())?;
            } else {
                return Ok(total);
            }
        }
    }

    fn factors(&mut self) -> std::result::Result<Poly, String> {
        let mut product = self.signed()?;
        loop {
            if self.take('*') {
                product = product.multiply(self.signed()?)?;
            } else if self.take('/') {
                product = product.divide(self.signed()?)?;
            } else if matches!(self.peek(), Some('x' | 'X' | '(')) {
                // As in 5x or 2(x + 1).
                product = product.multiply(self.power()?)?;
            } else {
                return Ok(product);
            }
        }
    }

    /// A minus sign applies after a power, so -x^2 is -(x^2).
    fn signed(&mut self) -> std::result::Result<Poly, String> {
        if self.take('-') {
            Ok(self.signed()?.negate())
        } else if self.take('+') {
            self.signed()
        } else {
            self.power()
        }
    }

    fn power(&mut self) -> std::result::Result<Poly, String> {
        let base = self.value()?;
        if self.take('^') { base.power(self.signed()?) } else { Ok(base) }
    }

    /// A number, x, or something in brackets.
    fn value(&mut self) -> std::result::Result<Poly, String> {
        if self.take('x') || self.take('X') {
            return Ok(Poly([0.0, 1.0, 0.0]));
        }
        if self.take('(') {
            let inside = self.terms()?;
            return if self.take(')') { Ok(inside) } else { Err("A ) is missing.".to_owned()) };
        }
        let Some(first) = self.peek() else {
            return Err("Something is missing.".to_owned());
        };
        let end = self.rest.find(|c: char| !c.is_ascii_digit() && c != '.');
        let (digits, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
        if digits.is_empty() {
            return Err(format!("I did not expect '{first}'."));
        }
        let number = digits.parse().map_err(|_| format!("'{digits}' is not a number."))?;
        self.rest = rest;
        Ok(Poly::number(finite(number)?))
    }
}

#[cfg(test)]
mod tests {
    use super::{LONGEST, solve};

    fn answers(cases: &[(&str, &str)]) {
        for &(equation, expected) in cases {
            let got = solve(equation).unwrap_or_else(|problem| problem);
            assert_eq!(got, expected, "{equation}");
        }
    }

    #[test]
    fn linear() {
        answers(&[
            ("5x - 1 = 14", "x = 3"),
            ("14=5X-1", "x = 3"),
            ("2(x + 1) = 3x - 4", "x = 6"),
            ("x/4 + 1.5 = .5", "x = -4"),
            ("-x = 0", "x = 0"),
            ("3x = 1", "x ≈ 0.3333333333"),
            ("1/2x = 3", "x = 6"),
            ("0.1x = 0.3", "x = 3"),
            ("x + 1000000000000 = 1000000000001", "x = 1"),
        ]);
    }

    #[test]
    fn quadratic() {
        answers(&[
            ("x^2 = 4", "x = -2 or x = 2"),
            ("(x - 1)(x - 3) = 0", "x = 1 or x = 3"),
            ("x*x + 2x + 1 = 0", "x = -1"),
            ("(x - 0.1)^2 = 0", "x = 0.1"),
            ("-x^2 + 9 = 0", "x = -3 or x = 3"),
            ("x^2 = 2", "x ≈ -1.414213562 or x ≈ 1.414213562"),
            ("x^2 + 1 = 0", "No real value of x works."),
        ]);
    }

    #[test]
    fn every_x_or_none() {
        answers(&[
            ("x + 1 = x + 2", "No value of x works."),
            ("2(x + 1) = 2x + 2", "Every value of x works."),
            ("0.1x + 0.2x = 0.3x", "Every value of x works."),
        ]);
    }

    #[test]
    fn refused() {
        answers(&[
            ("5x - 1", "An equation needs one = sign."),
            ("x = 1 = 2", "An equation needs one = sign."),
            ("2 + 2 = 4", "There is no x to solve for."),
            ("y + 1 = 2", "I did not expect 'y'."),
            ("2 3 = x", "I did not expect '3'."),
            ("x + = 2", "Something is missing."),
            ("(x + 1 = 2", "A ) is missing."),
            ("x) = 2", "I did not expect ')'."),
            ("1.2.3 = x", "'1.2.3' is not a number."),
            ("x^3 = 8", "I can only raise x to the power 0, 1 or 2."),
            ("x * x^2 = 8", "I can only go up to x^2."),
            ("2^x = 8", "I cannot solve with x in an exponent."),
            ("1/x = 2", "I cannot divide by x."),
            ("x/0 = 2", "I cannot divide by zero."),
            ("x = 9^999", "I cannot work out 9^999."),
        ]);
        let deep = "(".repeat(LONGEST) + "x = 1";
        assert!(solve(&deep).is_err_and(|problem| problem.starts_with("That is too long.")));
    }
}
