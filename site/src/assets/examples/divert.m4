define(`note', `divert(1)* $1
divert(0)')dnl
First paragraph.
note(`remember the appendix')dnl
Second paragraph.
note(`and the index')dnl

Notes:
undivert(1)dnl
