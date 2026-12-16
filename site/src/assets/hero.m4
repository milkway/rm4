define(`repeat', `ifelse(eval($1 > 0), 1,
  `$2`'repeat(decr($1), `$2')')')dnl
define(`row', `| repeat($1, `* ')format(`%*s', eval(2 * (5 - $1)), `')|')dnl
define(`pyramid', `ifelse(eval($1 <= $2), 1,
  `row($1)
pyramid(incr($1), $2)')')dnl
pyramid(1, 5)dnl
upper: translit(`macro processor', `a-z', `A-Z')
sum:   eval(2 ** 10 + 0x10)
