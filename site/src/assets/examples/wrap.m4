m4wrap(`-- end of input, 'counter` items
')dnl
define(`counter', 0)dnl
define(`item', `define(`counter', incr(counter))counter. $1')dnl
item(`first')
item(`second')
