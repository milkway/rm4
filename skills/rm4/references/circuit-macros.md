# Circuit_macros with rm4

[Circuit_macros](https://ece.uwaterloo.ca/~aplevich/Circuit_macros/), by Dwight
Aplevich, is a library of m4 macros that draws electric circuits. m4 turns the source
into **pic**; a pic processor (dpic, rpic) draws it. rm4 does the m4 half and gives the
same text as GNU m4.

```sh
rm4 -I "$CM" svg.m4 fig.m4 | rpic -t > fig.svg   # SVG: the default; $…$ labels typeset
rm4 -I "$CM" svg.m4 fig.m4 > fig.pic          # the pic text, to keep or to read
rm4 -I "$CM" svg.m4 fig.m4 | dpic -v > fig.svg   # dpic: no TeX in SVG, labels drawn as typed
rm4 -I "$CM" pgf.m4 fig.m4 | dpic -g > fig.tex   # TikZ/PGF for LaTeX
```

- `$CM` is the Circuit_macros directory: a full TeX Live has it at
  `texmf-dist/doc/latex/circuit-macros` (slim installs such as TinyTeX leave it out);
  otherwise https://ctan.org/pkg/circuit-macros.
- **The first file is the configuration** and says who will read the pic: `svg.m4`
  (SVG), `pgf.m4` (TikZ), `pstricks.m4`, `mpost.m4`, `postscript.m4`, `gpic.m4`. It
  must match the pic processor's output flag (`dpic -v`, `-g`, `-p`, …). The wrong
  pair gives labels with raw TeX or broken text, not an error.
- `rpic -I "$CM" svg.m4 fig.m4` does the two halves in one command: rpic carries rm4
  inside. Use plain `rm4` when you want to see or keep the pic text.

A source looks like this:

```m4 skip
.PS
cct_init
elen = 0.75
Origin: Here
   source(up_ elen, AC); llabel($-$,$v_i$,$+$)
   resistor(right_ elen); llabel(,$R$,)
   dot
   { line right_ elen/2; "$v_o$" ljust }
   capacitor(down_ elen); rlabel(,$C$,)
   dot
   { line right_ elen/2 }
   line to Origin
   ground(at Origin)
.PE
```

- **Labels are TeX**: write them `$v_i$`, the polarity signs too (`$-$`, `$+$`: a typed
  `-` is a hyphen). With `svg.m4` they reach the pic processor as
  strings: `rpic -t` typesets them; plain `rpic` and `dpic -v` draw the characters as
  written (`v_i`, or the dollars too). With `pgf.m4` LaTeX typesets them.
  So an SVG is drawn with `rpic -t`. Do not trade the TeX labels for `svg_sub(…)`, a
  Unicode minus or plain letters to suit `dpic -v`: use dpic for SVG only when the user
  asks for dpic, and say then that the labels are not typeset.
- **Look at the drawing** before delivering: `rsvg-convert -z 3 -b white fig.svg -o
  fig.png` and read the PNG. Labels on top of a symbol (`clabel` on a capacitor) and
  missing junction dots only show there.

## What goes wrong

| Symptom | Cause |
|---|---|
| `rm4: cannot open `svg.m4'` on standard error, and `cct_init` and the element names come out as plain text | the libraries were not found: no `-I "$CM"`, or the configuration file is missing from the command line. In a pipe the exit status is the last command's: read standard error |
| a word in a label vanished or turned into pic code | it is a Circuit_macros macro (`resistor`, `source`, `dot`, `line`-like names, `up_`): quote it `` `resistor' `` |
| `ERROR: end of file in string`, at a line far above the mistake's effect | a backquote `` ` `` in a label or a comment-free line opens a quote that never closes (an apostrophe alone is harmless). The line reported is where the string starts |
| pic reports an error at a line that is not in the source | pic's line numbers are those of the expanded text: keep `fig.pic` and look there. (`rm4 -s` adds `#line` markers for a tool that reads them, such as `dune pic --synclines`; rpic and dpic do not, and fail on that text) |
| the run never ends | an `include(fig.m4)` of the file itself, even in a `divert(-1)` comment block |
| Apple's `/usr/bin/m4` fails with `end of file in comment` | it is too old for Circuit_macros; rm4 and GNU m4 1.4.19+ are not |

To write Circuit_macros figures well (the elements, their arguments, placement), the
manual is `Circuit_macros.pdf` in the same directory. To draw the result, the rpic
skill; to simulate it, the dune skill (`libspice.m4`).
