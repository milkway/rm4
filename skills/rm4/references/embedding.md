# m4 inside a program

rm4 is a library first. A macro reaches the outside world only through one trait,
`rm4::Host` (files, commands, temporary files, the two output streams), so the
program that embeds it decides what a source may touch.

## Rust

```toml
[dependencies]
rm4 = "0.1"
```

```rust
use rm4::{MemoryHost, Options, Processor};

fn main() -> Result<(), String> {
    // one call: no files, no commands
    let out = rm4::expand_str("define(`hi', `Hello, $1.')hi(`world')")?;
    // out is "Hello, world."

    // a session: files handed in, a limit on the work
    let mut host = MemoryHost::default();
    host.files.insert("lib.m4".into(), b"define(`twice', `$1 $1')".to_vec());
    let options = Options { call_limit: 1_000_000, ..Options::default() };
    let mut m4 = Processor::new(&mut host, &options);
    m4.define("NAME", "Ada");                 // -D
    m4.process_file("lib.m4")?;               // a file the host serves
    m4.process("page", b"twice(NAME)\n");     // text, with the name diagnostics use
    let status = m4.finish();                 // m4wrap text, diversions, exit status
    // status is 0 and host.stdout holds b"Ada Ada\n"; host.stderr holds the diagnostics
    Ok(())
}
```

`Options` mirrors the command line: `prefix_builtins` (`-P`), `traditional` (`-G`),
`fatal_warnings`, `quiet`, `sync_lines`, `include_dirs`, `nesting_limit`, `debug`,
`trace_length`, plus `call_limit` and `stack_depth`. For real files and a shell,
implement `Host` (five methods: `read_file`, `run_command`, `make_temp`, `stdout`,
`stderr`); `MemoryHost` is the one that has neither.

## JavaScript (browser and Node)

```js
import { ready, expand } from PACKAGE;   // the npm package named below, as a string
await ready();
const r = expand("include(`colors.m4')The colour is sky.\n", {
  files: { 'lib/colors.m4': "define(`sky', `blue')dnl\n" },
  include: ['lib'],            // -I
  define: { VERSION: '1.2' },  // -D
  callLimit: 1_000_000,
});
r.output;        // "The colour is blue.\n"
r.diagnostics;   // warnings, errors and traces, as m4 writes them
r.status;        // 0; a failing run does not throw
```

The npm package is `@strategicprojects/rm4`. The WebAssembly module has no imports: a macro
reads only the `files` given and `syscmd` has nothing to run. Other options:
`inputs`, `undefine`, `prefixBuiltins`, `traditional`, `synclines`, `quiet`,
`fatalWarnings`, `nestingLimit`, `debug`, `trace`, `stackDepth`.

## Input you do not trust

m4 is a programming language; a source can loop for ever and, with a shell, run
anything.

- **Never the command line with files and a shell.** Use `MemoryHost` (or the
  WebAssembly module): no files but the ones given, no commands.
- **Set `call_limit`** (`callLimit`): the run stops after that many macro calls.
- **Recursion** stops at 250 nested calls in the library (m4's `stack overflow`
  error, output kept). The `rm4` command allows 100 000 on a thread with a large
  stack; an embedder that raises `stack_depth` must give the stack too.
- Regular expressions are bounded (a search with back-references gives up after 20
  million steps), and so are `eval`'s padding and nesting.

## Differences from GNU m4 worth knowing

Not implemented: frozen state (`-F`, `-R`), `changeword`, `debugfile`. Regular
expressions have no locale (UTF-8 always). A runaway recursion stops with the same
`stack overflow` message instead of crashing. Everything else is compared with GNU m4
1.4.21 byte for byte; the list is in the README.
