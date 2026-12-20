---
name: rm4
description: Write, run and debug m4 macros with rm4, an m4 macro processor in Rust compatible with GNU m4 1.4 (command line, Rust library, WebAssembly). Use this skill whenever the user works on an `.m4` file, asks for a text template or code generator in m4, hits an m4 surprise (a word that vanished, a macro that did not expand or expanded twice, "end of file in string", a quoting problem), expands Circuit_macros sources to pic, wants m4 inside a program or in the browser without a shell, or mentions "rm4", "m4", "macro processor", "changequote", "dnl", "divert" — also when they only say "preprocess this file with macros".
license: BSD-2-Clause
metadata:
  version: "0.2"
---

# rm4 — macros in, text out

m4 copies its input to its output, expanding macros on the way. rm4 is m4 as GNU m4
1.4 does it — output, diagnostics and exit status, byte for byte — as a command and
as a library that touches nothing the host does not hand it. Docs:
https://milkway.github.io/rm4/.

You write the `.m4` source, **run it and read the output**, fix, and deliver the source
with the command that expands it. m4 fails quietly: a wrong quote produces plausible
wrong text and exit status 0. The output is the only proof.

## 1. Run

```sh
rm4 file.m4 > out.txt                 # files are read in order; `-` is standard input
rm4 -I macros/ config.m4 file.m4      # -I: where `include` looks; earlier files define, the last is the text
rm4 -D VERSION=1.2 file.m4            # define from the command line
rm4 -P file.m4                        # every builtin is m4_name: safe on prose
rm4 -E file.m4                        # a warning makes the exit status 1 (use it in CI and in checks; -E -E stops at the first)
```

No `rm4`: do not install it yourself. Tell the user it is missing and point them to
https://milkway.github.io/rm4/docs/installation (a Homebrew formula in the tap
`milkway/tap`, the crate `rm4`, a `.deb` and single binaries). The system's `m4` reads the
same sources (GNU m4 1.4; macOS ships an older one that fails on some).

## 2. The five rules that explain most surprises

```m4
define(`greet', `Hello, $1.')dnl
greet(`world')
```

```output
Hello, world.
```

1. **Quotes are `` ` `` and `'`**, and they nest. Quote every argument of `define`:
   an unquoted name that is already a macro is expanded before `define` sees it.
   Each expansion strips one level of quotes.
2. **The output is read again.** What a macro produces is rescanned for more macros.
   Quote what must stay text.
3. **The newline after a definition is output.** End the line with `dnl` (it discards
   through the newline), or put definitions between `divert(-1)` and `divert(0)dnl`.
4. **`(` must touch the name.** `name (x)` calls `name` with no arguments and leaves
   ` (x)` in the text.
5. **Any word that is a macro expands, anywhere** — in prose, in a string of the target
   language, in a `divert(-1)` block. Only `#` comments are left alone (and copied to
   the output). `dnl`, `divert`, `changequote`, `divnum`, `__line__` act even without
   parentheses; most other builtins (`define`, `include`, `index`, `len`, `format`,
   `eval`, `shift`) act only when followed by `(`. On text you do not control, use `-P`.

The details, with examples that are run: `references/m4.md`.

## 3. When the output is wrong

| Symptom | Look at |
|---|---|
| a word disappeared or changed | rule 5: it is a macro (`rm4 -d -t word` shows the call); quote it `` `word' `` or use `-P` |
| a blank line where a definition was | rule 3 |
| `[] (x)` — arguments ignored | rule 4 |
| an argument cut at a comma | commas separate arguments: quote the argument, or wrap it in parentheses. A macro call inside an argument list counts too: its result's commas split the arguments unless the call is quoted |
| a leading blank lost in an argument | unquoted leading whitespace is dropped; trailing is kept. Quote it |
| a macro expanded too early, or twice | missing or one-too-few quotes (rules 1 and 2) |
| `ERROR: end of file in string` | an opening `` ` `` without its `'` — the line number is where the string *starts* |
| `ERROR: end of file in argument list` | a `(` without its `)` |
| it never ends, or `stack overflow` | a macro that produces its own name unquoted; an `include` of the file itself, even inside a comment block |

To see what m4 does: `rm4 -t NAME file.m4` traces every call of one macro (repeat `-t`
for more), and `dumpdef(`NAME')` prints a definition. Traces and errors go to standard
error with `file:line`. An `ERROR` sets exit status 1; a `Warning` does not, unless `-E`.

## 4. Other jobs

| The task | Read |
|---|---|
| the language: arguments, conditionals, loops, diversions, `eval`, strings, includes | `references/m4.md` |
| Circuit_macros: expanding a circuit figure to pic, SVG or LaTeX | `references/circuit-macros.md` |
| m4 inside a program (Rust), in the browser or Node (WebAssembly), untrusted input | `references/embedding.md` |

## 5. Deliver

The `.m4` source, the command line that expands it (with its `-I` and `-D`), and the
output you checked. Say which m4 it needs if it uses GNU extensions (`regexp`,
`patsubst`, `format`, `esyscmd`, `$10` and beyond): rm4 and GNU m4 have them, a
traditional m4 does not.

## Credits

m4 was designed by Brian W. Kernighan and Dennis M. Ritchie. GNU m4, whose behaviour
rm4 follows, was written by René Seindal and is maintained by the GNU project; rm4
shares no code with it. Circuit_macros is by Dwight Aplevich. rm4 is BSD-2-Clause,
https://github.com/milkway/rm4.
