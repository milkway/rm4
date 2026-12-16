1: eval(1+2*3) eval(2**10) eval(10/3) eval(-10/3) eval(10%3) eval(-10%3) eval(1<2) eval(2<=2) eval(3>4) eval(3>=4) eval(1==1) eval(1!=1) eval(6&3) eval(6|3) eval(6^3) eval(~6) eval(!6) eval(!0) eval(1&&0) eval(1||0) eval((1+2)*3) eval(1<<4) eval(-16>>2) eval(0x7fffffff+1) eval(2**31) eval(2**32) eval(0**0) eval(2**-1) eval(5%0) eval(1+) eval(+) eval(()) eval((1) eval(1)) eval(a) eval(1++) eval(1+=2) eval(09) eval(0x) eval(0b2) eval(0r2:101) eval(0r37:1) eval(0r1:111) eval(1 +	2) eval(--1) eval(- -1) eval(!!5) eval(1,37) eval(1,0) eval(255,16) eval(-255,16,4) eval(7,1) eval(1,10,-1) eval(1,x) eval(5,,3) eval(`5',`',`')
2: eval(1?2:3) eval(1 == 1 == 1) eval(3 > 2 > 1) eval(1 << 32) eval(1 << -1) eval(2147483647 * 2) eval(-2147483648 / -1) eval(-2147483648 % -1) eval(010 + 0X10 + 0B10)
3: substr(`hello',1,3) substr(`hello',0) substr(`hello',5) substr(`hello',4,9) substr(`hello',x) substr(`hello',1,x) substr(`hello') substr() substr(`hello',`',2)
4: index(`hello',`l') index(`hello',`') index(`',`a') index(`',`') len(`') len(`héllo')
5: translit(`abcdef',`a-c',`x') translit(`abcdef',`a-c',`A-Z') translit(`abc',`a-') translit(`abc',`-a',`XY') translit(`a.b',`.',`--') translit(`hello',`lo',`01') translit(`abc',`aab',`xyz') translit(`abc',`c-a',`123') translit(`abc')
6: incr(-1) incr(+5) decr(0) incr(1.5) incr(0x10) incr(99999999999) incr(`
1') incr(1,2)
7: ifdef(`define',`y',`n') ifdef(`nope',`y',`n') ifdef(`nope',`y') ifdef(`nope') ifdef(`a',`b',`c',`d')
8: define(`a',`A')define(`b',`a')b defn(`b') defn(`a',`b') defn(`nope') defn(`define') defn(`a',`define') defn()
9: define(`loop',`ifelse($1,0,,`$1 loop(decr($1))')')loop(5)
10: define(`rev',`ifelse($#,0,,$#,1,``$1'',`rev(shift($@)),`$1'')')rev(a,b,c,d)
11: pushdef(`s',1)pushdef(`s',2)pushdef(`s',3)s popdef(`s')s popdef(`s',`s')s popdef(`nope') undefine(`a',`b')a b
12: changecom(`/*',`*/')/* c `q' len(x) */ len(x) # not comment len(yy)
changecom# `x' len(z)
changecom(`#')# c len(z)
13: changequote(<<,>>)<<a `b' len(x)>> len(<<xy>>) changequote(`,')`ok' changequote(q,q)qxq changequote`'
14: divert(3)3
divert(1)1
divert(2)2
divert(0)divnum undivert(2,1) undivert(3)undivert(3)[undivert(9)]
divert(-5)gone
divert`'divnum divert(x)divnum divert()divnum
15: m4wrap(`w1
')m4wrap(`m4wrap(`w3
')w2
')dnl
16: define(`e1',`$1$1')e1(e1(x)) define(`a1',`$2')a1(1,(2,3)) a1(1,`2,3') a1(1,2,3) a1(1, ( 2 ) ) define(`q1',``$1'')q1(len(x)) q1(`len(x)')
17: `'`'x`' `a'`b' ``a'' `a `b' c' `` ''
18: define(`n1',)n1[n1()] define(`n2',``$0':$1:$2')n2 n2() n2(a) n2(a,b,c) define(`n3',`$#')n3 n3() n3(,) n3((,))
19: format(`%s %s',`a',`b') format(`%5.2f',`3.14159') format(`%d %d',`07',`0x1f') format(`%x',`-1') format(`%c%c',`72',`105') format(`%10.3e|',`12345.678') format(`%G %g %g %g',`1e-10',`100000',`1000000',`0.5') format(`%#x %#o %+d % d',`255',`8',`5',`5') format(`%-8s|%8s|',`ab',`cd') format(`%03d|%-3d|%3d',`5',`5',`5') format(`%.3s',`abcdef') format(`%5%') format(`%a',`1') format(`%.0f %.0f',`0.5',`1.5') format(`%ld %hhd',`5',`6') format(`abc%')
20: errprint(`a',`b')errprint()
