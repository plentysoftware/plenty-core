//! The trial calculator's maths (trial/SPEC.md): keys in, the sum and the answer out. Shared by the Slint, egui and
//! Dioxus trial apps, so the trial compares only their screens. Trial code: it never ships.

/// A key on the keypad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// 0 to 9.
    Digit(u8),
    /// The decimal point.
    Point,
    /// + − × ÷
    Op(char),
    /// %
    Percent,
    /// ( or ), whichever fits.
    Brackets,
    /// ⌫
    Delete,
    /// AC
    Clear,
    /// =
    Equals,
}

/// The keypad, row by row: (what it shows, what TalkBack says, the key).
pub const KEYPAD: [[(&str, &str, Key); 4]; 5] = [
    [
        ("AC", "Clear", Key::Clear),
        ("( )", "Brackets", Key::Brackets),
        ("%", "Percent", Key::Percent),
        ("÷", "Divide", Key::Op('÷')),
    ],
    [
        ("7", "7", Key::Digit(7)),
        ("8", "8", Key::Digit(8)),
        ("9", "9", Key::Digit(9)),
        ("×", "Times", Key::Op('×')),
    ],
    [
        ("4", "4", Key::Digit(4)),
        ("5", "5", Key::Digit(5)),
        ("6", "6", Key::Digit(6)),
        ("−", "Minus", Key::Op('−')),
    ],
    [
        ("1", "1", Key::Digit(1)),
        ("2", "2", Key::Digit(2)),
        ("3", "3", Key::Digit(3)),
        ("+", "Plus", Key::Op('+')),
    ],
    [
        ("0", "0", Key::Digit(0)),
        (".", "Point", Key::Point),
        ("⌫", "Delete", Key::Delete),
        ("=", "Equals", Key::Equals),
    ],
];

/// What went wrong, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The sum isn't finished yet (no words: nothing is shown).
    Unfinished,
    /// Dividing by zero.
    DivideByZero,
    /// Too big to show.
    TooBig,
}

impl Problem {
    /// The words to show, if any.
    pub fn words(&self) -> Option<&'static str> {
        match self {
            Problem::Unfinished => None,
            Problem::DivideByZero => Some("Can't divide by zero"),
            Problem::TooBig => Some("That's too big to show"),
        }
    }
}

/// The calculator: the sum being typed, and how many decimal places to show.
#[derive(Debug, Clone, Default)]
pub struct Calc {
    sum: String,
    /// Decimal places shown (0 to 10).
    pub places: u8,
    done: bool,
}

impl Calc {
    /// A new calculator showing up to [`places`] decimal places.
    pub fn new(places: u8) -> Self {
        Calc {
            sum: String::new(),
            places: places.min(10),
            done: false,
        }
    }

    /// The sum as typed.
    pub fn sum(&self) -> &str {
        &self.sum
    }

    /// Puts an answer back (from History).
    pub fn set(&mut self, answer: &str) {
        self.sum = answer.to_string();
        self.done = true;
    }

    /// Presses a key.
    pub fn press(&mut self, key: Key) {
        match key {
            Key::Clear => {
                self.sum.clear();
                self.done = false;
            }
            Key::Delete => {
                self.sum.pop();
                self.done = false;
            }
            Key::Equals => {
                if let Ok(v) = evaluate(&self.sum) {
                    self.sum = format(v, self.places);
                    self.done = true;
                }
            }
            Key::Digit(d) => {
                if self.done {
                    self.sum.clear();
                    self.done = false;
                }
                self.sum.push(char::from(b'0' + d.min(9)));
            }
            Key::Point => {
                if self.done {
                    self.sum.clear();
                    self.done = false;
                }
                let last_number = self
                    .sum
                    .rsplit(|c: char| !(c.is_ascii_digit() || c == '.'))
                    .next()
                    .unwrap_or("");
                if !last_number.contains('.') {
                    if last_number.is_empty() {
                        self.sum.push('0');
                    }
                    self.sum.push('.');
                }
            }
            Key::Op(op) => {
                self.done = false;
                if self.sum.ends_with(['+', '−', '×', '÷']) {
                    self.sum.pop();
                }
                if !self.sum.is_empty() || op == '−' {
                    self.sum.push(op);
                }
            }
            Key::Percent => {
                self.done = false;
                if self.sum.ends_with(|c: char| c.is_ascii_digit() || c == ')') {
                    self.sum.push('%');
                }
            }
            Key::Brackets => {
                self.done = false;
                let open = self.sum.matches('(').count() > self.sum.matches(')').count();
                let after_value = self
                    .sum
                    .ends_with(|c: char| c.is_ascii_digit() || c == ')' || c == '%');
                self.sum.push(if open && after_value { ')' } else { '(' });
            }
        }
    }

    /// The answer as you type, or the problem in plain words, or nothing yet.
    pub fn answer(&self) -> String {
        match evaluate(&self.sum) {
            Ok(v) => format(v, self.places),
            Err(p) => p.words().unwrap_or("").to_string(),
        }
    }
}

/// Works out a sum written with + − × ÷ % and brackets. Unclosed brackets are closed at the end.
pub fn evaluate(sum: &str) -> Result<f64, Problem> {
    let chars: Vec<char> = sum.chars().collect();
    let mut p = Parser { s: &chars, i: 0 };
    let v = p.expr()?;
    if p.i != chars.len() {
        return Err(Problem::Unfinished);
    }
    if !v.is_finite() || v.abs() >= 1e15 {
        return Err(Problem::TooBig);
    }
    Ok(v)
}

struct Parser<'a> {
    s: &'a [char],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn expr(&mut self) -> Result<f64, Problem> {
        let mut v = self.term()?;
        while let Some(op @ ('+' | '−')) = self.peek() {
            self.i += 1;
            let start = self.i;
            let mut r = self.term()?;
            // "200 + 10%" means 200 plus 10% of 200
            if self.s.get(self.i.wrapping_sub(1)) == Some(&'%')
                && self.i > start
                && !self.s.get(start..self.i).unwrap_or(&[]).contains(&'(')
            {
                r *= v;
            }
            v = if op == '+' { v + r } else { v - r };
        }
        Ok(v)
    }
    fn term(&mut self) -> Result<f64, Problem> {
        let mut v = self.factor()?;
        while let Some(op @ ('×' | '÷')) = self.peek() {
            self.i += 1;
            let r = self.factor()?;
            if op == '÷' && r == 0.0 {
                return Err(Problem::DivideByZero);
            }
            v = if op == '×' { v * r } else { v / r };
        }
        Ok(v)
    }
    fn factor(&mut self) -> Result<f64, Problem> {
        let mut v = match self.peek() {
            Some('−') => {
                self.i += 1;
                -self.factor()?
            }
            Some('(') => {
                self.i += 1;
                let v = self.expr()?;
                if self.peek() == Some(')') {
                    self.i += 1;
                }
                v
            }
            Some(c) if c.is_ascii_digit() || c == '.' => {
                let start = self.i;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                    self.i += 1;
                }
                let text: String = self.s.get(start..self.i).unwrap_or(&[]).iter().collect();
                text.parse::<f64>().map_err(|_| Problem::Unfinished)?
            }
            _ => return Err(Problem::Unfinished),
        };
        while self.peek() == Some('%') {
            self.i += 1;
            v /= 100.0;
        }
        Ok(v)
    }
}

/// An answer with up to `places` decimal places, without trailing zeros.
pub fn format(v: f64, places: u8) -> String {
    let s = format!("{:.*}", usize::from(places.min(10)), v);
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    if s == "-0" {
        "0".to_string()
    } else {
        s.replace('-', "−")
    }
}

/// The trial's History: `n` past sums and their answers, the same every time.
pub fn history(n: usize) -> Vec<(String, String)> {
    let ops = ['+', '−', '×', '÷'];
    (1..=n)
        .map(|i| {
            let a = (i * 7) % 97 + 1;
            let b = (i * 13) % 89 + 1;
            let op = ops.get(i % 4).copied().unwrap_or('+');
            let sum = format!("{a} {op} {b}");
            let answer = evaluate(&format!("{a}{op}{b}"))
                .map(|v| format(v, 4))
                .unwrap_or_default();
            (sum, format!("= {answer}"))
        })
        .collect()
}

/// Whether a typed number of decimal places is allowed: the words to show under the box if not.
pub fn check_places(text: &str) -> Result<u8, &'static str> {
    match text.trim().parse::<u8>() {
        Ok(n) if n <= 10 => Ok(n),
        Ok(_) => Err("Choose a number from 0 to 10."),
        Err(_) if text.trim().is_empty() => Err("Type a number from 0 to 10."),
        Err(_) => Err("That isn't a whole number. Use 0 to 10."),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn typed(keys: &str) -> Calc {
        let mut c = Calc::new(10);
        for ch in keys.chars() {
            c.press(match ch {
                '0'..='9' => Key::Digit(ch as u8 - b'0'),
                '.' => Key::Point,
                '%' => Key::Percent,
                '(' | ')' => Key::Brackets,
                'C' => Key::Clear,
                '<' => Key::Delete,
                '=' => Key::Equals,
                op => Key::Op(op),
            });
        }
        c
    }

    #[test]
    fn sums() {
        assert_eq!(typed("200+10%").answer(), "220");
        assert_eq!(typed("2+3×4").answer(), "14");
        assert_eq!(typed("(2+3)×4").answer(), "20");
        assert_eq!(typed("1÷3").answer(), "0.3333333333");
        assert_eq!(typed("0.1+0.2").answer(), "0.3");
        assert_eq!(typed("5−8").answer(), "−3");
        assert_eq!(typed("50%").answer(), "0.5");
    }

    #[test]
    fn problems_have_plain_words() {
        assert_eq!(typed("1÷0").answer(), "Can't divide by zero");
        assert_eq!(typed("2+").answer(), "");
        assert_eq!(
            typed("99999999×99999999").answer(),
            "That's too big to show"
        );
    }

    #[test]
    fn keys() {
        assert_eq!(typed("12<").sum(), "1");
        assert_eq!(typed("12C").sum(), "");
        assert_eq!(typed("2+×3").sum(), "2×3");
        assert_eq!(typed("1..5").sum(), "1.5");
        assert_eq!(typed(".5").sum(), "0.5");
        let mut c = typed("2×3=");
        assert_eq!(c.sum(), "6");
        c.press(Key::Digit(4));
        assert_eq!(c.sum(), "4");
    }

    #[test]
    fn history_and_places() {
        let h = history(5000);
        assert_eq!(h.len(), 5000);
        assert_eq!(h[0], ("8 − 14".to_string(), "= −6".to_string()));
        assert_eq!(check_places("4"), Ok(4));
        assert!(check_places("11").is_err());
        assert!(check_places("x").is_err());
        assert!(check_places("").is_err());
        assert_eq!(format(2.0 / 3.0, 2), "0.67");
    }

    #[test]
    fn nothing_typed_never_panics() {
        for s in ["", "(", ")", "%", "−", "((((", "1(2", ".", "÷", "1%%%"] {
            let _ = evaluate(s);
        }
    }
}
