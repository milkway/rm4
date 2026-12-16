# @strategicprojects/rm4

[m4](https://milkway.github.io/rm4/), the macro processor, in the browser
and in Node: [rm4](https://github.com/milkway/rm4) compiled to WebAssembly.
It writes what GNU m4 1.4 writes — output, diagnostics and exit status — and
has no dependencies.

The module has **no imports**. A macro can read only the files you hand to
`expand`, and `syscmd` has nothing to run, so untrusted input can do nothing
but produce text.

```sh
npm install @strategicprojects/rm4
```

```js
import { ready, expand } from '@strategicprojects/rm4';

await ready();

const r = expand("define(`hi', `Hello, $1!')hi(`world')\n");
r.output;       // "Hello, world!\n"
r.diagnostics;  // "" — warnings, errors and traces
r.status;       // 0
```

## Files and options

```js
const r = expand("include(`colors.m4')The sky is sky.\n", {
  files: { 'lib/colors.m4': "define(`sky', `blue')dnl\n" },
  include: ['lib'],            // -I
  define: { VERSION: '1.2' },  // -D
  callLimit: 1_000_000,        // stop a macro that never ends
});
```

| Option | m4 | |
|---|---|---|
| `files` | | what `include` can read, by name (strings or bytes) |
| `inputs` | `FILE…` | files to process before the source |
| `define`, `undefine` | `-D`, `-U` | |
| `include` | `-I` | |
| `prefixBuiltins` | `-P` | builtins are `m4_define`, … |
| `traditional` | `-G` | no GNU extensions |
| `synclines` | `-s` | `#line` lines |
| `quiet`, `fatalWarnings` | `-Q`, `-E` | |
| `nestingLimit` | `-L` | |
| `debug`, `trace`, `traceLength` | `-d`, `-t`, `-l` | |
| `callLimit` | | how many macro calls a run may make |
| `stackDepth` | | how deep macro calls may nest (default 500; a deeper run is an m4 error) |
| `name`, `program` | | names used in diagnostics |

`expand` is synchronous and returns `{ output, diagnostics, status, bytes }`.
A failing run does not throw: the status says so and the output up to that
point is there. `expandAsync` loads the module and expands in one call, and
`ready(source)` takes a URL, a `Response`, bytes or a compiled module when
your bundler wants to place the `.wasm` itself (it is exported as
`@strategicprojects/rm4/rm4.wasm`).

m4 is a programming language and a macro can loop for ever; a synchronous
call that loops blocks its thread. For input you did not write, set
`callLimit`, or run rm4 in a worker.

## Circuit_macros

rm4 was written to run [Circuit_macros](https://ctan.org/pkg/circuit-macros)
where there is no m4. Give it the library's files and a configuration, and
the result is pic for [rpic](https://rpic.dev) or dpic:

```js
const pic = expand(source, { files: circuitMacros, inputs: ['svg.m4'] }).output;
```

BSD 2-Clause. GNU m4 is the reference rm4 is tested against; no code of it
is part of rm4.
