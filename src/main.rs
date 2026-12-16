//! The `rm4` command: GNU m4's command line.

use std::io::{Read, Write};
use std::process::{Command, Stdio};

use rm4::{Host, Options, Processor};

struct System {
    out: std::io::BufWriter<std::io::Stdout>,
}

impl Host for System {
    fn read_file(&mut self, name: &str) -> Result<Vec<u8>, String> {
        std::fs::read(name).map_err(|e| os_message(&e))
    }

    fn run_command(&mut self, command: &[u8], capture: bool) -> Option<(Vec<u8>, i32)> {
        // what was written so far comes before the command's own output
        let _ = self.out.flush();
        let mut cmd = shell(command);
        cmd.stdin(Stdio::inherit()).stderr(Stdio::inherit());
        // `syscmd` writes where m4 writes; only `esyscmd` is captured
        let (stdout, exit) = if capture {
            let output = cmd.stdout(Stdio::piped()).output().ok()?;
            (output.stdout, output.status)
        } else {
            (Vec::new(), cmd.stdout(Stdio::inherit()).status().ok()?)
        };
        Some((stdout, exit_code(exit)))
    }

    fn make_temp(&mut self, template: &[u8]) -> Result<Vec<u8>, String> {
        if !template.ends_with(b"XXXXXX") {
            // the placeholder is completed to six characters
            let have = template.iter().rev().take_while(|&&b| b == b'X').count();
            let mut t = template.to_vec();
            t.resize(t.len() + 6 - have, b'X');
            return self.make_temp(&t);
        }
        let stem = &template[..template.len() - 6];
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64)
            ^ (std::process::id() as u64) << 32;
        const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
        let mut state = seed | 1;
        for _ in 0..100 {
            let mut name = stem.to_vec();
            for _ in 0..6 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                name.push(CHARS[(state % CHARS.len() as u64) as usize]);
            }
            let path = String::from_utf8_lossy(&name).into_owned();
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            match options.open(&path) {
                Ok(_) => return Ok(name),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(os_message(&e)),
            }
        }
        Err("File exists".into())
    }

    fn stderr(&mut self, text: &[u8]) {
        let _ = self.out.flush();
        let _ = std::io::stderr().write_all(text);
    }

    fn stdout(&mut self, text: &[u8]) {
        let _ = self.out.write_all(text);
    }
}

/// The command interpreter with `command` to run: `/bin/sh -c` on Unix.
#[cfg(unix)]
fn shell(command: &[u8]) -> Command {
    use std::os::unix::ffi::OsStrExt;
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c").arg(std::ffi::OsStr::from_bytes(command));
    cmd
}

/// The command interpreter with `command` to run: `cmd /C` on Windows.
#[cfg(not(unix))]
fn shell(command: &[u8]) -> Command {
    let mut cmd = Command::new("cmd");
    cmd.arg("/C").arg(String::from_utf8_lossy(command).as_ref());
    cmd
}

#[cfg(unix)]
fn exit_code(exit: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    match exit.code() {
        Some(code) => code,
        // killed by a signal: GNU m4 reports the signal number << 8
        None => exit.signal().unwrap_or(0) << 8,
    }
}

#[cfg(not(unix))]
fn exit_code(exit: std::process::ExitStatus) -> i32 {
    exit.code().unwrap_or(1)
}

/// The system's message for an I/O error, without Rust's "(os error N)".
fn os_message(e: &std::io::Error) -> String {
    let s = e.to_string();
    match s.find(" (os error") {
        Some(i) => s[..i].to_string(),
        None => s,
    }
}

/// The stack of the thread that runs m4, and how deep calls may nest on
/// it: 10 KiB a level, several times what a level takes.
const STACK: usize = 1 << 30;
const STACK_DEPTH: usize = 100_000;

const HELP: &str = "\
Usage: rm4 [OPTION]... [FILE]...
Expand the macros in each FILE, in order, and write the result to standard
output. Without a FILE, or for the FILE `-', standard input is read.

  -D, --define=NAME[=VALUE]    define NAME before reading the files
  -U, --undefine=NAME          remove the definition of NAME
  -I, --include=DIRECTORY      also look for included files in DIRECTORY
  -s, --synclines              write `#line NUMBER FILE' lines
  -P, --prefix-builtins        every builtin is called m4_NAME
  -G, --traditional            no GNU extensions
  -g, --gnu                    GNU extensions (the default; undoes -G)
  -E, --fatal-warnings         once: fail if anything was reported;
                               twice: stop at the first report
  -Q, --quiet, --silent        no warnings about the number of arguments
  -L, --nesting-limit=NUMBER   how deep calls may nest [0: no limit]
  -d, --debug[=FLAGS]          what traces show (default `aeq')
  -t, --trace=NAME             trace NAME once it is defined
  -l, --arglength=NUMBER       how much of each argument a trace shows
      --help                   show this help
      --version                show the version

Accepted and ignored, for compatibility: -B, -H, -S, -T, -W, -i, -e.
Not implemented: -F/--freeze-state, -R/--reload-state, --debugfile.
";

enum Action {
    Define(String, String),
    Undefine(String),
    Trace(String),
    File(String),
}

fn usage_error(program: &str, message: &str) -> ! {
    eprintln!("{program}: {message}");
    eprintln!("Try `{program} --help' for more information.");
    std::process::exit(1);
}

fn main() {
    let mut args = std::env::args();
    let program = args.next().unwrap_or_else(|| "rm4".into());
    let args: Vec<String> = args.collect();
    let mut options = Options {
        stack_depth: STACK_DEPTH,
        program: program.clone(),
        ..Options::default()
    };
    if let Ok(path) = std::env::var("M4PATH") {
        options
            .include_dirs
            .extend(path.split(':').filter(|d| !d.is_empty()).map(String::from));
    }
    let mut env_dirs = std::mem::take(&mut options.include_dirs);
    let mut actions = Vec::new();
    let define = |v: &str| match v.split_once('=') {
        Some((n, val)) => Action::Define(n.into(), val.into()),
        None => Action::Define(v.into(), String::new()),
    };

    let mut i = 0;
    let mut only_files = false;
    while i < args.len() {
        let a = &args[i];
        i += 1;
        if only_files || a == "-" || !a.starts_with('-') {
            actions.push(Action::File(a.clone()));
            continue;
        }
        if a == "--" {
            only_files = true;
            continue;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (long, None),
            };
            let need = |i: &mut usize| -> String {
                value.clone().unwrap_or_else(|| {
                    *i += 1;
                    args.get(*i - 1).cloned().unwrap_or_else(|| {
                        usage_error(&program, &format!("option '--{name}' requires an argument"))
                    })
                })
            };
            match name {
                "help" => {
                    print!("{HELP}");
                    return;
                }
                "version" => {
                    println!("rm4 {}", env!("CARGO_PKG_VERSION"));
                    return;
                }
                "fatal-warnings" => options.fatal_warnings += 1,
                "prefix-builtins" => options.prefix_builtins = true,
                "quiet" | "silent" => options.quiet = true,
                "synclines" => options.sync_lines = true,
                "traditional" => options.traditional = true,
                "gnu" => options.traditional = false,
                "interactive" => {}
                "define" => actions.push(define(&need(&mut i))),
                "undefine" => actions.push(Action::Undefine(need(&mut i))),
                "include" => options.include_dirs.push(need(&mut i)),
                "trace" => actions.push(Action::Trace(need(&mut i))),
                "nesting-limit" => {
                    options.nesting_limit = need(&mut i).parse().unwrap_or(0);
                }
                "debug" => options.debug = Some(value.clone().unwrap_or_default()),
                "arglength" => options.trace_length = need(&mut i).parse().unwrap_or(0),
                "word-regexp" | "hashsize" => {
                    need(&mut i);
                }
                "freeze-state" | "reload-state" | "debugfile" | "error-output" => {
                    usage_error(&program, &format!("option `--{name}' is not implemented"));
                }
                _ => usage_error(&program, &format!("unrecognized option '--{name}'")),
            }
            continue;
        }
        // a cluster of short options
        let cluster: Vec<char> = a[1..].chars().collect();
        let mut k = 0;
        while k < cluster.len() {
            let c = cluster[k];
            k += 1;
            let rest: String = cluster[k..].iter().collect();
            let need = |i: &mut usize, k: &mut usize| -> String {
                if !rest.is_empty() {
                    *k = cluster.len();
                    rest.clone()
                } else {
                    *i += 1;
                    args.get(*i - 1).cloned().unwrap_or_else(|| {
                        usage_error(&program, &format!("option requires an argument -- '{c}'"))
                    })
                }
            };
            match c {
                'E' => options.fatal_warnings += 1,
                'P' => options.prefix_builtins = true,
                'Q' => options.quiet = true,
                's' => options.sync_lines = true,
                'G' => options.traditional = true,
                'g' => options.traditional = false,
                'i' | 'e' => {}
                'D' => actions.push(define(&need(&mut i, &mut k))),
                'U' => actions.push(Action::Undefine(need(&mut i, &mut k))),
                'I' => options.include_dirs.push(need(&mut i, &mut k)),
                't' => actions.push(Action::Trace(need(&mut i, &mut k))),
                'L' => options.nesting_limit = need(&mut i, &mut k).parse().unwrap_or(0),
                'd' => {
                    options.debug = Some(rest.clone());
                    k = cluster.len();
                }
                'l' => options.trace_length = need(&mut i, &mut k).parse().unwrap_or(0),
                'B' | 'H' | 'S' | 'T' | 'W' => {
                    // sizes of tables this implementation does not have
                    if rest.is_empty() {
                        i += 1;
                    }
                    k = cluster.len();
                }
                'F' | 'R' | 'o' => {
                    usage_error(&program, &format!("option `-{c}' is not implemented"))
                }
                _ => usage_error(&program, &format!("invalid option -- '{c}'")),
            }
        }
    }
    // -I directories come before M4PATH
    options.include_dirs.append(&mut env_dirs);
    if !actions.iter().any(|a| matches!(a, Action::File(_))) {
        actions.push(Action::File("-".into()));
    }

    let run = move || -> i32 {
        let mut host = System {
            out: std::io::BufWriter::new(std::io::stdout()),
        };
        let status = {
            let mut p = Processor::new(&mut host, &options);
            for action in actions {
                match action {
                    Action::Define(n, v) => p.define(&n, &v),
                    Action::Undefine(n) => p.undefine(&n),
                    Action::Trace(n) => p.trace(&n),
                    Action::File(f) if f == "-" => {
                        let mut data = Vec::new();
                        let _ = std::io::stdin().read_to_end(&mut data);
                        p.process("stdin", &data);
                    }
                    Action::File(f) => {
                        let _ = p.process_file(&f);
                    }
                }
            }
            p.finish()
        };
        let _ = host.out.flush();
        status
    };
    // macro calls nest on the native stack: give them room
    let status = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(run)
        .ok()
        .and_then(|h| h.join().ok())
        .unwrap_or(2);
    std::process::exit(status);
}
