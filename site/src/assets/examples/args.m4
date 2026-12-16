define(`show', `$# arguments: first [$1], all [$*]')dnl
show(a, b, c)
show()
show
define(`last', `ifelse($#, 1, `$1', `last(shift($@))')')dnl
last(one, two, three)
