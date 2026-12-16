define(`for', `ifelse(eval($2 <= $3), 1,
  `pushdef(`$1', `$2')$4`'popdef(`$1')for(`$1', incr($2), `$3', `$4')')')dnl
for(`i', 1, 5, `i squared is eval(i * i)
')dnl
