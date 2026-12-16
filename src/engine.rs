//! The macro processor: tokens, the symbol table, argument collection and
//! expansion.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use crate::builtins;
use crate::input::{Input, Peek};

/// Index into the table of builtins (`builtins::TABLE`).
pub(crate) type BuiltinId = usize;

/// Why processing stopped before the end of the input.
#[derive(Debug)]
pub(crate) enum Stop {
    /// `m4exit`, or a fatal error: leave with this status.
    Exit(i32),
}

pub(crate) type Flow<T = ()> = Result<T, Stop>;

/// A macro definition.
#[derive(Clone)]
pub(crate) enum Def {
    Text(Rc<[u8]>),
    Builtin(BuiltinId),
}

/// One argument of a macro call.
#[derive(Clone)]
pub(crate) enum Arg {
    Text(Vec<u8>),
    /// A builtin's definition, as produced by `defn`.
    Builtin(BuiltinId),
}

impl Arg {
    /// The text of the argument; a builtin token reads as empty.
    pub(crate) fn text(&self) -> &[u8] {
        match self {
            Arg::Text(t) => t,
            Arg::Builtin(_) => b"",
        }
    }
}

enum Token {
    Eof,
    /// Text that is copied through: a quoted string (without its outer
    /// quotes), a comment, or a single character.
    Text(Vec<u8>),
    Word(Vec<u8>),
    Open,
    Comma,
    Close,
    Builtin(BuiltinId),
}

/// What the host lets the processor do outside itself.
pub trait Host {
    /// Read a file named by `include`, `sinclude`, `undivert` or the command
    /// line. `Err` carries the message to report (`No such file or directory`).
    fn read_file(&mut self, name: &str) -> Result<Vec<u8>, String>;
    /// Run a shell command for `syscmd` (`capture == false`: its output goes
    /// straight to standard output) or `esyscmd` (`capture == true`). Returns
    /// the captured output and the exit status; `None` when commands are not
    /// available.
    fn run_command(&mut self, command: &[u8], capture: bool) -> Option<(Vec<u8>, i32)>;
    /// Create a temporary file from a template ending in `XXXXXX`.
    fn make_temp(&mut self, template: &[u8]) -> Result<Vec<u8>, String>;
    /// Write to standard error.
    fn stderr(&mut self, text: &[u8]);
    /// Write to standard output (diversion 0).
    fn stdout(&mut self, text: &[u8]);
}

pub(crate) struct Engine<'h> {
    pub(crate) host: &'h mut dyn Host,
    pub(crate) input: Input,
    pub(crate) symbols: HashMap<Vec<u8>, Vec<Def>>,
    pub(crate) traced: std::collections::HashSet<Vec<u8>>,
    pub(crate) lquote: Vec<u8>,
    pub(crate) rquote: Vec<u8>,
    pub(crate) bcomm: Vec<u8>,
    pub(crate) ecomm: Vec<u8>,
    /// Current diversion; negative discards.
    pub(crate) divnum: i32,
    pub(crate) diversions: BTreeMap<i32, Vec<u8>>,
    pub(crate) wrapped: Vec<Vec<u8>>,
    pub(crate) sysval: i32,
    pub(crate) program: String,
    pub(crate) include_dirs: Vec<String>,
    /// Status to leave with when the input ends normally.
    pub(crate) status: i32,
    /// `-E`: once, a warning makes the run fail; twice, it ends it.
    pub(crate) fatal_warnings: u8,
    pub(crate) suppress_warnings: bool,
    pub(crate) prefix_builtins: bool,
    pub(crate) sync_lines: bool,
    /// For `-s`: the input line the output is known to be at; -1 when
    /// unknown.
    pub(crate) out_line: i64,
    pub(crate) at_line_start: bool,
    pub(crate) debug_level: u32,
    pub(crate) nesting_limit: usize,
    depth: usize,
    calls: u64,
    /// Where the macro call being run started: its diagnostics point there.
    call_at: Option<crate::input::Location>,
    /// Where the token read last started.
    token_at: crate::input::Location,
    /// A trace line that is not finished yet.
    pub(crate) trace_line: Vec<u8>,
}

/// How deep calls may nest before the run is given up as runaway recursion.
const MAX_DEPTH: usize = 100_000;

fn is_word_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// C's `isspace` in the C locale.
pub(crate) fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

impl<'h> Engine<'h> {
    pub(crate) fn new(host: &'h mut dyn Host) -> Self {
        Engine {
            host,
            input: Input::default(),
            symbols: HashMap::new(),
            traced: Default::default(),
            lquote: b"`".to_vec(),
            rquote: b"'".to_vec(),
            bcomm: b"#".to_vec(),
            ecomm: b"\n".to_vec(),
            divnum: 0,
            diversions: BTreeMap::new(),
            wrapped: Vec::new(),
            sysval: 0,
            program: "m4".into(),
            include_dirs: Vec::new(),
            status: 0,
            fatal_warnings: 0,
            suppress_warnings: false,
            prefix_builtins: false,
            sync_lines: false,
            out_line: -1,
            at_line_start: true,
            debug_level: 0,
            nesting_limit: 0,
            depth: 0,
            calls: 0,
            call_at: None,
            token_at: ("".into(), 0),
            trace_line: Vec::new(),
        }
    }

    /// How deeply nested the macro call being expanded is.
    pub(crate) fn depth(&self) -> usize {
        self.depth
    }

    pub(crate) fn set_call_at(
        &mut self,
        at: Option<crate::input::Location>,
    ) -> Option<crate::input::Location> {
        std::mem::replace(&mut self.call_at, at)
    }

    pub(crate) fn next_call_id(&mut self) -> u64 {
        self.calls += 1;
        self.calls
    }

    // ---- diagnostics -------------------------------------------------

    /// Where the call being run started, or where the input is.
    pub(crate) fn here(&self) -> crate::input::Location {
        match &self.call_at {
            Some(at) => at.clone(),
            None => self.input.location(),
        }
    }

    fn report(&mut self, text: &str) {
        let (file, line) = self.here();
        let mut msg = self.program.clone().into_bytes();
        msg.push(b':');
        if line > 0 {
            msg.extend_from_slice(file.as_bytes());
            msg.extend_from_slice(format!(":{line}:").as_bytes());
        }
        msg.push(b' ');
        msg.extend_from_slice(text.as_bytes());
        msg.push(b'\n');
        self.host.stderr(&msg);
    }

    /// A warning: reported unless `-Q`; fatal with `-E`.
    pub(crate) fn warn(&mut self, text: &str) -> Flow {
        if !self.suppress_warnings {
            self.report(&format!("Warning: {text}"));
        }
        match self.fatal_warnings {
            0 => Ok(()),
            1 => {
                self.status = 1;
                Ok(())
            }
            _ => Err(Stop::Exit(1)),
        }
    }

    /// An error that does not stop processing.
    pub(crate) fn error(&mut self, text: &str) {
        self.report(text);
    }

    /// An error that does not stop processing but makes m4 fail at the end.
    pub(crate) fn error_status(&mut self, text: &str) {
        self.report(text);
        self.status = 1;
    }

    pub(crate) fn fatal<T>(&mut self, text: &str) -> Flow<T> {
        self.input_events();
        self.report(&format!("ERROR: {text}"));
        Err(Stop::Exit(1))
    }

    // ---- output ------------------------------------------------------

    pub(crate) fn shipout(&mut self, text: &[u8]) {
        if text.is_empty() || self.divnum < 0 {
            return;
        }
        if self.sync_lines {
            self.shipout_synced(text);
            return;
        }
        self.emit(text);
    }

    fn emit(&mut self, text: &[u8]) {
        if self.divnum == 0 {
            self.host.stdout(text);
        } else {
            self.diversions
                .entry(self.divnum)
                .or_default()
                .extend_from_slice(text);
        }
    }

    /// `-s`: a `#line` directive wherever an output line does not come from
    /// the input line after the previous one's. One call is one token.
    fn shipout_synced(&mut self, text: &[u8]) {
        if std::mem::take(&mut self.input.file_changed) {
            self.out_line = -1;
        }
        let (file, line) = self.token_at.clone();
        if line > 0 && self.at_line_start {
            self.at_line_start = false;
            self.out_line += 1;
            if self.out_line != line as i64 {
                let mut s = format!("#line {line}");
                if self.out_line < 1 && !file.is_empty() {
                    s.push_str(&format!(" \"{file}\""));
                }
                s.push('\n');
                self.emit(s.as_bytes());
                self.out_line = line as i64;
            }
        }
        for &b in text {
            if self.at_line_start {
                self.at_line_start = false;
                self.out_line += 1;
            }
            self.emit(&[b]);
            if b == b'\n' {
                self.at_line_start = true;
            }
        }
    }

    /// Change the current diversion; the output position is unknown after.
    pub(crate) fn set_diversion(&mut self, n: i32) {
        self.divnum = n;
        self.out_line = -1;
    }

    /// Append diversion `n` to the current output and empty it.
    pub(crate) fn undivert(&mut self, n: i32) {
        if n == self.divnum || n <= 0 {
            return;
        }
        if let Some(text) = self.diversions.remove(&n) {
            self.insert_raw(&text);
        }
    }

    /// Output that is not subject to line synchronisation.
    pub(crate) fn insert_raw(&mut self, text: &[u8]) {
        if text.is_empty() || self.divnum < 0 {
            return;
        }
        self.emit(text);
        if self.sync_lines {
            self.out_line = -1;
            self.at_line_start = text.last() == Some(&b'\n');
        }
    }

    pub(crate) fn undivert_all(&mut self) {
        let keys: Vec<i32> = self.diversions.keys().copied().collect();
        for k in keys {
            self.undivert(k);
        }
    }

    // ---- symbols -----------------------------------------------------

    pub(crate) fn lookup(&self, name: &[u8]) -> Option<&Def> {
        self.symbols.get(name).and_then(|s| s.last())
    }

    pub(crate) fn define(&mut self, name: &[u8], def: Def, push: bool) {
        let stack = self.symbols.entry(name.to_vec()).or_default();
        if !push {
            stack.pop();
        }
        stack.push(def);
    }

    pub(crate) fn undefine(&mut self, name: &[u8]) {
        self.symbols.remove(name);
    }

    pub(crate) fn popdef(&mut self, name: &[u8]) {
        if let Some(stack) = self.symbols.get_mut(name) {
            stack.pop();
            if stack.is_empty() {
                self.symbols.remove(name);
            }
        }
    }

    /// Install the builtins and the platform macros.
    pub(crate) fn install_builtins(&mut self, gnu: bool) {
        for (id, b) in builtins::TABLE.iter().enumerate() {
            if b.gnu && !gnu {
                continue;
            }
            let name = if self.prefix_builtins {
                format!("m4_{}", b.name)
            } else {
                b.name.to_string()
            };
            self.define(name.as_bytes(), Def::Builtin(id), false);
        }
        let platform: &[&str] = if gnu {
            &["__gnu__", "__unix__"]
        } else {
            &["unix"]
        };
        for name in platform {
            let name = if self.prefix_builtins && !name.starts_with("__") {
                format!("m4_{name}")
            } else {
                name.to_string()
            };
            self.define(name.as_bytes(), Def::Text(Rc::from(&b""[..])), false);
        }
    }

    // ---- tokens ------------------------------------------------------

    /// A line for the `i` and `p` debug flags.
    pub(crate) fn debug_message(&mut self, at: &crate::input::Location, text: &str) {
        let mut msg = b"m4debug:".to_vec();
        if at.1 > 0 {
            if self.debug_level & crate::debug::TRACE_FILE != 0 {
                msg.extend_from_slice(at.0.as_bytes());
                msg.push(b':');
            }
            if self.debug_level & crate::debug::TRACE_LINE != 0 {
                msg.extend_from_slice(format!("{}:", at.1).as_bytes());
            }
        }
        msg.push(b' ');
        msg.extend_from_slice(text.as_bytes());
        msg.push(b'\n');
        self.host.stderr(&msg);
    }

    /// Report the files that ended since the last call (`i` debug flag).
    fn input_events(&mut self) {
        if self.input.reverted.is_empty() {
            return;
        }
        for (ended, parent) in std::mem::take(&mut self.input.reverted) {
            if self.debug_level & crate::debug::TRACE_INPUT != 0 {
                let text = match parent {
                    Some((file, line)) => format!("input reverted to {file}, line {line}"),
                    None => "input exhausted".to_string(),
                };
                self.debug_message(&ended, &text);
            }
        }
    }

    fn next_token(&mut self) -> Flow<Token> {
        let peeked = self.input.peek();
        self.input_events();
        let first = match peeked {
            Peek::Eof => return Ok(Token::Eof),
            Peek::Builtin => return Ok(Token::Builtin(self.input.take_builtin())),
            Peek::Byte(b) => b,
        };
        self.token_at = self.input.location();
        // a comment is copied through, delimiters included
        if !self.bcomm.is_empty() && self.input.looking_at(&self.bcomm.clone()) {
            let mut text = self.bcomm.clone();
            self.input.skip(text.len());
            let ecomm = self.ecomm.clone();
            loop {
                if self.input.looking_at(&ecomm) {
                    self.input.skip(ecomm.len());
                    text.extend_from_slice(&ecomm);
                    break;
                }
                match self.input.peek() {
                    Peek::Byte(_) => text.push(self.input.bump()),
                    Peek::Builtin => self.input.skip_builtin(),
                    // a comment may run to the end of the input
                    Peek::Eof => break,
                }
            }
            return Ok(Token::Text(text));
        }
        if is_word_start(first) {
            let mut word = vec![self.input.bump()];
            while let Peek::Byte(b) = self.input.peek() {
                if !is_word_byte(b) {
                    break;
                }
                word.push(self.input.bump());
            }
            return Ok(Token::Word(word));
        }
        if !self.lquote.is_empty() && self.input.looking_at(&self.lquote.clone()) {
            let (lq, rq) = (self.lquote.clone(), self.rquote.clone());
            let started = self.token_at.clone();
            self.input.skip(lq.len());
            let mut text = Vec::new();
            let mut level = 1usize;
            loop {
                // the closing quote is looked for first: with identical
                // delimiters a string cannot nest
                if self.input.looking_at(&rq) {
                    self.input.skip(rq.len());
                    level -= 1;
                    if level == 0 {
                        break;
                    }
                    text.extend_from_slice(&rq);
                } else if self.input.looking_at(&lq) {
                    self.input.skip(lq.len());
                    level += 1;
                    text.extend_from_slice(&lq);
                } else {
                    match self.input.peek() {
                        Peek::Byte(_) => text.push(self.input.bump()),
                        Peek::Builtin => self.input.skip_builtin(),
                        Peek::Eof => {
                            self.call_at = Some(started);
                            return self.fatal("end of file in string");
                        }
                    }
                }
            }
            return Ok(Token::Text(text));
        }
        self.input.bump();
        Ok(match first {
            b'(' => Token::Open,
            b',' => Token::Comma,
            b')' => Token::Close,
            other => Token::Text(vec![other]),
        })
    }

    // ---- expansion ---------------------------------------------------

    /// Read and expand everything on the input.
    pub(crate) fn expand_input(&mut self) -> Flow {
        loop {
            match self.next_token()? {
                Token::Eof => return Ok(()),
                Token::Text(t) => self.shipout(&t),
                Token::Open => self.shipout(b"("),
                Token::Comma => self.shipout(b","),
                Token::Close => self.shipout(b")"),
                Token::Builtin(_) => {}
                Token::Word(w) => {
                    if !self.expand_word(&w)? {
                        self.shipout(&w);
                    }
                }
            }
        }
    }

    /// Expand `word` when it names a macro that is called here. Returns
    /// `false` when the word is plain text.
    fn expand_word(&mut self, word: &[u8]) -> Flow<bool> {
        let def = match self.lookup(word) {
            Some(d) => d.clone(),
            None => return Ok(false),
        };
        // not the place the input is at now: looking ahead may have left the
        // text this word came from
        let started = self.token_at.clone();
        let has_args = matches!(self.input.peek(), Peek::Byte(b'('));
        if let Def::Builtin(id) = def
            && builtins::TABLE[id].needs_args
            && !has_args
        {
            return Ok(false);
        }
        self.depth += 1;
        if self.nesting_limit > 0 && self.depth > self.nesting_limit {
            let limit = self.nesting_limit;
            self.call_at = Some(started);
            self.report(&format!(
                "recursion limit of {limit} exceeded, use -L<N> to change it"
            ));
            return Err(Stop::Exit(1));
        }
        if self.depth > MAX_DEPTH {
            // GNU m4 runs out of C stack here
            let msg = format!("{}: stack overflow\n", self.program);
            self.host.stderr(msg.as_bytes());
            return Err(Stop::Exit(1));
        }
        let call_id = self.next_call_id();
        let traced = self.traced.contains(word) || self.debug_level & crate::debug::TRACE_ALL != 0;
        let mut args = vec![Arg::Text(word.to_vec())];
        if traced {
            crate::debug::trace_before_args(self, call_id, &args, &started);
        }
        if has_args {
            self.input.bump();
            while self.collect_argument(&mut args, &started)? {}
        }
        let outer = self.call_at.replace(started.clone());
        if traced {
            crate::debug::trace_pre(self, call_id, &args);
        }
        let expansion = match def {
            Def::Builtin(id) => (builtins::TABLE[id].func)(self, &args)?,
            Def::Text(body) => Some(self.substitute(&body, &args)),
        };
        if traced {
            crate::debug::trace_post(self, call_id, &args, expansion.as_deref());
        }
        self.call_at = outer;
        if let Some(text) = expansion {
            self.input.push_text(text, started);
        }
        self.depth -= 1;
        Ok(true)
    }

    /// Collect one argument; returns whether another follows.
    fn collect_argument(
        &mut self,
        args: &mut Vec<Arg>,
        started: &crate::input::Location,
    ) -> Flow<bool> {
        // leading unquoted whitespace is not part of an argument
        while let Peek::Byte(b) = self.input.peek() {
            if !is_space(b) {
                break;
            }
            self.input.bump();
        }
        let mut text = Vec::new();
        let mut builtin = None;
        let mut level = 0usize;
        let more = loop {
            match self.next_token()? {
                Token::Eof => {
                    self.call_at = Some(started.clone());
                    return self.fatal("end of file in argument list");
                }
                Token::Comma if level == 0 => break true,
                Token::Close if level == 0 => break false,
                Token::Comma => text.push(b','),
                Token::Open => {
                    level += 1;
                    text.push(b'(');
                }
                Token::Close => {
                    level -= 1;
                    text.push(b')');
                }
                Token::Text(t) => text.extend_from_slice(&t),
                Token::Word(w) => {
                    if !self.expand_word(&w)? {
                        text.extend_from_slice(&w);
                    }
                }
                Token::Builtin(id) => {
                    // only an argument that is nothing else carries it
                    if text.is_empty() {
                        builtin = Some(id);
                    }
                }
            }
        };
        args.push(match builtin {
            Some(id) if text.is_empty() => Arg::Builtin(id),
            _ => Arg::Text(text),
        });
        Ok(more)
    }

    /// The expansion of a user macro: `$1`…, `$#`, `$*`, `$@`, `$0`.
    fn substitute(&self, body: &[u8], args: &[Arg]) -> Vec<u8> {
        let mut out = Vec::with_capacity(body.len());
        let mut i = 0;
        while i < body.len() {
            let b = body[i];
            if b != b'$' || i + 1 == body.len() {
                out.push(b);
                i += 1;
                continue;
            }
            match body[i + 1] {
                d if d.is_ascii_digit() => {
                    let mut j = i + 1;
                    let mut n = 0usize;
                    while j < body.len() && body[j].is_ascii_digit() {
                        n = n
                            .saturating_mul(10)
                            .saturating_add((body[j] - b'0') as usize);
                        j += 1;
                    }
                    if let Some(a) = args.get(n) {
                        out.extend_from_slice(a.text());
                    }
                    i = j;
                }
                b'#' => {
                    out.extend_from_slice((args.len() - 1).to_string().as_bytes());
                    i += 2;
                }
                c @ (b'*' | b'@') => {
                    for (k, a) in args.iter().enumerate().skip(1) {
                        if k > 1 {
                            out.push(b',');
                        }
                        if c == b'@' {
                            out.extend_from_slice(&self.lquote);
                            out.extend_from_slice(a.text());
                            out.extend_from_slice(&self.rquote);
                        } else {
                            out.extend_from_slice(a.text());
                        }
                    }
                    i += 2;
                }
                _ => {
                    out.push(b'$');
                    i += 1;
                }
            }
        }
        out
    }

    /// `text` between the current quote delimiters.
    pub(crate) fn quoted(&self, text: &[u8]) -> Vec<u8> {
        let mut v = self.lquote.clone();
        v.extend_from_slice(text);
        v.extend_from_slice(&self.rquote);
        v
    }

    /// Discard input through the next newline (`dnl`).
    pub(crate) fn skip_line(&mut self) -> Flow {
        loop {
            match self.input.peek() {
                Peek::Byte(_) => {
                    if self.input.bump() == b'\n' {
                        return Ok(());
                    }
                }
                Peek::Builtin => self.input.skip_builtin(),
                Peek::Eof => {
                    return self.warn("end of file treated as newline");
                }
            }
        }
    }

    /// Call the macro `def` with ready-made arguments (`indir`, `builtin`).
    pub(crate) fn call(&mut self, def: &Def, args: &[Arg]) -> Flow<Option<Vec<u8>>> {
        match def {
            Def::Builtin(id) => (builtins::TABLE[*id].func)(self, args),
            Def::Text(body) => Ok(Some(self.substitute(body, args))),
        }
    }
}
