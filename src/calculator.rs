//! A two-operand, checked integer calculator with a fixed-size ASCII input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalcError {
    Empty,
    Syntax,
    NumberTooLarge,
    DivideByZero,
    Overflow,
}

impl CalcError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => "Enter an expression",
            Self::Syntax => "Expected number, operator, number",
            Self::NumberTooLarge => "Number is too large",
            Self::DivideByZero => "Cannot divide by zero",
            Self::Overflow => "Result exceeds i32 range",
        }
    }
}

fn number(token: &str) -> Result<i32, CalcError> {
    let digits = token.trim_matches(' ').as_bytes();
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err(CalcError::Syntax);
    }
    digits.iter().try_fold(0i32, |n, &digit| {
        n.checked_mul(10)
            .and_then(|v| v.checked_add(i32::from(digit - b'0')))
            .ok_or(CalcError::NumberTooLarge)
    })
}

pub fn evaluate(input: &str) -> Result<i32, CalcError> {
    if input.trim_matches(' ').is_empty() {
        return Err(CalcError::Empty);
    }
    let at = input.find(|ch| matches!(ch, '+' | '-' | '*' | '/')).ok_or(CalcError::Syntax)?;
    let left = number(&input[..at])?;
    let right = number(&input[at + 1..])?;
    match input.as_bytes()[at] {
        b'+' => left.checked_add(right),
        b'-' => left.checked_sub(right),
        b'*' => left.checked_mul(right),
        b'/' if right == 0 => return Err(CalcError::DivideByZero),
        b'/' => left.checked_div(right),
        _ => return Err(CalcError::Syntax),
    }.ok_or(CalcError::Overflow)
}

pub struct Calculator {
    bytes: [u8; 24],
    len: usize,
    answer: Option<Result<i32, CalcError>>,
}

impl Calculator {
    pub fn new() -> Self {
        Self { bytes: [0; 24], len: 0, answer: None }
    }

    pub fn input(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).expect("ASCII calculator input")
    }

    pub fn answer(&self) -> Option<Result<i32, CalcError>> {
        self.answer
    }

    pub fn push(&mut self, byte: u8) -> bool {
        if !matches!(byte, b'0'..=b'9' | b' ' | b'+' | b'-' | b'*' | b'/') {
            return false;
        }
        if self.answer.is_some() {
            if !byte.is_ascii_digit() { return false; }
            self.len = 0;
            self.answer = None;
        }
        if self.len == self.bytes.len() { return false; }
        self.bytes[self.len] = byte;
        self.len += 1;
        true
    }

    pub fn backspace(&mut self) -> bool {
        if self.len == 0 { return false; }
        self.len -= 1;
        self.answer = None;
        true
    }

    pub fn enter(&mut self) {
        self.answer = Some(evaluate(self.input()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test_case]
    fn arithmetic_is_checked_and_requires_exactly_two_decimal_operands() {
        for &(expr, n) in &[
            ("12+30", 42), ("3-8", -5), ("6*7", 42), ("7/2", 3),
            ("  0012   +   030 ", 42), ("2147483647+0", i32::MAX),
            ("0-2147483647", -i32::MAX), ("0/2", 0),
        ] {
            assert_eq!(evaluate(expr), Ok(n), "{}", expr);
        }
        for &expr in &["2++3", "2+", "+3", "-2+3", "1 + -3", "1 2+3", "1+2 3",
                       "2+3*4", "1.5+2", "1\t+2", "2+z", "(2+3)", "23"] {
            assert_eq!(evaluate(expr), Err(CalcError::Syntax), "{}", expr);
        }
        assert_eq!(evaluate("  "), Err(CalcError::Empty));
        assert_eq!(evaluate("1/0"), Err(CalcError::DivideByZero));
        assert_eq!(evaluate("2147483648+0"), Err(CalcError::NumberTooLarge));
        assert_eq!(evaluate("1+999999999999999999999"), Err(CalcError::NumberTooLarge));
        assert_eq!(evaluate("2147483647+1"), Err(CalcError::Overflow));
        assert_eq!(evaluate("46341*46341"), Err(CalcError::Overflow));
    }

    #[test_case]
    fn input_is_bounded_editable_and_reusable_after_every_answer() {
        let mut c = Calculator::new();
        assert!(!c.backspace());
        assert!(!c.push(b'x'));
        for _ in 0..24 { assert!(c.push(b'9')); }
        assert!(!c.push(b'1'));
        assert_eq!(c.input(), "999999999999999999999999");
        assert!(c.backspace());
        assert!(c.push(b'2'));
        assert!(c.input().ends_with("92"));
        for malformed in ["", "1/0", "2++3", "2147483648+1", "2147483647+1"].iter() {
            let mut c = Calculator::new();
            for byte in malformed.bytes() { c.push(byte); }
            c.enter();
            assert!(c.answer().unwrap().is_err());
            for byte in b"6*7" { c.push(*byte); }
            c.enter();
            assert_eq!(c.answer(), Some(Ok(42)));
            c.push(b'2');
            assert_eq!(c.input(), "2");
            assert_eq!(c.answer(), None);
        }
        let mut c = Calculator::new();
        for byte in b"1/0" { c.push(*byte); }
        c.enter();
        assert!(c.backspace());
        assert_eq!(c.input(), "1/");
        assert_eq!(c.answer(), None);
        c.push(b'1');
        c.enter();
        assert_eq!(c.answer(), Some(Ok(1)));
    }
}
