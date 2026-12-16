//! Integer expressions for `eval`: 32-bit signed arithmetic that wraps, with
//! C's operators plus `**`.

/// Why an expression has no value. The text is what m4 reports, before the
/// colon and the expression.
#[derive(Debug, PartialEq)]
pub(crate) enum EvalError {
    MissingParen,
    Syntax,
    BadInput,
    ExcessInput,
    InvalidOperator,
    DivideByZero,
    ModuloByZero,
    NegativeExponent,
    InvalidNumber,
    TooDeep,
}

impl EvalError {
    pub(crate) fn message(&self) -> &'static str {
        match self {
            EvalError::MissingParen => "bad expression in eval (missing right parenthesis)",
            EvalError::Syntax => "bad expression in eval",
            EvalError::BadInput => "bad expression in eval (bad input)",
            EvalError::ExcessInput => "bad expression in eval (excess input)",
            EvalError::InvalidOperator => "invalid operator in eval",
            EvalError::DivideByZero => "divide by zero in eval",
            EvalError::ModuloByZero => "modulo by zero in eval",
            EvalError::NegativeExponent => "negative exponent in eval",
            EvalError::InvalidNumber => "invalid number in eval",
            EvalError::TooDeep => "bad expression in eval (nested too deeply)",
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Tok {
    Num(i32),
    Plus,
    Minus,
    Exp,
    Times,
    Divide,
    Modulo,
    /// `=`: accepted as `==`, with a warning
    Assign,
    Eq,
    NotEq,
    Gt,
    GtEq,
    Lt,
    LtEq,
    LShift,
    RShift,
    LNot,
    LAnd,
    LOr,
    Not,
    And,
    Or,
    Xor,
    LeftP,
    RightP,
    Eof,
    BadOp,
    Error,
    /// digits that do not make a number: `09`, `0x`, `0r37:1`
    BadNumber,
}

struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
    /// how many times `=` was used for equality
    assign_seen: u32,
    /// The first arithmetic error (division by zero, negative exponent).
    /// The expression is parsed to its end all the same: a syntax error
    /// further on is what gets reported.
    arith: Option<EvalError>,
    /// Inside the side of `||` or `&&` that the other side has decided:
    /// arithmetic errors there do not count.
    dead: u32,
    /// Open parentheses.
    depth: u32,
}

/// How deep parentheses may nest; the parser recurses once per level.
const MAX_NESTING: u32 = 500;

type R = Result<i32, EvalError>;

impl<'a> Parser<'a> {
    fn lex(&mut self) -> Tok {
        while self.pos < self.s.len() && crate::engine::is_space(self.s[self.pos]) {
            self.pos += 1;
        }
        let Some(&c) = self.s.get(self.pos) else {
            return Tok::Eof;
        };
        if c.is_ascii_digit() {
            return self.number();
        }
        self.pos += 1;
        let next = self.s.get(self.pos).copied();
        let two = |me: &mut Self, t: Tok| {
            me.pos += 1;
            t
        };
        match c {
            b'+' => match next {
                Some(b'+') | Some(b'=') => Tok::BadOp,
                _ => Tok::Plus,
            },
            b'-' => match next {
                Some(b'-') | Some(b'=') => Tok::BadOp,
                _ => Tok::Minus,
            },
            b'*' => match next {
                Some(b'*') => two(self, Tok::Exp),
                Some(b'=') => Tok::BadOp,
                _ => Tok::Times,
            },
            b'/' => match next {
                Some(b'=') => Tok::BadOp,
                _ => Tok::Divide,
            },
            b'%' => match next {
                Some(b'=') => Tok::BadOp,
                _ => Tok::Modulo,
            },
            b'=' => match next {
                Some(b'=') => two(self, Tok::Eq),
                _ => Tok::Assign,
            },
            b'!' => match next {
                Some(b'=') => two(self, Tok::NotEq),
                _ => Tok::LNot,
            },
            b'>' => match next {
                Some(b'=') => two(self, Tok::GtEq),
                Some(b'>') => {
                    self.pos += 1;
                    if self.s.get(self.pos) == Some(&b'=') {
                        Tok::BadOp
                    } else {
                        Tok::RShift
                    }
                }
                _ => Tok::Gt,
            },
            b'<' => match next {
                Some(b'=') => two(self, Tok::LtEq),
                Some(b'<') => {
                    self.pos += 1;
                    if self.s.get(self.pos) == Some(&b'=') {
                        Tok::BadOp
                    } else {
                        Tok::LShift
                    }
                }
                _ => Tok::Lt,
            },
            b'^' => match next {
                Some(b'=') => Tok::BadOp,
                _ => Tok::Xor,
            },
            b'~' => Tok::Not,
            b'&' => match next {
                Some(b'&') => two(self, Tok::LAnd),
                Some(b'=') => Tok::BadOp,
                _ => Tok::And,
            },
            b'|' => match next {
                Some(b'|') => two(self, Tok::LOr),
                Some(b'=') => Tok::BadOp,
                _ => Tok::Or,
            },
            b'(' => Tok::LeftP,
            b')' => Tok::RightP,
            _ => Tok::Error,
        }
    }

    fn number(&mut self) -> Tok {
        let s = self.s;
        let mut base = 10u32;
        let mut prefixed = false;
        if s[self.pos] == b'0' {
            self.pos += 1;
            match s.get(self.pos) {
                Some(b'x') | Some(b'X') => {
                    prefixed = true;
                    base = 16;
                    self.pos += 1;
                }
                Some(b'b') | Some(b'B') => {
                    prefixed = true;
                    base = 2;
                    self.pos += 1;
                }
                Some(b'r') | Some(b'R') => {
                    prefixed = true;
                    self.pos += 1;
                    base = 0;
                    while let Some(d) = s.get(self.pos).filter(|d| d.is_ascii_digit()) {
                        base = base.saturating_mul(10).saturating_add((d - b'0') as u32);
                        self.pos += 1;
                    }
                    if s.get(self.pos) != Some(&b':') || !(1..=36).contains(&base) {
                        return Tok::BadNumber;
                    }
                    self.pos += 1;
                }
                _ => base = 8,
            }
        }
        let mut value: i32 = 0;
        let digits_from = self.pos;
        while let Some(&c) = s.get(self.pos) {
            let digit = match c {
                b'0'..=b'9' => (c - b'0') as u32,
                b'a'..=b'z' => (c - b'a') as u32 + 10,
                b'A'..=b'Z' => (c - b'A') as u32 + 10,
                _ => break,
            };
            if base == 1 {
                // unary: a run of ones
                if digit == 1 {
                    value = value.wrapping_add(1);
                } else if digit == 0 && value == 0 {
                    // leading zeros
                } else {
                    break;
                }
            } else if digit >= base {
                break;
            } else {
                value = value.wrapping_mul(base as i32).wrapping_add(digit as i32);
            }
            self.pos += 1;
        }
        // a number ends at something that is not a letter or a digit, and a
        // radix prefix needs digits after it
        if s.get(self.pos).is_some_and(|c| c.is_ascii_alphanumeric())
            || (self.pos == digits_from && prefixed)
        {
            return Tok::BadNumber;
        }
        Tok::Num(value)
    }

    fn peek(&mut self) -> Tok {
        let save = self.pos;
        let t = self.lex();
        self.pos = save;
        t
    }

    fn fail(&mut self, e: EvalError) {
        if self.dead == 0 && self.arith.is_none() {
            self.arith = Some(e);
        }
    }

    fn logical_or(&mut self) -> R {
        let mut v = self.logical_and()?;
        while self.peek() == Tok::LOr {
            self.lex();
            // the right side is parsed either way
            let decided = v != 0;
            self.dead += decided as u32;
            let right = self.logical_and()?;
            self.dead -= decided as u32;
            v = (decided || right != 0) as i32;
        }
        Ok(v)
    }

    fn logical_and(&mut self) -> R {
        let mut v = self.or()?;
        while self.peek() == Tok::LAnd {
            self.lex();
            let decided = v == 0;
            self.dead += decided as u32;
            let right = self.or()?;
            self.dead -= decided as u32;
            v = (!decided && right != 0) as i32;
        }
        Ok(v)
    }

    fn or(&mut self) -> R {
        let mut v = self.xor()?;
        while self.peek() == Tok::Or {
            self.lex();
            v |= self.xor()?;
        }
        Ok(v)
    }

    fn xor(&mut self) -> R {
        let mut v = self.and()?;
        while self.peek() == Tok::Xor {
            self.lex();
            v ^= self.and()?;
        }
        Ok(v)
    }

    fn and(&mut self) -> R {
        let mut v = self.equality()?;
        while self.peek() == Tok::And {
            self.lex();
            v &= self.equality()?;
        }
        Ok(v)
    }

    fn equality(&mut self) -> R {
        let mut v = self.comparison()?;
        loop {
            match self.peek() {
                Tok::Eq => {
                    self.lex();
                    v = (v == self.comparison()?) as i32;
                }
                Tok::Assign => {
                    self.lex();
                    self.assign_seen += 1;
                    v = (v == self.comparison()?) as i32;
                }
                Tok::NotEq => {
                    self.lex();
                    v = (v != self.comparison()?) as i32;
                }
                _ => return Ok(v),
            }
        }
    }

    fn comparison(&mut self) -> R {
        let mut v = self.shift()?;
        loop {
            let t = self.peek();
            if !matches!(t, Tok::Gt | Tok::GtEq | Tok::Lt | Tok::LtEq) {
                return Ok(v);
            }
            self.lex();
            let r = self.shift()?;
            v = match t {
                Tok::Gt => v > r,
                Tok::GtEq => v >= r,
                Tok::Lt => v < r,
                _ => v <= r,
            } as i32;
        }
    }

    fn shift(&mut self) -> R {
        let mut v = self.additive()?;
        loop {
            match self.peek() {
                Tok::LShift => {
                    self.lex();
                    let r = self.additive()?;
                    v = ((v as u32) << (r as u32 & 0x1f)) as i32;
                }
                Tok::RShift => {
                    self.lex();
                    let r = self.additive()?;
                    v >>= r as u32 & 0x1f;
                }
                _ => return Ok(v),
            }
        }
    }

    fn additive(&mut self) -> R {
        let mut v = self.multiplicative()?;
        loop {
            match self.peek() {
                Tok::Plus => {
                    self.lex();
                    v = v.wrapping_add(self.multiplicative()?);
                }
                Tok::Minus => {
                    self.lex();
                    v = v.wrapping_sub(self.multiplicative()?);
                }
                _ => return Ok(v),
            }
        }
    }

    fn multiplicative(&mut self) -> R {
        let mut v = self.exponent()?;
        loop {
            match self.peek() {
                Tok::Times => {
                    self.lex();
                    v = v.wrapping_mul(self.exponent()?);
                }
                Tok::Divide => {
                    self.lex();
                    let r = self.exponent()?;
                    if r == 0 {
                        self.fail(EvalError::DivideByZero);
                    } else {
                        v = v.wrapping_div(r);
                    }
                }
                Tok::Modulo => {
                    self.lex();
                    let r = self.exponent()?;
                    if r == 0 {
                        self.fail(EvalError::ModuloByZero);
                    } else {
                        v = v.wrapping_rem(r);
                    }
                }
                _ => return Ok(v),
            }
        }
    }

    fn exponent(&mut self) -> R {
        // right-associative: collect the operands, then fold from the right
        let mut operands = vec![self.unary()?];
        while self.peek() == Tok::Exp {
            self.lex();
            operands.push(self.unary()?);
        }
        let mut e = operands.pop().unwrap_or(0);
        while let Some(v) = operands.pop() {
            e = if e < 0 {
                self.fail(EvalError::NegativeExponent);
                0
            } else if v == 0 && e == 0 {
                self.fail(EvalError::DivideByZero);
                0
            } else {
                v.wrapping_pow(e as u32)
            };
        }
        Ok(e)
    }

    fn unary(&mut self) -> R {
        // prefix operators, applied innermost first
        let mut ops = Vec::new();
        while let t @ (Tok::Plus | Tok::Minus | Tok::Not | Tok::LNot) = self.peek() {
            self.lex();
            ops.push(t);
        }
        let mut v = self.simple()?;
        while let Some(op) = ops.pop() {
            v = match op {
                Tok::Minus => v.wrapping_neg(),
                Tok::Not => !v,
                Tok::LNot => (v == 0) as i32,
                _ => v,
            };
        }
        Ok(v)
    }

    fn simple(&mut self) -> R {
        match self.lex() {
            Tok::LeftP => {
                if self.depth >= MAX_NESTING {
                    return Err(EvalError::TooDeep);
                }
                self.depth += 1;
                let v = self.logical_or()?;
                self.depth -= 1;
                match self.lex() {
                    Tok::RightP => Ok(v),
                    Tok::BadOp => Err(EvalError::InvalidOperator),
                    Tok::BadNumber => Err(EvalError::InvalidNumber),
                    Tok::Error => Err(EvalError::BadInput),
                    _ => Err(EvalError::MissingParen),
                }
            }
            Tok::Num(n) => Ok(n),
            Tok::BadOp => Err(EvalError::InvalidOperator),
            Tok::BadNumber => Err(EvalError::InvalidNumber),
            Tok::Error => Err(EvalError::BadInput),
            _ => Err(EvalError::Syntax),
        }
    }
}

/// The value of `expr`, and how many times `=` stood for `==` in it.
pub(crate) fn evaluate(expr: &[u8]) -> (Result<i32, EvalError>, u32) {
    let mut p = Parser {
        s: expr,
        pos: 0,
        assign_seen: 0,
        arith: None,
        dead: 0,
        depth: 0,
    };
    let v = p.logical_or();
    let v = match v {
        Ok(v) => match p.lex() {
            Tok::Eof => match p.arith.take() {
                Some(e) => Err(e),
                None => Ok(v),
            },
            Tok::BadOp => Err(EvalError::InvalidOperator),
            Tok::BadNumber => Err(EvalError::InvalidNumber),
            _ => Err(EvalError::ExcessInput),
        },
        e => e,
    };
    (v, p.assign_seen)
}

/// `value` in `radix` (2..=36, or 1 for unary), zero-padded to `width` digits.
pub(crate) fn format_radix(value: i32, radix: u32, width: usize) -> Vec<u8> {
    let negative = value < 0;
    let mut magnitude = (value as i64).unsigned_abs();
    let mut digits = Vec::new();
    if radix == 1 {
        digits.resize(magnitude as usize, b'1');
    } else {
        if magnitude == 0 {
            digits.push(b'0');
        }
        while magnitude > 0 {
            let d = (magnitude % radix as u64) as u8;
            digits.push(if d < 10 { b'0' + d } else { b'a' + d - 10 });
            magnitude /= radix as u64;
        }
        digits.reverse();
    }
    let mut out = Vec::new();
    if negative {
        out.push(b'-');
    }
    out.resize(out.len() + width.saturating_sub(digits.len()), b'0');
    out.extend_from_slice(&digits);
    out
}
