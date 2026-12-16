//! `format`: C's printf for the conversions m4 supports.

/// What a conversion needs from the argument list.
pub(crate) trait FormatArgs {
    /// The next argument as a C `long` (`long == true`) or `int`.
    fn next_int(&mut self, long: bool) -> i64;
    fn next_float(&mut self) -> f64;
    fn next_text(&mut self) -> Vec<u8>;
    /// A conversion m4 does not know was skipped.
    fn unrecognized(&mut self);
}

/// More digits than this after the point are all zeros for any `f64`.
const EXACT_DIGITS: usize = 1100;

#[derive(Default)]
struct Spec {
    minus: bool,
    plus: bool,
    space: bool,
    zero: bool,
    alt: bool,
    width: usize,
    precision: Option<usize>,
}

fn pad(out: &mut Vec<u8>, body: &[u8], spec: &Spec, numeric: bool) {
    let fill = spec.width.saturating_sub(body.len());
    if spec.minus {
        out.extend_from_slice(body);
        out.resize(out.len() + fill, b' ');
    } else if spec.zero && numeric {
        // zeros go after the sign and a 0x prefix
        let mut split = 0;
        if matches!(body.first(), Some(b'-' | b'+' | b' ')) {
            split = 1;
        }
        if body[split..].starts_with(b"0x") || body[split..].starts_with(b"0X") {
            split += 2;
        }
        out.extend_from_slice(&body[..split]);
        out.resize(out.len() + fill, b'0');
        out.extend_from_slice(&body[split..]);
    } else {
        out.resize(out.len() + fill, b' ');
        out.extend_from_slice(body);
    }
}

fn sign_prefix(negative: bool, spec: &Spec) -> &'static str {
    if negative {
        "-"
    } else if spec.plus {
        "+"
    } else if spec.space {
        " "
    } else {
        ""
    }
}

/// `unsigned_bits`: the width of the unsigned type the value is seen as.
fn integer(value: i64, unsigned_bits: u32, conv: u8, spec: &Spec) -> Vec<u8> {
    let signed = matches!(conv, b'd' | b'i');
    let (negative, magnitude) = if signed {
        (value < 0, value.unsigned_abs())
    } else if unsigned_bits == 64 {
        (false, value as u64)
    } else {
        (false, value as u64 & ((1u64 << unsigned_bits) - 1))
    };
    let mut digits = match conv {
        b'o' => format!("{magnitude:o}"),
        b'x' => format!("{magnitude:x}"),
        b'X' => format!("{magnitude:X}"),
        _ => magnitude.to_string(),
    };
    if let Some(p) = spec.precision {
        if p == 0 && magnitude == 0 {
            digits.clear();
        }
        if digits.len() < p {
            digits = "0".repeat(p - digits.len()) + &digits;
        }
    }
    let mut prefix = String::new();
    if signed {
        prefix.push_str(sign_prefix(negative, spec));
    }
    if spec.alt {
        match conv {
            b'x' if magnitude != 0 => prefix.push_str("0x"),
            b'X' if magnitude != 0 => prefix.push_str("0X"),
            b'o' if !digits.starts_with('0') => digits.insert(0, '0'),
            _ => {}
        }
    }
    format!("{prefix}{digits}").into_bytes()
}

/// `%e` with C's exponent: a sign and at least two digits.
fn exponential(value: f64, precision: usize, upper: bool) -> String {
    let shown = precision.min(EXACT_DIGITS);
    let s = format!("{value:.shown$e}");
    let (mantissa, exp) = s.split_once('e').unwrap();
    let mantissa = format!("{mantissa}{}", "0".repeat(precision - shown));
    let exp: i32 = exp.parse().unwrap();
    let sign = if exp < 0 { '-' } else { '+' };
    let e = if upper { 'E' } else { 'e' };
    format!("{mantissa}{e}{sign}{:02}", exp.abs())
}

fn strip_zeros(s: &str) -> String {
    if !s.contains('.') {
        return s.to_string();
    }
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn general(value: f64, spec: &Spec, upper: bool) -> String {
    let p = match spec.precision {
        Some(0) => 1,
        Some(p) => p.min(EXACT_DIGITS),
        None => 6,
    };
    if value == 0.0 {
        return if spec.alt {
            format!("{:.*}", p - 1, 0.0)
        } else {
            "0".into()
        };
    }
    // the exponent the %e form would have, after rounding
    let probe = format!("{:.*e}", p - 1, value);
    let exp: i32 = probe.split_once('e').unwrap().1.parse().unwrap();
    if exp < -4 || exp >= p as i32 {
        let s = exponential(value, p - 1, upper);
        if spec.alt {
            return s;
        }
        let e = if upper { 'E' } else { 'e' };
        let (m, x) = s.split_once(e).unwrap();
        format!("{}{e}{x}", strip_zeros(m))
    } else {
        let decimals = (p as i32 - 1 - exp).max(0) as usize;
        let s = format!("{value:.decimals$}");
        if spec.alt { s } else { strip_zeros(&s) }
    }
}

fn hex_float(value: f64, spec: &Spec, upper: bool) -> String {
    let bits = value.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64;
    let mut frac = bits & ((1u64 << 52) - 1);
    let lead = if exp == 0 {
        if frac == 0 {
            exp = 1023;
        } else {
            exp = 1;
        }
        0u64
    } else {
        1u64
    };
    let mut lead = lead;
    let mut digits = 13usize;
    if let Some(p) = spec.precision
        && p < 13
    {
        // round to p hex digits, ties to even
        let shift = 4 * (13 - p) as u32;
        let full = (lead << 52) | frac;
        let half = 1u64 << (shift - 1);
        let mut kept = full >> shift;
        let rest = full & ((1u64 << shift) - 1);
        if rest > half || (rest == half && kept & 1 == 1) {
            kept += 1;
        }
        lead = kept >> (4 * p as u32);
        frac = kept & ((1u64 << (4 * p as u32)) - 1);
        digits = p;
        if p == 0 {
            frac = 0;
        }
    }
    let mut hex = if digits == 0 {
        String::new()
    } else {
        format!("{frac:0digits$x}")
    };
    if spec.precision.is_none() {
        hex = hex.trim_end_matches('0').to_string();
    } else if let Some(p) = spec.precision {
        while hex.len() < p {
            hex.push('0');
        }
    }
    let e = exp - 1023;
    let point = if hex.is_empty() && !spec.alt { "" } else { "." };
    let s = format!(
        "0x{lead}{point}{hex}p{}{}",
        if e < 0 { '-' } else { '+' },
        e.abs()
    );
    if upper { s.to_uppercase() } else { s }
}

fn float(value: f64, conv: u8, spec: &Spec) -> Vec<u8> {
    let upper = conv.is_ascii_uppercase();
    let negative = value.is_sign_negative() && !value.is_nan();
    let magnitude = value.abs();
    let body = if magnitude.is_infinite() {
        if upper {
            "INF".into()
        } else {
            "inf".to_string()
        }
    } else if magnitude.is_nan() {
        if upper {
            "NAN".into()
        } else {
            "nan".to_string()
        }
    } else {
        let precision = spec.precision.unwrap_or(6);
        match conv.to_ascii_lowercase() {
            b'f' => {
                let shown = precision.min(EXACT_DIGITS);
                let s = format!("{magnitude:.shown$}{}", "0".repeat(precision - shown));
                if spec.alt && precision == 0 {
                    format!("{s}.")
                } else {
                    s
                }
            }
            b'e' => {
                let s = exponential(magnitude, precision, upper);
                if spec.alt && precision == 0 {
                    // the point stays
                    let at = s.find(['e', 'E']).unwrap_or(s.len());
                    format!("{}.{}", &s[..at], &s[at..])
                } else {
                    s
                }
            }
            b'g' => general(magnitude, spec, upper),
            _ => hex_float(magnitude, spec, upper),
        }
    };
    format!("{}{body}", sign_prefix(negative, spec)).into_bytes()
}

/// Format `fmt` with `args`. A conversion m4 does not know is left out and
/// reported through `args`; the rest is formatted all the same.
pub(crate) fn format(fmt: &[u8], args: &mut dyn FormatArgs) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < fmt.len() {
        if fmt[i] != b'%' {
            out.push(fmt[i]);
            i += 1;
            continue;
        }
        i += 1;
        if fmt.get(i) == Some(&b'%') {
            out.push(b'%');
            i += 1;
            continue;
        }
        let mut spec = Spec::default();
        let mut quote = false;
        while let Some(&f) = fmt.get(i) {
            match f {
                b'-' => spec.minus = true,
                b'+' => spec.plus = true,
                b' ' => spec.space = true,
                b'0' => spec.zero = true,
                b'#' => spec.alt = true,
                b'\'' => quote = true,
                _ => break,
            }
            i += 1;
        }
        if fmt.get(i) == Some(&b'*') {
            let w = args.next_int(false) as i32;
            if w < 0 {
                spec.minus = true;
            }
            spec.width = w.unsigned_abs() as usize;
            i += 1;
        } else {
            while let Some(d) = fmt.get(i).filter(|d| d.is_ascii_digit()) {
                spec.width = spec
                    .width
                    .saturating_mul(10)
                    .saturating_add((d - b'0') as usize);
                i += 1;
            }
        }
        if fmt.get(i) == Some(&b'.') {
            i += 1;
            if fmt.get(i) == Some(&b'*') {
                let p = args.next_int(false) as i32;
                spec.precision = (p >= 0).then_some(p as usize);
                i += 1;
            } else {
                let mut p = 0usize;
                while let Some(d) = fmt.get(i).filter(|d| d.is_ascii_digit()) {
                    p = p.saturating_mul(10).saturating_add((d - b'0') as usize);
                    i += 1;
                }
                spec.precision = Some(p);
            }
        }
        // `hh`, `h` and `l` are the length modifiers there are
        let length = if fmt[i..].starts_with(b"hh") {
            i += 2;
            b'H'
        } else if matches!(fmt.get(i), Some(b'h' | b'l')) {
            i += 1;
            fmt[i - 1]
        } else {
            0
        };
        let Some(&conv) = fmt.get(i) else {
            args.unrecognized();
            break;
        };
        // which flags and lengths go with which conversion
        let known = match conv {
            b'd' | b'i' => !spec.alt,
            b'u' => !spec.alt && !quote,
            b'o' | b'x' | b'X' => !quote,
            b'e' | b'E' | b'f' | b'F' | b'g' | b'G' | b'a' | b'A' => length == 0 || length == b'l',
            b'c' | b's' => {
                !spec.alt && !spec.zero && !quote && length == 0 && !spec.plus && !spec.space
            }
            _ => false,
        } && (conv != b'c' || spec.precision.is_none());
        if !known {
            // what was read of it is dropped; the text goes on from here
            args.unrecognized();
            i += 1;
            continue;
        }
        i += 1;
        // limits that keep a hostile width from exhausting memory
        spec.width = spec.width.min(1 << 26);
        if let Some(p) = spec.precision {
            spec.precision = Some(p.min(1 << 26));
        }
        match conv {
            b'c' => {
                // as a C string: a NUL is nothing
                let c = args.next_int(false) as u8;
                let body: &[u8] = if c == 0 { &[] } else { &[c] };
                pad(&mut out, body, &spec, false);
            }
            b's' => {
                let mut s = args.next_text();
                if let Some(p) = spec.precision {
                    s.truncate(p);
                }
                pad(&mut out, &s, &spec, false);
            }
            b'd' | b'i' | b'o' | b'x' | b'X' | b'u' => {
                let v = args.next_int(length == b'l');
                let (v, bits) = match length {
                    b'H' => (v as i8 as i64, 8),
                    b'h' => (v as i16 as i64, 16),
                    b'l' => (v, 64),
                    _ => (v as i32 as i64, 32),
                };
                let body = integer(v, bits, conv, &spec);
                // an explicit precision turns the zero flag off
                let zero = spec.zero && spec.precision.is_none();
                let spec = Spec { zero, ..spec };
                pad(&mut out, &body, &spec, true);
            }
            _ => {
                let v = args.next_float();
                let body = float(v, conv, &spec);
                let zero = spec.zero && v.is_finite();
                let spec = Spec { zero, ..spec };
                pad(&mut out, &body, &spec, true);
            }
        }
    }
    out
}
