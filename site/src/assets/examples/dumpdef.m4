define(`area', `eval($1 * $2)')dnl
pushdef(`area', `overridden')dnl
area(3, 4)
popdef(`area')dnl
area(3, 4)
defn(`area')
