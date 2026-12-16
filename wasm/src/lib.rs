//! rm4 behind three exported functions. The caller (js/index.js) writes a
//! request into memory it got from `rm4_alloc`, calls `rm4_run`, reads the
//! response and gives both buffers back with `rm4_free`.
//!
//! A request is a sequence of records, in the order they take effect:
//!
//! ```text
//! tag: u8, then one or two fields, each u32 length (little endian) + bytes
//!   F name content   a file `include` can read
//!   O key value      an option, by its name below
//!   D name value     define a macro          (-D)
//!   U name           undefine a macro        (-U)
//!   T name           trace a macro           (-t)
//!   S name text      process this text; `name` is what diagnostics call it
//!   P name           process a file, found the way `include` finds one
//! ```
//!
//! Options come before the first D, U, T, S or P. The response is the
//! exit status (i32), then standard output and standard error, each u32
//! length + bytes. `rm4_run` returns a pointer to a u32 with the
//! response's length, followed by the response.

use rm4::{MemoryHost, Options, Processor};

#[unsafe(no_mangle)]
pub extern "C" fn rm4_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len.max(1));
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// # Safety
/// `ptr` and `len` are what `rm4_alloc` was called with and returned, or
/// the pointer `rm4_run` returned with the length it reported plus 4.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rm4_free(ptr: *mut u8, len: usize) {
    drop(unsafe { Vec::from_raw_parts(ptr, 0, len.max(1)) });
}

/// # Safety
/// `ptr` points to `len` bytes written by the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rm4_run(ptr: *const u8, len: usize) -> *mut u8 {
    let request = unsafe { std::slice::from_raw_parts(ptr, len) };
    let (status, stdout, stderr) = run(request);
    let body = 4 + 4 + stdout.len() + 4 + stderr.len();
    let mut out = Vec::with_capacity(4 + body);
    out.extend_from_slice(&(body as u32).to_le_bytes());
    out.extend_from_slice(&status.to_le_bytes());
    out.extend_from_slice(&(stdout.len() as u32).to_le_bytes());
    out.extend_from_slice(&stdout);
    out.extend_from_slice(&(stderr.len() as u32).to_le_bytes());
    out.extend_from_slice(&stderr);
    debug_assert_eq!(out.len(), out.capacity());
    let p = out.as_mut_ptr();
    std::mem::forget(out);
    p
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn tag(&mut self) -> Option<u8> {
        let t = *self.data.get(self.at)?;
        self.at += 1;
        Some(t)
    }
    fn field(&mut self) -> Result<&'a [u8], String> {
        let bad = || "malformed request".to_string();
        let n = self.data.get(self.at..self.at + 4).ok_or_else(bad)?;
        let n = u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize;
        self.at += 4;
        let end = self.at.checked_add(n).ok_or_else(bad)?;
        let f = self.data.get(self.at..end).ok_or_else(bad)?;
        self.at = end;
        Ok(f)
    }
    fn text(&mut self) -> Result<String, String> {
        Ok(String::from_utf8_lossy(self.field()?).into_owned())
    }
}

enum Step<'a> {
    Define(String, String),
    Undefine(String),
    Trace(String),
    Text(String, &'a [u8]),
    File(String),
}

fn run(request: &[u8]) -> (i32, Vec<u8>, Vec<u8>) {
    let mut host = MemoryHost::default();
    match session(request, &mut host) {
        Ok(status) => (status, host.stdout, host.stderr),
        Err(msg) => (2, Vec::new(), format!("rm4: {msg}\n").into_bytes()),
    }
}

fn session(request: &[u8], host: &mut MemoryHost) -> Result<i32, String> {
    let mut r = Reader {
        data: request,
        at: 0,
    };
    // The module is linked with an 8 MiB stack (.cargo/config.toml), but
    // the calls themselves live on the host's stack: V8 gives up near
    // 3 000 nested macro calls, so the guard stays well below.
    let mut options = Options {
        stack_depth: 500,
        ..Options::default()
    };
    let mut steps = Vec::new();
    while let Some(tag) = r.tag() {
        match tag {
            b'F' => {
                let name = r.text()?;
                host.files.insert(name, r.field()?.to_vec());
            }
            b'O' => {
                let key = r.text()?;
                let value = r.text()?;
                let number = || {
                    value
                        .parse::<u64>()
                        .map_err(|_| format!("option {key}: not a number: {value}"))
                };
                match key.as_str() {
                    "prefix_builtins" => options.prefix_builtins = value == "1",
                    "traditional" => options.traditional = value == "1",
                    "quiet" => options.quiet = value == "1",
                    "sync_lines" => options.sync_lines = value == "1",
                    "fatal_warnings" => options.fatal_warnings = number()? as u8,
                    "nesting_limit" => options.nesting_limit = number()? as usize,
                    "stack_depth" => options.stack_depth = number()? as usize,
                    "trace_length" => options.trace_length = number()? as usize,
                    "call_limit" => options.call_limit = number()?,
                    "include" => options.include_dirs.push(value),
                    "debug" => options.debug = Some(value),
                    "program" => options.program = value,
                    _ => return Err(format!("unknown option {key}")),
                }
            }
            b'D' => steps.push(Step::Define(r.text()?, r.text()?)),
            b'U' => steps.push(Step::Undefine(r.text()?)),
            b'T' => steps.push(Step::Trace(r.text()?)),
            b'S' => steps.push(Step::Text(r.text()?, r.field()?)),
            b'P' => steps.push(Step::File(r.text()?)),
            _ => return Err("malformed request".into()),
        }
    }
    let mut m4 = Processor::new(host, &options);
    for step in steps {
        match step {
            Step::Define(name, value) => m4.define(&name, &value),
            Step::Undefine(name) => m4.undefine(&name),
            Step::Trace(name) => m4.trace(&name),
            Step::Text(name, text) => m4.process(&name, text),
            // a file that cannot be read is reported and the run goes on
            Step::File(name) => drop(m4.process_file(&name)),
        }
    }
    Ok(m4.finish())
}
