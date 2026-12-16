include(`lib.m4')from_inc(x) __file__ __line__
sinclude(`nope.m4')include(`nope.m4')after
undivert(`inc/lib.m4')undivert(`nope')
define(`foo',`bar')traceon(`foo')foo(1,`2') traceoff(`foo')foo
dumpdef(`foo',`define',`nope')
debugmode(`V')foo debugmode
m4exit(3)
never
