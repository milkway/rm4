5: define(`f',`$10 $# [$*] [$@] $x $')f(a,b,`c') f f()
6: ifelse(a,a,1,2,3) ifelse(a,b,1,2,3) ifelse(a,b) ifelse(a) ifelse(a,b,c,d,e,f) ifelse
7: incr() incr(x) incr( 3) incr(3 ) incr(2147483647) decr(-5) len(abc) index(abc,c) index(abc,z) index(abc) substr(abcdef,2) substr(abcdef,2,2) substr(abc,5) substr(abc,-1) substr(abc,1,-1)
8: translit(hello,a-z,A-Z) translit(hello,z-a,A-Z) translit(hello,el) translit(abc,abc,x) translit(a-b,-,+) translit(hello,a-z)
9: define len eval shift x divnum
10: changequote([,])[a] changequote([[,]])[[b]] [c] changequote`'x changequote()`d' changequote`e'
11: define(`g',`<$1>')g( a b , `c' d, (x,y) ,
 z) g(g(1)g(2)) g(`g(1)') defn(`g') define(`h',defn(`g'))h(k)
12: define(`x',`1')pushdef(`x',`2')x popdef(`x')x popdef(`x')x undefine(`g')g(1) define(`',`e') define(`q')[q]
13: regexp(`hello world',`o w') regexp(`hello',`z') regexp(`hello world',`\(o\) \(w\)',`\2\1\&\0') regexp(`ab',`a\|ab') regexp(`aXb',`a.b',`[\&]') regexp(`a
b',`a.b') regexp(`a
b',`^b') regexp(`abc',`[^a]+',`\&') regexp(`a{2}',`a\{2\}') regexp(`aaa',`a\{2\}',`\&') regexp(`foo bar',`\<b',`y') regexp(`foo',`\w+',`\&') regexp(`a+b',`a+b') regexp(`aab',`a+b')
14: patsubst(`hello world',`o',`0') patsubst(`abc',`',`-') patsubst(`abc',`b*',`-') patsubst(`hello',`l+') patsubst(`abc',`\(b\)',`[\1\1]') patsubst(`abc',`x*$',`!') patsubst(`a b',` ',`\\') patsubst(`abc',`b',`\9') patsubst(`abc',`(')
15: format(`%5d|%-5d|%05d|%x|%X|%o|%c|%s|%.2f|%e|%g|%%|%5s|%-5s|%.1s|%+d',1,2,3,255,255,8,65,str,3.14159,1234.5,0.0001,ab,cd,ef,7) format(`%*d',4,5) format(`%d') format(`%s',a,b) format(`%q',1)
16: divert(1)one
divert(2)two
divert(-1)lost
divert`'zero divnum
undivert(2)after2
divert(5)five
divert`'undivert
17: len() len(a,b) define(`n',incr(n)) __file__ __line__ __program__
18: `quoted `nested' text' # comment `not' len(x)
len(abc)# c2
19: errprint(`err
')sysval syscmd(`echo hi; exit 3')sysval esyscmd(`echo out')sysval
20: shift(a,b,c) shift(a) shift() define(`cnt',`$#')cnt(shift(1,2,3)) indir(`cnt',a,b) builtin(`len',abc) indir(`nope') builtin(`nope')
