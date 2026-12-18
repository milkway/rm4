# Philosophy

m4 is a Unix tool: Brian Kernighan and Dennis Ritchie designed it at Bell
Labs in the 1970s. rm4 is written the way the tools of that room were
written, as Kernighan describes it in *UNIX: A History and a Memoir* (2019),
chapter 9, around four maxims that Doug McIlroy published in 1978. In
short: make each program do one thing well; expect its output to become
the input of another program; build to be tried early and throw away the
clumsy parts; use tools to lighten the work. Kernighan calls them "maxims
to program by, though not always observed".

## One thing: macros in, text out

rm4 expands macros. It does not know what the text it produces is for. It
draws no circuit and configures no build; pic, TeX or a shell script are
all the same to it. The programs that do know come after it:

```sh
rm4 -I "$CM" svg.m4 fig.m4 | rpic --svg > fig.svg
```

## A filter, and a library that decides nothing

The command reads files or standard input and writes the expansion to
standard output; messages go to standard error in GNU m4's own format, and
the exit status says whether the run succeeded. It never asks a question.

As a library, rm4 does the same job and leaves every other decision to the
program that calls it. Files, shell commands and the standard streams go
through one trait, `Host`. The host decides what a macro may touch: the
command line gives it the file system and a shell, a web page gives it a
handful of files in memory and no shell at all. rm4 has no dependencies,
so linking it brings in nothing else.

## Text

Input is text, output is text, and nothing in between is kept in a format
of its own. A macro file can be read without rm4, compared with `diff` and
kept in version control.

## Programs that write programs

"Programs that write programs" is one of the ideas Kernighan lists as the
legacy of Unix, and a macro processor is the plainest case of it: a short
source that writes a long one. Circuit_macros is the example rm4 was made
for: a library of m4 macros that writes the pic for a circuit.

## An existing language is not ours to improve

Kernighan notes that a program with users cannot change in any incompatible
way. m4 has had users for almost fifty years, so rm4 adds nothing to the
language and changes nothing in it. GNU m4 1.4.21 is the reference: the
tests compare standard output, standard error and exit status with what
GNU m4 produces, byte for byte. Where the two differ, rm4 is wrong, or the
difference is listed on the compatibility page.

## Tools before effort

We do not argue about what m4 should do; we run GNU m4 and compare. A
script regenerates the expected output of every test from the reference,
and another runs the Circuit_macros examples through both programs and
measures the time of each.

## Where we fall short

rm4 does not yet implement frozen state (`-F`, `-R`), and it carries the
options GNU m4 grew over the years, because compatibility asks for them.
What it will not grow is a job of its own: no builtin that GNU m4 does not
have, no knowledge of the text it expands.

## Sources

- Brian W. Kernighan, *UNIX: A History and a Memoir*, Kindle Direct
  Publishing, 2019. Chapter 9, "Legacy".
- M. D. McIlroy, E. N. Pinson and B. A. Tague, "UNIX Time-Sharing System:
  Foreword", *The Bell System Technical Journal* 57(6), 1978.
- Brian W. Kernighan and Dennis M. Ritchie, "The M4 Macro Processor",
  Bell Laboratories, 1977.

The same principles guide [rpic](https://rpic.dev/docs/philosophy/), which
draws what rm4 expands.
