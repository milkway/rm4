define(`a', `b')define(`b', `c')dnl
a
define(`show', `[$1]')dnl
show(a)
show(`a')
show(``a'')
