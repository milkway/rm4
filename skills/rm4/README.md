# rm4 — the m4 macro processor, for Claude

A skill that teaches Claude to write, run and debug m4 with
[rm4](https://milkway.github.io/rm4/), an implementation of the m4 macro processor in Rust
that follows GNU m4 1.4. m4 is small and unforgiving: a missing quote, a space before a
parenthesis or a word that happens to be a macro changes the output without any error. The
skill gives Claude five rules, a table from symptom to cause, and examples whose output is
printed next to them, so that it expands what it writes and reads the result before it
answers.

## What it contains

- `SKILL.md` — how to run, the five rules, symptoms and causes, what to deliver.
- `references/m4.md` — definitions, quoting and rescanning, conditionals, loops, one list
  feeding several outputs, diversions, strings, files, and the words that bite.
- `references/circuit-macros.md` — expanding Dwight Aplevich's Circuit_macros for rpic or dpic.
- `references/embedding.md` — rm4 as a Rust library and as an npm package; untrusted input.
- `scripts/check_snippets.py` — expands every example and compares it, byte for byte, with
  the output printed in the skill; the project's CI runs it, and it also passes with GNU m4.
- `evals/` — three tasks with graders, for `claude plugin eval`.

## What it needs and what it does on your machine

The skill has no hooks, no MCP server and no network access of its own. It asks Claude to
run the `rm4` command line program, which you install yourself (Homebrew, a `.deb`,
`cargo install rm4`, or a binary from the releases page); GNU `m4` works for nearly
everything in it too. m4 reads the files you name and writes text. Its `syscmd` and
`esyscmd` macros run shell commands when a source uses them, as in any m4: read a source
you did not write before expanding it, or use the library with a host that refuses them.

## Install

In Claude Code: `/plugin marketplace add milkway/rpic-lang`, then `/plugin install rm4@milkway`.

## Credits and licence

m4 is Brian W. Kernighan and Dennis M. Ritchie's; GNU m4 is the reference rm4 is tested
against. rm4 and this skill are by André Leite, under the BSD 2-Clause licence.
