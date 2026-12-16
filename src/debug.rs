//! `traceon`, `traceoff`, `debugmode` and `dumpdef`.

use crate::builtins;
use crate::engine::{Arg, Def, Engine};

pub(crate) const TRACE_ARGS: u32 = 1; // a
pub(crate) const TRACE_EXPANSION: u32 = 2; // e
pub(crate) const TRACE_QUOTE: u32 = 4; // q
pub(crate) const TRACE_ALL: u32 = 8; // t
pub(crate) const TRACE_LINE: u32 = 16; // l
pub(crate) const TRACE_FILE: u32 = 32; // f
pub(crate) const TRACE_PATH: u32 = 64; // p
pub(crate) const TRACE_CALL: u32 = 128; // c
pub(crate) const TRACE_INPUT: u32 = 256; // i
pub(crate) const TRACE_CALLID: u32 = 512; // x
pub(crate) const DEFAULT: u32 = TRACE_ARGS | TRACE_EXPANSION | TRACE_QUOTE;

/// The flags named by a `-d`/`debugmode` string; `None` for an unknown one.
pub(crate) fn parse_flags(s: &[u8]) -> Option<u32> {
    if s.is_empty() {
        return Some(DEFAULT);
    }
    let mut level = 0;
    for &c in s {
        level |= match c {
            b'a' => TRACE_ARGS,
            b'e' => TRACE_EXPANSION,
            b'q' => TRACE_QUOTE,
            b't' => TRACE_ALL,
            b'l' => TRACE_LINE,
            b'f' => TRACE_FILE,
            b'p' => TRACE_PATH,
            b'c' => TRACE_CALL,
            b'i' => TRACE_INPUT,
            b'x' => TRACE_CALLID,
            b'V' => 1023,
            _ => return None,
        };
    }
    Some(level)
}

pub(crate) fn debugmode(e: &mut Engine, arg: Option<&[u8]>) {
    let Some(arg) = arg else {
        e.debug_level = 0;
        return;
    };
    let (mode, flags) = match arg.first() {
        Some(b'+') => (b'+', &arg[1..]),
        Some(b'-') => (b'-', &arg[1..]),
        _ => (b'=', arg),
    };
    match parse_flags(flags) {
        None => e.error(&format!(
            "Debugmode: bad debug flags: `{}'",
            String::from_utf8_lossy(arg)
        )),
        Some(level) => match mode {
            b'+' => e.debug_level |= level,
            b'-' => e.debug_level &= !level,
            _ => e.debug_level = level,
        },
    }
}

pub(crate) fn traceon(e: &mut Engine, args: &[Arg], on: bool) {
    if args.len() == 1 {
        if on {
            e.traced = e.symbols.keys().cloned().collect();
        } else {
            e.traced.clear();
        }
        return;
    }
    for a in &args[1..] {
        if on {
            e.traced.insert(a.text().to_vec());
        } else {
            e.traced.remove(a.text());
        }
    }
}

fn header(e: &Engine, id: u64) -> Vec<u8> {
    let mut out = b"m4trace:".to_vec();
    let (file, line) = e.here();
    if e.debug_level & TRACE_FILE != 0 && line > 0 {
        out.extend_from_slice(file.as_bytes());
        out.push(b':');
    }
    if e.debug_level & TRACE_LINE != 0 && line > 0 {
        out.extend_from_slice(format!("{line}:").as_bytes());
    }
    out.extend_from_slice(format!(" -{}- ", e.depth()).as_bytes());
    if e.debug_level & TRACE_CALLID != 0 {
        out.extend_from_slice(format!("id {id}: ").as_bytes());
    }
    out
}

fn show(e: &Engine, out: &mut Vec<u8>, text: &[u8]) {
    let (text, cut) = match e.trace_length {
        n if n > 0 && text.len() > n => (&text[..n], true),
        _ => (text, false),
    };
    show_whole(e, out, text);
    if cut {
        // inside the quotes
        let quote = if e.debug_level & TRACE_QUOTE != 0 {
            e.rquote_len()
        } else {
            0
        };
        let at = out.len() - quote;
        out.splice(at..at, *b"...");
    }
}

fn show_whole(e: &Engine, out: &mut Vec<u8>, text: &[u8]) {
    if e.debug_level & TRACE_QUOTE != 0 {
        out.extend_from_slice(&e.quoted(text));
    } else {
        out.extend_from_slice(text);
    }
}

fn flush(e: &mut Engine) {
    let mut line = std::mem::take(&mut e.trace_line);
    line.push(b'\n');
    e.host.stderr(&line);
}

/// With the `c` flag: the call is announced before its arguments are read.
pub(crate) fn trace_before_args(
    e: &mut Engine,
    id: u64,
    args: &[Arg],
    started: &crate::input::Location,
) {
    if e.debug_level & TRACE_CALL != 0 {
        let outer = e.set_call_at(Some(started.clone()));
        let mut out = header(e, id);
        e.set_call_at(outer);
        out.extend_from_slice(args[0].text());
        out.extend_from_slice(b" ...");
        e.trace_line = out;
        flush(e);
    }
}

/// The call with its arguments. Without the `c` flag the line stays open
/// for `trace_post` to add the expansion.
pub(crate) fn trace_pre(e: &mut Engine, id: u64, args: &[Arg]) {
    let mut out = header(e, id);
    out.extend_from_slice(args[0].text());
    if args.len() > 1 && e.debug_level & TRACE_ARGS != 0 {
        out.push(b'(');
        for (i, a) in args.iter().enumerate().skip(1) {
            if i > 1 {
                out.extend_from_slice(b", ");
            }
            match a {
                Arg::Text(t) => show(e, &mut out, t),
                Arg::Builtin(id) => {
                    out.extend_from_slice(format!("<{}>", builtins::TABLE[*id].name).as_bytes())
                }
            }
        }
        out.push(b')');
    }
    e.trace_line = out;
    if e.debug_level & TRACE_CALL != 0 {
        e.trace_line.extend_from_slice(b" -> ???");
        flush(e);
    }
}

pub(crate) fn trace_post(e: &mut Engine, id: u64, args: &[Arg], expansion: Option<&[u8]>) {
    if e.debug_level & TRACE_CALL != 0 {
        let mut out = header(e, id);
        out.extend_from_slice(args[0].text());
        if args.len() > 1 {
            out.extend_from_slice(b"(...)");
        }
        e.trace_line = out;
    }
    if e.debug_level & TRACE_EXPANSION != 0
        && let Some(text) = expansion.filter(|t| !t.is_empty())
    {
        let mut out = std::mem::take(&mut e.trace_line);
        out.extend_from_slice(b" -> ");
        show(e, &mut out, text);
        e.trace_line = out;
    }
    flush(e);
}

pub(crate) fn dumpdef(e: &mut Engine, args: &[Arg]) {
    let mut names: Vec<Vec<u8>> = if args.len() == 1 {
        e.symbols.keys().cloned().collect()
    } else {
        args[1..].iter().map(|a| a.text().to_vec()).collect()
    };
    // what is missing is reported first, in the order given; then what
    // is defined, sorted
    for name in &names.clone() {
        if e.lookup(name).is_none() {
            e.error(&format!(
                "undefined macro `{}'",
                String::from_utf8_lossy(name)
            ));
        }
    }
    names.sort();
    for name in names {
        let Some(def) = e.lookup(&name).cloned() else {
            continue;
        };
        let mut out = name.clone();
        out.extend_from_slice(b":\t");
        match def {
            Def::Text(t) => {
                show(e, &mut out, &t);
            }
            Def::Builtin(id) => {
                out.extend_from_slice(format!("<{}>", builtins::TABLE[id].name).as_bytes())
            }
        }
        out.push(b'\n');
        e.host.stderr(&out);
    }
}
