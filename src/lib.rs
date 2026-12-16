//! **rm4** — the m4 macro processor, compatible with GNU m4 1.4.
//!
//! ```
//! let out = rm4::expand_str("define(`hello', `Hello, $1!')hello(`world')\n").unwrap();
//! assert_eq!(out, "Hello, world!\n");
//! ```
//!
//! [`Processor`] runs one m4 session over any number of inputs. What it may
//! touch outside itself — files, shell commands, the standard streams — goes
//! through a [`Host`], so the same engine runs on a command line, inside
//! another program, or in a browser.

mod builtins;
mod debug;
mod engine;
mod eval;
mod format;
mod input;
mod regex;

use std::rc::Rc;

pub use engine::Host;
use engine::{Def, Engine, Stop};

/// How a session is set up; the fields mirror GNU m4's options.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// `-P`: every builtin is named with an `m4_` prefix.
    pub prefix_builtins: bool,
    /// `-G`: no GNU extensions.
    pub traditional: bool,
    /// `-E`: 1 makes a run with warnings fail; 2 stops at the first one.
    pub fatal_warnings: u8,
    /// `-Q`: warnings are not reported.
    pub quiet: bool,
    /// `-s`: `#line` directives in the output.
    pub sync_lines: bool,
    /// `-I`: directories searched by `include`.
    pub include_dirs: Vec<String>,
    /// `-L`: how deep macro calls may nest; 0 for no limit.
    pub nesting_limit: usize,
    /// How deep macro calls may nest before the run stops with m4's
    /// `stack overflow` error; 0 for the default, 250. Calls nest on the
    /// native stack (about 400 bytes a level optimised, 3 KiB in a debug
    /// build): raise this only on a thread whose stack has the room, as
    /// the `rm4` command does.
    pub stack_depth: usize,
    /// `-d`: trace flags (`aeq`, `V`, …).
    pub debug: Option<String>,
    /// `-l`: how many bytes of an argument or an expansion a trace shows;
    /// 0 for all of it.
    pub trace_length: usize,
    /// How many macro calls a run may make before it is stopped; 0 for no
    /// limit. m4 can loop for ever: set this for input that is not trusted.
    pub call_limit: u64,
    /// The name in diagnostics and in `__program__`; `m4` when empty.
    pub program: String,
}

/// One m4 session.
pub struct Processor<'h> {
    engine: Engine<'h>,
    finished: Option<i32>,
}

impl<'h> Processor<'h> {
    pub fn new(host: &'h mut dyn Host, options: &Options) -> Self {
        let mut engine = Engine::new(host);
        engine.prefix_builtins = options.prefix_builtins;
        engine.fatal_warnings = options.fatal_warnings;
        engine.suppress_warnings = options.quiet;
        engine.sync_lines = options.sync_lines;
        engine.include_dirs = options.include_dirs.clone();
        engine.nesting_limit = options.nesting_limit;
        if options.stack_depth > 0 {
            engine.stack_depth = options.stack_depth;
        }
        if !options.program.is_empty() {
            engine.program = options.program.clone();
        }
        if let Some(flags) = &options.debug {
            match debug::parse_flags(flags.as_bytes()) {
                Some(level) => engine.debug_level = level,
                None => {
                    let msg = format!("{}: bad debug flags: `{flags}'\n", engine.program);
                    engine.host.stderr(msg.as_bytes());
                }
            }
        }
        engine.traditional = options.traditional;
        engine.trace_length = options.trace_length;
        engine.call_limit = options.call_limit;
        engine.install_builtins(!options.traditional);
        Processor {
            engine,
            finished: None,
        }
    }

    /// `-D name=value`.
    pub fn define(&mut self, name: &str, value: &str) {
        self.engine.define(
            name.as_bytes(),
            Def::Text(Rc::from(value.as_bytes())),
            false,
        );
    }

    /// `-U name`.
    pub fn undefine(&mut self, name: &str) {
        self.engine.undefine(name.as_bytes());
    }

    /// `-t name`.
    pub fn trace(&mut self, name: &str) {
        self.engine.traced.insert(name.as_bytes().to_vec());
    }

    /// Process `text`; `name` is what diagnostics and `__file__` call it.
    pub fn process(&mut self, name: &str, text: &[u8]) {
        if self.finished.is_some() {
            return;
        }
        if self.engine.debug_level & debug::TRACE_INPUT != 0 {
            self.engine
                .debug_message(&("".into(), 0), &format!("input read from {name}"));
        }
        self.engine.input.push_file(name, text.to_vec());
        if let Err(Stop::Exit(code)) = self.engine.expand_input() {
            self.finished = Some(code);
        }
    }

    /// Process a file found the way `include` finds one. `Err` is the
    /// message for a file that cannot be read.
    pub fn process_file(&mut self, name: &str) -> Result<(), String> {
        if self.finished.is_some() {
            return Ok(());
        }
        match builtins::find_file(&mut self.engine, name.as_bytes()) {
            Ok((path, data)) => {
                self.process(&path, &data);
                Ok(())
            }
            Err(e) => {
                self.engine
                    .error_status(&format!("cannot open `{name}': {e}"));
                Err(e)
            }
        }
    }

    /// End the session: run the text saved by `m4wrap`, bring in the
    /// diversions, and return the exit status.
    pub fn finish(mut self) -> i32 {
        if let Some(code) = self.finished {
            return code;
        }
        self.engine.input.clear_location();
        // wrapped text may wrap more text
        while !self.engine.wrapped.is_empty() {
            let batch = std::mem::take(&mut self.engine.wrapped);
            for (text, at) in batch {
                self.engine.input.push_text(text, at);
            }
            if let Err(Stop::Exit(code)) = self.engine.expand_input() {
                return code;
            }
        }
        self.engine.set_diversion(0);
        self.engine.undivert_all();
        self.engine.status
    }
}

/// A host with no files and no commands, which collects the output.
#[derive(Default)]
pub struct MemoryHost {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// Files `include` can read, by name.
    pub files: std::collections::HashMap<String, Vec<u8>>,
}

impl Host for MemoryHost {
    fn read_file(&mut self, name: &str) -> Result<Vec<u8>, String> {
        self.files
            .get(name)
            .cloned()
            .ok_or_else(|| "No such file or directory".to_string())
    }
    fn run_command(&mut self, _command: &[u8], _capture: bool) -> Option<(Vec<u8>, i32)> {
        None
    }
    fn make_temp(&mut self, _template: &[u8]) -> Result<Vec<u8>, String> {
        Err("Operation not permitted".into())
    }
    fn stderr(&mut self, text: &[u8]) {
        self.stderr.extend_from_slice(text);
    }
    fn stdout(&mut self, text: &[u8]) {
        self.stdout.extend_from_slice(text);
    }
}

/// Expand `source` with the default options and no access to files or
/// commands. `Err` carries the diagnostics when m4 fails.
pub fn expand_str(source: &str) -> Result<String, String> {
    let mut host = MemoryHost::default();
    let mut p = Processor::new(&mut host, &Options::default());
    p.process("stdin", source.as_bytes());
    let status = p.finish();
    if status == 0 {
        Ok(String::from_utf8_lossy(&host.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&host.stderr).into_owned())
    }
}
