m4wrap(`first
')m4wrap(`second `m4wrap(`inner
')'
')dnl
divert(1)diverted one
divert(2)diverted two
divert`'define(`cat',`$1$2')cat(`de',`fine')(`joined',`yes')joined
define(`a',`def')define(`defx',`one word')a()x a`'x ax
before exit
