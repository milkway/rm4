//! The builtin macros of GNU m4 1.4.

use std::rc::Rc;

use crate::engine::{Arg, Def, Engine, Flow, Stop};
use crate::eval;
use crate::format::{self, FormatArgs};
use crate::regex::{Captures, Regex};

/// What a builtin returns: text to rescan, or nothing.
type Out = Flow<Option<Vec<u8>>>;

pub(crate) struct Builtin {
    pub(crate) name: &'static str,
    /// A GNU extension: absent with `-G`.
    pub(crate) gnu: bool,
    /// Recognised only when followed by `(`.
    pub(crate) needs_args: bool,
    pub(crate) func: fn(&mut Engine, &[Arg]) -> Out,
}

macro_rules! table {
    ($( $name:literal, $gnu:literal, $needs:literal, $func:ident; )*) => {
        pub(crate) static TABLE: &[Builtin] = &[
            $( Builtin { name: $name, gnu: $gnu, needs_args: $needs, func: $func }, )*
        ];
    };
}

table! {
    "__file__",    true,  false, m4_file;
    "__line__",    true,  false, m4_line;
    "__program__", true,  false, m4_program;
    "builtin",     true,  true,  m4_builtin;
    "changecom",   false, false, m4_changecom;
    "changequote", false, false, m4_changequote;
    "debugmode",   true,  false, m4_debugmode;
    "debugfile",   true,  false, m4_debugfile;
    "decr",        false, true,  m4_decr;
    "define",      false, true,  m4_define;
    "defn",        false, true,  m4_defn;
    "divert",      false, false, m4_divert;
    "divnum",      false, false, m4_divnum;
    "dnl",         false, false, m4_dnl;
    "dumpdef",     false, false, m4_dumpdef;
    "errprint",    false, true,  m4_errprint;
    "esyscmd",     true,  true,  m4_esyscmd;
    "eval",        false, true,  m4_eval;
    "format",      true,  true,  m4_format;
    "ifdef",       false, true,  m4_ifdef;
    "ifelse",      false, true,  m4_ifelse;
    "include",     false, true,  m4_include;
    "incr",        false, true,  m4_incr;
    "index",       false, true,  m4_index;
    "indir",       true,  true,  m4_indir;
    "len",         false, true,  m4_len;
    "m4exit",      false, false, m4_m4exit;
    "m4wrap",      false, true,  m4_m4wrap;
    "maketemp",    false, true,  m4_maketemp;
    "mkstemp",     false, true,  m4_mkstemp;
    "patsubst",    true,  true,  m4_patsubst;
    "popdef",      false, true,  m4_popdef;
    "pushdef",     false, true,  m4_pushdef;
    "regexp",      true,  true,  m4_regexp;
    "shift",       false, true,  m4_shift;
    "sinclude",    false, true,  m4_sinclude;
    "substr",      false, true,  m4_substr;
    "syscmd",      false, true,  m4_syscmd;
    "sysval",      false, false, m4_sysval;
    "traceoff",    false, false, m4_traceoff;
    "traceon",     false, false, m4_traceon;
    "translit",    false, true,  m4_translit;
    "undefine",    false, true,  m4_undefine;
    "undivert",    false, false, m4_undivert;
}

/// The builtin called `name`, whatever it is bound to now.
pub(crate) fn find(name: &[u8]) -> Option<usize> {
    TABLE.iter().position(|b| b.name.as_bytes() == name)
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn name(args: &[Arg]) -> String {
    lossy(args[0].text())
}

/// Check the number of arguments. `Ok(false)` means there are too few and
/// the builtin does nothing.
fn check_args(e: &mut Engine, args: &[Arg], min: usize, max: Option<usize>) -> Flow<bool> {
    let n = args.len() - 1;
    if n < min {
        e.warn_args(&format!("too few arguments to builtin `{}'", name(args)))?;
        return Ok(false);
    }
    if max.is_some_and(|m| n > m) {
        e.warn_args(&format!(
            "excess arguments to builtin `{}' ignored",
            name(args)
        ))?;
    }
    Ok(true)
}

fn arg(args: &[Arg], n: usize) -> &[u8] {
    args.get(n).map_or(b"", |a| a.text())
}

/// C's `strtol` over the whole argument, as m4 uses it.
fn numeric(e: &mut Engine, args: &[Arg], n: usize) -> Option<i32> {
    let text = arg(args, n);
    if text.is_empty() {
        e.error(&format!(
            "empty string treated as 0 in builtin `{}'",
            name(args)
        ));
        return Some(0);
    }
    let mut i = 0;
    while i < text.len() && crate::engine::is_space(text[i]) {
        i += 1;
    }
    let leading_space = i > 0;
    let negative = match text.get(i) {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    let digits = i;
    // as a C long, which then loses its upper half
    let mut value: i128 = 0;
    while let Some(d) = text.get(i).filter(|d| d.is_ascii_digit()) {
        value = (value * 10 + (d - b'0') as i128).min(1 << 70);
        i += 1;
    }
    if i == digits || i != text.len() {
        e.error(&format!("non-numeric argument to builtin `{}'", name(args)));
        return None;
    }
    if leading_space {
        e.error(&format!(
            "leading whitespace ignored in builtin `{}'",
            name(args)
        ));
    }
    if negative {
        value = -value;
    }
    if value > i64::MAX as i128 || value < i64::MIN as i128 {
        e.error(&format!(
            "numeric overflow detected in builtin `{}'",
            name(args)
        ));
        value = value.clamp(i64::MIN as i128, i64::MAX as i128);
    }
    Some(value as i64 as i32)
}

fn int_text(v: i32) -> Out {
    Ok(Some(v.to_string().into_bytes()))
}

// ---- definitions -----------------------------------------------------

fn define_common(e: &mut Engine, args: &[Arg], push: bool) -> Out {
    if !check_args(e, args, 1, Some(2))? {
        return Ok(None);
    }
    let Arg::Text(name) = &args[1] else {
        e.warn(&format!("{}: invalid macro name ignored", self::name(args)))?;
        return Ok(None);
    };
    let def = match args.get(2) {
        Some(Arg::Builtin(id)) => Def::Builtin(*id),
        Some(Arg::Text(t)) => Def::Text(Rc::from(&t[..])),
        None => Def::Text(Rc::from(&b""[..])),
    };
    e.define(name, def, push);
    Ok(None)
}

fn m4_define(e: &mut Engine, args: &[Arg]) -> Out {
    define_common(e, args, false)
}

fn m4_pushdef(e: &mut Engine, args: &[Arg]) -> Out {
    define_common(e, args, true)
}

fn m4_undefine(e: &mut Engine, args: &[Arg]) -> Out {
    if check_args(e, args, 1, None)? {
        for a in &args[1..] {
            e.undefine(a.text());
        }
    }
    Ok(None)
}

fn m4_popdef(e: &mut Engine, args: &[Arg]) -> Out {
    if check_args(e, args, 1, None)? {
        for a in &args[1..] {
            e.popdef(a.text());
        }
    }
    Ok(None)
}

fn m4_defn(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, None)? {
        return Ok(None);
    }
    let mut out = Vec::new();
    for a in &args[1..] {
        match e.lookup(a.text()).cloned() {
            None => {}
            Some(Def::Text(t)) => out.extend_from_slice(&e.quoted(&t)),
            Some(Def::Builtin(id)) => {
                if args.len() == 2 {
                    e.input.push_builtin(id);
                    return Ok(None);
                }
                e.warn(&format!("cannot concatenate builtin `{}'", lossy(a.text())))?;
            }
        }
    }
    Ok(Some(out))
}

fn m4_ifdef(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 2, Some(3))? {
        return Ok(None);
    }
    let pick = if e.lookup(arg(args, 1)).is_some() {
        2
    } else {
        3
    };
    Ok(Some(arg(args, pick).to_vec()))
}

fn m4_ifelse(e: &mut Engine, args: &[Arg]) -> Out {
    if args.len() == 2 {
        return Ok(None);
    }
    if !check_args(e, args, 3, None)? {
        return Ok(None);
    }
    let mut rest = &args[1..];
    if !(rest.len() + 2).is_multiple_of(3) && rest.len() % 3 == 2 {
        e.warn_args(&format!(
            "excess arguments to builtin `{}' ignored",
            name(args)
        ))?;
    }
    loop {
        if rest[0].text() == rest[1].text() {
            return Ok(Some(rest[2].text().to_vec()));
        }
        match rest.len() {
            3 => return Ok(None),
            4 | 5 => return Ok(Some(rest[3].text().to_vec())),
            _ => rest = &rest[3..],
        }
    }
}

fn m4_shift(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, None)? {
        return Ok(None);
    }
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate().skip(2) {
        if i > 2 {
            out.push(b',');
        }
        out.extend_from_slice(&e.quoted(a.text()));
    }
    Ok(Some(out))
}

fn m4_indir(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, None)? {
        return Ok(None);
    }
    if matches!(args[1], Arg::Builtin(_)) {
        e.warn(&format!("{}: invalid macro name ignored", name(args)))?;
        return Ok(None);
    }
    let Some(def) = e.lookup(arg(args, 1)).cloned() else {
        e.error(&format!("undefined macro `{}'", lossy(arg(args, 1))));
        return Ok(None);
    };
    e.call(&def, &args[1..])
}

fn m4_builtin(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, None)? {
        return Ok(None);
    }
    let Some(id) = find(arg(args, 1)) else {
        e.error(&format!("undefined builtin `{}'", lossy(arg(args, 1))));
        return Ok(None);
    };
    e.call(&Def::Builtin(id), &args[1..])
}

// ---- quotes and comments ----------------------------------------------

fn m4_changequote(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(2))?;
    if args.len() == 1 {
        e.lquote = b"`".to_vec();
        e.rquote = b"'".to_vec();
    } else {
        e.lquote = arg(args, 1).to_vec();
        e.rquote = match arg(args, 2) {
            b"" => b"'".to_vec(),
            r => r.to_vec(),
        };
        if e.lquote.is_empty() {
            e.rquote.clear();
        }
    }
    Ok(None)
}

fn m4_changecom(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(2))?;
    if args.len() == 1 {
        e.bcomm.clear();
        e.ecomm.clear();
    } else {
        e.bcomm = arg(args, 1).to_vec();
        e.ecomm = match arg(args, 2) {
            b"" => b"\n".to_vec(),
            c => c.to_vec(),
        };
    }
    Ok(None)
}

// ---- input and output --------------------------------------------------

fn m4_dnl(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(0))?;
    e.skip_line()?;
    Ok(None)
}

fn m4_m4wrap(e: &mut Engine, args: &[Arg]) -> Out {
    if check_args(e, args, 1, None)? {
        let text = if e.traditional {
            args[1].text().to_vec()
        } else {
            args[1..]
                .iter()
                .map(|a| a.text())
                .collect::<Vec<_>>()
                .join(&b' ')
        };
        let at = e.here();
        e.wrapped.push((text, at));
    }
    Ok(None)
}

/// Read `file` from the working directory, then from the include path.
pub(crate) fn find_file(e: &mut Engine, file: &[u8]) -> Result<(String, Vec<u8>), String> {
    let name = lossy(file);
    let first = e.host.read_file(&name);
    match first {
        Ok(data) => Ok((name, data)),
        Err(err) => {
            if !name.starts_with('/') {
                for dir in e.include_dirs.clone() {
                    let path = format!("{}/{name}", dir.trim_end_matches('/'));
                    if let Ok(data) = e.host.read_file(&path) {
                        return Ok((path, data));
                    }
                }
            }
            Err(err)
        }
    }
}

fn include(e: &mut Engine, args: &[Arg], silent: bool) -> Out {
    if !check_args(e, args, 1, Some(1))? {
        return Ok(None);
    }
    match find_file(e, arg(args, 1)) {
        Ok((path, data)) => {
            let at = e.here();
            if e.debug_level & crate::debug::TRACE_PATH != 0 && path.as_bytes() != arg(args, 1) {
                let text = format!("path search for `{}' found `{path}'", lossy(arg(args, 1)));
                e.debug_message(&at, &text);
            }
            if e.debug_level & crate::debug::TRACE_INPUT != 0 {
                e.debug_message(&at, &format!("input read from {path}"));
            }
            e.input.push_file(&path, data)
        }
        Err(err) if !silent => {
            e.error_status(&format!("cannot open `{}': {err}", lossy(arg(args, 1))));
        }
        Err(_) => {}
    }
    Ok(None)
}

fn m4_include(e: &mut Engine, args: &[Arg]) -> Out {
    include(e, args, false)
}

fn m4_sinclude(e: &mut Engine, args: &[Arg]) -> Out {
    include(e, args, true)
}

fn m4_divert(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(1))?;
    let n = if args.len() > 1 {
        match numeric(e, args, 1) {
            Some(n) => n,
            None => return Ok(None),
        }
    } else {
        0
    };
    e.set_diversion(n);
    Ok(None)
}

fn m4_divnum(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(0))?;
    int_text(e.divnum)
}

fn m4_undivert(e: &mut Engine, args: &[Arg]) -> Out {
    if args.len() == 1 {
        e.undivert_all();
        return Ok(None);
    }
    for a in &args[1..] {
        let text = a.text();
        if text.is_empty() {
            continue;
        }
        // a number with nothing around it names a diversion
        let digits = text
            .strip_prefix(b"-")
            .or(text.strip_prefix(b"+"))
            .unwrap_or(text);
        if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) {
            let n = std::str::from_utf8(text)
                .ok()
                .and_then(|t| t.parse::<i64>().ok())
                .unwrap_or(0);
            e.undivert(n as i32);
        } else if e.traditional {
            e.error(&format!("non-numeric argument to builtin `{}'", name(args)));
        } else {
            match find_file(e, text) {
                Ok((_, data)) => e.insert_raw(&data),
                Err(err) => e.error(&format!("cannot undivert `{}': {err}", lossy(text))),
            }
        }
    }
    Ok(None)
}

fn m4_errprint(e: &mut Engine, args: &[Arg]) -> Out {
    if check_args(e, args, 1, None)? {
        let text = args[1..]
            .iter()
            .map(|a| a.text())
            .collect::<Vec<_>>()
            .join(&b' ');
        e.host.stderr(&text);
    }
    Ok(None)
}

fn m4_m4exit(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(1))?;
    let mut code = if args.len() > 1 {
        numeric(e, args, 1).unwrap_or(1)
    } else {
        0
    };
    if !(0..=255).contains(&code) {
        e.error(&format!("exit status out of range: `{code}'"));
        code = 1;
    }
    if code == 0 && e.status != 0 {
        code = e.status;
    }
    Err(Stop::Exit(code))
}

fn m4_file(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(0))?;
    let (file, _) = e.here();
    Ok(Some(e.quoted(file.as_bytes())))
}

fn m4_line(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(0))?;
    let (_, line) = e.here();
    Ok(Some(line.to_string().into_bytes()))
}

fn m4_program(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(0))?;
    let program = e.program.clone();
    Ok(Some(e.quoted(program.as_bytes())))
}

// ---- text ------------------------------------------------------------

fn m4_len(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(1))? {
        return Ok(None);
    }
    int_text(arg(args, 1).len() as i32)
}

fn find_sub(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn m4_index(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(2))? {
        return Ok(None);
    }
    if args.len() == 2 {
        e.warn_args(&format!("too few arguments to builtin `{}'", name(args)))?;
        return int_text(0);
    }
    int_text(find_sub(arg(args, 1), arg(args, 2)).map_or(-1, |i| i as i32))
}

fn m4_substr(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(3))? {
        return Ok(None);
    }
    let text = arg(args, 1);
    if args.len() == 2 {
        e.warn_args(&format!("too few arguments to builtin `{}'", name(args)))?;
        return Ok(Some(text.to_vec()));
    }
    let Some(start) = numeric(e, args, 2) else {
        return Ok(None);
    };
    let length = if args.len() > 3 {
        match numeric(e, args, 3) {
            Some(n) => n as i64,
            None => return Ok(None),
        }
    } else {
        i64::MAX
    };
    if start < 0 || start as usize >= text.len() || length <= 0 {
        return Ok(None);
    }
    let start = start as usize;
    let end = (start as i64).saturating_add(length).min(text.len() as i64) as usize;
    Ok(Some(text[start..end].to_vec()))
}

/// Expand `a-z` ranges; a descending range counts down, and the end of one
/// range may start the next (`a-c-a`).
fn expand_ranges(s: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        match (out.last().copied(), s.get(i + 1)) {
            (Some(from), Some(&to)) if c == b'-' => {
                // `from` is there already
                if from <= to {
                    out.extend(from + (from < to) as u8..=to);
                    if from == to {
                        out.pop();
                    }
                } else {
                    out.extend((to..from).rev());
                }
                i += 2;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

fn m4_translit(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(3))? {
        return Ok(None);
    }
    if args.len() == 2 {
        e.warn_args(&format!("too few arguments to builtin `{}'", name(args)))?;
        return Ok(Some(arg(args, 1).to_vec()));
    }
    let from = expand_ranges(arg(args, 2));
    let to = expand_ranges(arg(args, 3));
    // the first occurrence of a byte in `from` decides
    let mut map: [Option<Option<u8>>; 256] = [None; 256];
    for (i, &b) in from.iter().enumerate() {
        if map[b as usize].is_none() {
            map[b as usize] = Some(to.get(i).copied());
        }
    }
    let out = arg(args, 1)
        .iter()
        .filter_map(|&b| match map[b as usize] {
            None => Some(b),
            Some(replacement) => replacement,
        })
        .collect();
    Ok(Some(out))
}

fn m4_incr(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(1))? {
        return Ok(None);
    }
    match numeric(e, args, 1) {
        Some(n) => int_text(n.wrapping_add(1)),
        None => Ok(None),
    }
}

fn m4_decr(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(1))? {
        return Ok(None);
    }
    match numeric(e, args, 1) {
        Some(n) => int_text(n.wrapping_sub(1)),
        None => Ok(None),
    }
}

/// The longest result `eval` gives: padding and unary can ask for more.
const MAX_EVAL_OUTPUT: u32 = 1 << 26;

fn m4_eval(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(3))? {
        return Ok(None);
    }
    let radix = if args.len() > 2 && !arg(args, 2).is_empty() {
        match numeric(e, args, 2) {
            Some(r) => r,
            None => return Ok(None),
        }
    } else {
        10
    };
    if !(1..=36).contains(&radix) {
        e.error(&format!(
            "radix {radix} in builtin `{}' out of range",
            name(args)
        ));
        return Ok(None);
    }
    let width = if args.len() > 3 {
        match numeric(e, args, 3) {
            Some(w) => w,
            None => return Ok(None),
        }
    } else {
        1
    };
    if width < 0 {
        e.error(&format!("negative width to builtin `{}'", name(args)));
        return Ok(None);
    }
    let expr = arg(args, 1);
    if expr.is_empty() {
        e.error(&format!(
            "empty string treated as 0 in builtin `{}'",
            name(args)
        ));
        return Ok(Some(eval::format_radix(0, radix as u32, width as usize)));
    }
    let (value, assign_seen) = eval::evaluate(expr);
    for _ in 0..assign_seen {
        e.warn("recommend ==, not =, for equality operator")?;
    }
    match value {
        Ok(v) => {
            // GNU m4 would write gigabytes; nothing sane asks for that
            let length = if radix == 1 { v.unsigned_abs() } else { 0 }.max(width as u32);
            if length > MAX_EVAL_OUTPUT {
                e.error(&format!("result of builtin `{}' is too long", name(args)));
                return Ok(None);
            }
            Ok(Some(eval::format_radix(v, radix as u32, width as usize)))
        }
        Err(err) => {
            let text = format!("{}: {}", err.message(), lossy(expr));
            if err == eval::EvalError::InvalidOperator {
                e.error_status(&text);
            } else {
                e.error(&text);
            }
            Ok(None)
        }
    }
}

// ---- regular expressions ---------------------------------------------

fn compile(e: &mut Engine, pattern: &[u8], colon: &str) -> Option<Regex> {
    match Regex::new(pattern) {
        Ok(re) => Some(re),
        Err(msg) => {
            e.error(&format!(
                "bad regular expression{colon} `{}': {msg}",
                lossy(pattern)
            ));
            None
        }
    }
}

/// Append `replacement` with `\&` and `\N` filled in from the match.
fn substitute(
    e: &mut Engine,
    out: &mut Vec<u8>,
    text: &[u8],
    replacement: &[u8],
    caps: &Captures,
) -> Flow {
    let mut i = 0;
    while i < replacement.len() {
        let c = replacement[i];
        i += 1;
        if c != b'\\' {
            out.push(c);
            continue;
        }
        let Some(&next) = replacement.get(i) else {
            e.warn("trailing \\ ignored in replacement")?;
            break;
        };
        i += 1;
        match next {
            b'0' | b'&' => {
                if next == b'0' && !std::mem::replace(&mut e.warned_backslash_zero, true) {
                    e.warn("\\0 will disappear, use \\& instead in replacements")?;
                }
                let (a, b) = caps[0].unwrap();
                out.extend_from_slice(&text[a..b]);
            }
            b'1'..=b'9' => {
                let n = (next - b'0') as usize;
                match caps.get(n) {
                    Some(Some((a, b))) => out.extend_from_slice(&text[*a..*b]),
                    Some(None) => {}
                    None => e.warn(&format!("sub-expression {n} not present"))?,
                }
            }
            other => out.push(other),
        }
    }
    Ok(())
}

fn m4_regexp(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 2, Some(3))? {
        // with the text alone, nothing is looked for and it is found at 0
        return int_text(0);
    }
    let text = arg(args, 1);
    let Some(re) = compile(e, arg(args, 2), ":") else {
        return Ok(None);
    };
    let found = match re.search(text, 0) {
        Ok(found) => found,
        Err(msg) => {
            e.error(&format!(
                "error matching regular expression `{}': {msg}",
                lossy(arg(args, 2))
            ));
            return Ok(None);
        }
    };
    if args.len() == 3 {
        return int_text(found.map_or(-1, |c| c[0].unwrap().0 as i32));
    }
    let mut out = Vec::new();
    if let Some(caps) = found {
        substitute(e, &mut out, text, arg(args, 3), &caps)?;
    }
    Ok(Some(out))
}

fn m4_patsubst(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 2, Some(3))? {
        return Ok(Some(arg(args, 1).to_vec()));
    }
    let text = arg(args, 1);
    let Some(re) = compile(e, arg(args, 2), "") else {
        return Ok(None);
    };
    let replacement = arg(args, 3);
    let mut out = Vec::new();
    let mut offset = 0;
    while offset <= text.len() {
        let found = match re.search(text, offset) {
            Ok(found) => found,
            Err(msg) => {
                e.error(&format!(
                    "error matching regular expression `{}': {msg}",
                    lossy(arg(args, 2))
                ));
                return Ok(None);
            }
        };
        let Some(caps) = found else {
            out.extend_from_slice(&text[offset..]);
            break;
        };
        let (start, end) = caps[0].unwrap();
        out.extend_from_slice(&text[offset..start]);
        substitute(e, &mut out, text, replacement, &caps)?;
        if start == end {
            // an empty match: step over one byte, copying it
            if start < text.len() {
                out.push(text[start]);
            }
            offset = start + 1;
        } else {
            offset = end;
        }
    }
    Ok(Some(out))
}

// ---- format ----------------------------------------------------------

struct ArgCursor<'a> {
    args: &'a [Arg],
    next: usize,
    /// what to say once the text is made, in order; `true` for warnings
    messages: Vec<(bool, String)>,
}

impl ArgCursor<'_> {
    fn take(&mut self) -> &[u8] {
        let t = self.args.get(self.next).map_or(&b""[..], |a| a.text());
        self.next += 1;
        t
    }

    /// The checks C's `strtol` and `strtod` leave to the caller. Returns the
    /// text without leading whitespace.
    fn numeric_text(&mut self) -> Vec<u8> {
        let present = self.next < self.args.len();
        let text = self.take().to_vec();
        if text.is_empty() {
            if present {
                self.messages
                    .push((false, "empty string treated as 0".into()));
            }
            return text;
        }
        let start = text
            .iter()
            .position(|&b| !crate::engine::is_space(b))
            .unwrap_or(text.len());
        if start > 0 {
            self.messages
                .push((false, "leading whitespace ignored".into()));
        }
        text[start..].to_vec()
    }
}

/// The value of `digits` in `radix` as a fraction: `.8` is one half in hex.
fn hex_float(text: &[u8]) -> Option<(f64, usize)> {
    let mut i = 0;
    let negative = match text.first() {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    if !(text[i..].starts_with(b"0x") || text[i..].starts_with(b"0X")) {
        return None;
    }
    i += 2;
    let mut value = 0f64;
    let mut any = false;
    while let Some(d) = text.get(i).and_then(|&c| (c as char).to_digit(16)) {
        value = value * 16.0 + d as f64;
        any = true;
        i += 1;
    }
    if text.get(i) == Some(&b'.') {
        let mut scale = 1.0 / 16.0;
        let mut j = i + 1;
        while let Some(d) = text.get(j).and_then(|&c| (c as char).to_digit(16)) {
            value += d as f64 * scale;
            scale /= 16.0;
            any = true;
            j += 1;
        }
        if any {
            i = j;
        }
    }
    if !any {
        return None;
    }
    if matches!(text.get(i), Some(b'p' | b'P')) {
        let mut j = i + 1;
        let minus = match text.get(j) {
            Some(b'-') => {
                j += 1;
                true
            }
            Some(b'+') => {
                j += 1;
                false
            }
            _ => false,
        };
        let from = j;
        let mut exp = 0i32;
        while let Some(d) = text.get(j).filter(|d| d.is_ascii_digit()) {
            exp = exp.saturating_mul(10).saturating_add((d - b'0') as i32);
            j += 1;
        }
        if j > from {
            value *= 2f64.powi(if minus { -exp } else { exp });
            i = j;
        }
    }
    Some((if negative { -value } else { value }, i))
}

impl FormatArgs for ArgCursor<'_> {
    fn next_int(&mut self, long: bool) -> i64 {
        let text = self.numeric_text();
        let mut i = 0;
        let negative = match text.first() {
            Some(b'-') => {
                i += 1;
                true
            }
            Some(b'+') => {
                i += 1;
                false
            }
            _ => false,
        };
        let from = i;
        let mut value: i128 = 0;
        while let Some(d) = text.get(i).filter(|d| d.is_ascii_digit()) {
            value = (value * 10 + (d - b'0') as i128).min(1 << 70);
            i += 1;
        }
        if negative {
            value = -value;
        }
        if (i == from || i != text.len()) && !text.is_empty() {
            self.messages
                .push((false, format!("non-numeric argument {}", lossy(&text))));
        }
        let (low, high) = if long {
            (i64::MIN as i128, i64::MAX as i128)
        } else {
            (i32::MIN as i128, i32::MAX as i128)
        };
        if value < low || value > high {
            self.messages
                .push((false, "numeric overflow detected".into()));
            if value < i64::MIN as i128 || value > i64::MAX as i128 {
                value = value.clamp(i64::MIN as i128, i64::MAX as i128);
            }
        }
        value as i64
    }

    fn next_float(&mut self) -> f64 {
        let text = self.numeric_text();
        let (value, used) = match hex_float(&text) {
            Some(found) => found,
            None => {
                // the longest prefix that is a number
                let s = String::from_utf8_lossy(&text);
                let end = (1..=s.len())
                    .rev()
                    .find(|&i| {
                        s.is_char_boundary(i)
                            && !s[..i].ends_with(|c: char| {
                                c.is_ascii_alphabetic()
                                    && c != 'f'
                                    && c != 'y'
                                    && c != 'n'
                                    && c != 'N'
                                    && c != 'F'
                                    && c != 'Y'
                            })
                            && s[..i].parse::<f64>().is_ok()
                    })
                    .unwrap_or(0);
                (s[..end].parse().unwrap_or(0.0), end)
            }
        };
        if used != text.len() {
            self.messages
                .push((false, format!("non-numeric argument {}", lossy(&text))));
        }
        if value.is_infinite() && text[..used].iter().any(u8::is_ascii_digit) {
            self.messages
                .push((false, "numeric overflow detected".into()));
        }
        value
    }

    fn next_text(&mut self) -> Vec<u8> {
        self.take().to_vec()
    }

    fn unrecognized(&mut self) {
        let fmt = lossy(self.args[1].text());
        self.messages
            .push((true, format!("unrecognized specifier in `{fmt}'")));
    }
}

fn m4_format(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, None)? {
        return Ok(None);
    }
    let mut cursor = ArgCursor {
        args,
        next: 2,
        messages: Vec::new(),
    };
    let out = format::format(arg(args, 1), &mut cursor);
    for (warning, text) in cursor.messages {
        if warning {
            e.warn(&text)?;
        } else {
            e.error(&text);
        }
    }
    Ok(Some(out))
}

// ---- the system ------------------------------------------------------

fn m4_syscmd(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(1))? {
        return Ok(None);
    }
    if arg(args, 1).is_empty() {
        // nothing to run, and no shell is asked
        e.sysval = 0;
        return Ok(None);
    }
    match e.host.run_command(arg(args, 1), false) {
        Some((_, status)) => e.sysval = status,
        None => {
            e.error(&format!("builtin `{}' is not available here", name(args)));
            e.sysval = 127;
        }
    }
    Ok(None)
}

fn m4_esyscmd(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(1))? {
        return Ok(None);
    }
    if arg(args, 1).is_empty() {
        e.sysval = 0;
        return Ok(None);
    }
    match e.host.run_command(arg(args, 1), true) {
        Some((output, status)) => {
            e.sysval = status;
            Ok(Some(output))
        }
        None => {
            e.error(&format!("builtin `{}' is not available here", name(args)));
            e.sysval = 127;
            Ok(None)
        }
    }
}

fn m4_sysval(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(0))?;
    int_text(e.sysval)
}

fn make_temp(e: &mut Engine, args: &[Arg]) -> Out {
    if !check_args(e, args, 1, Some(1))? {
        return Ok(None);
    }
    match e.host.make_temp(arg(args, 1)) {
        Ok(path) => Ok(Some(e.quoted(&path))),
        Err(err) => {
            e.error(&format!(
                "{}: cannot create tempfile `{}': {err}",
                name(args),
                lossy(arg(args, 1))
            ));
            Ok(None)
        }
    }
}

fn m4_mkstemp(e: &mut Engine, args: &[Arg]) -> Out {
    make_temp(e, args)
}

fn m4_maketemp(e: &mut Engine, args: &[Arg]) -> Out {
    make_temp(e, args)
}

// ---- debugging -------------------------------------------------------

fn m4_traceon(e: &mut Engine, args: &[Arg]) -> Out {
    crate::debug::traceon(e, args, true);
    Ok(None)
}

fn m4_traceoff(e: &mut Engine, args: &[Arg]) -> Out {
    crate::debug::traceon(e, args, false);
    Ok(None)
}

fn m4_debugmode(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(1))?;
    crate::debug::debugmode(e, args.get(1).map(|a| a.text()));
    Ok(None)
}

fn m4_debugfile(e: &mut Engine, args: &[Arg]) -> Out {
    check_args(e, args, 0, Some(1))?;
    // traces go to standard error; redirecting them is the host's business
    Ok(None)
}

fn m4_dumpdef(e: &mut Engine, args: &[Arg]) -> Out {
    crate::debug::dumpdef(e, args);
    Ok(None)
}
