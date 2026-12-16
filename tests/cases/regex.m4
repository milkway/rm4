1: regexp(`abc',`b*') regexp(`abc',`x*',`[\&]') regexp(`abcabc',`\(abc\)*',`\&|\1') regexp(`foobar',`\(foo\|foobar\)',`\1') regexp(`foobar',`\(fo*\)\(o*bar\)',`\1|\2') regexp(`aaa',`\(a*\)\(a*\)',`\1|\2') regexp(`ab',`\(a\|ab\)\(c\|bcd\)*',`\1|\2') regexp(`xyz',`\(x\)?\(y\)?\(q\)?',`\1|\2|\3')
2: regexp(`a.c',`a\.c') regexp(`a*c',`a\*c') regexp(`abc',`[a-c]+',`\&') regexp(`a-c',`[a\-c]+',`\&') regexp(`a]c',`[]a]+',`\&') regexp(`a^c',`[a^]+',`\&') regexp(`abc',`[^]a]+',`\&') regexp(`a\c',`[\]+',`\&') regexp(`ABC',`[[:upper:]]+',`\&') regexp(`ab1',`[[:alpha:][:digit:]]+',`\&') regexp(`x',`[[:foo:]]')
3: regexp(`one two',`\w+',`\&') regexp(`one two',`\W',`[\&]') regexp(`one two',`\bt',`\&') regexp(`one two',`e\b',`\&') regexp(`one two',`\Bn',`\&') regexp(`one two',`o\>',`\&') regexp(`one two',`\<t\w*',`\&') regexp(`a b',`\s',`[\&]') regexp(`a b',`\S+$',`\&')
3b: changequote([,])regexp([ab],[\`a],[\&]) regexp([ab],[b\'],[\&]) regexp([ab],[\`b]) regexp([a
b],[b\'],[\&]) regexp([a
b],[\`b])changequote
4: regexp(`a^b',`a^b') regexp(`a$b',`a$b') regexp(`ab',`^a\|b$',`\&') regexp(`xab',`\(^a\)') regexp(`ab',`a\($\)') regexp(`a
b
c',`^b$') regexp(`abc',`^') regexp(`abc',`$') regexp(`',`^$') regexp(`*a',`*a') regexp(`a',`\(*a\)') regexp(`+',`^+') regexp(`a**',`a**',`\&') regexp(`a+?',`a+?',`\&')
5: regexp(`aa',`\(a\)\1') regexp(`abab',`\(ab\)\1',`\&') regexp(`ab',`\(a\)\2') regexp(`a',`\(') regexp(`a',`\)') regexp(`a',`[a') regexp(`a',`a\') regexp(`a',`[z-a]') regexp(`a{1,2}',`a\{1,2\}',`\&') regexp(`a|b',`a|b',`\&') regexp(`(a)',`(a)',`\&') regexp(`a{',`a{',`\&')
6: patsubst(`hello world',`\w+',`<\&>') patsubst(`hello',`^',`>') patsubst(`hello',`$',`<') patsubst(`a
b',`^',`> ') patsubst(`aaa',`a*',`x') patsubst(`baaac',`a*',`x') patsubst(`abc',`\(.\)',`\1\1') patsubst(`abc',`.',`\\&') patsubst(`abc',`b',`\') patsubst(`abc',`b',`\x') patsubst(`abc',`',`') patsubst(`',`',`x') patsubst(`',`a*',`x') patsubst(`abc',`c$\|^a',`X') patsubst(`foo bar',`\<.',`X') patsubst(`a b c',` ') patsubst(`abc',`[',`x') patsubst(`abc')
7: patsubst(`aXbXc',`X',`\0\0') patsubst(`abcabc',`\(a\)\(b\)\(c\)',`\3\2\1') patsubst(`abc',`\(x\)?b',`[\1]') patsubst(`aaa',`a\|aa',`x') patsubst(`ab',`\(a\)\|b',`[\1]')
8: regexp(`héllo',`h.llo') regexp(`aXb',`a[^X]b') regexp(`a
b',`a[^X]b') regexp(`tab	x',`[	 ]+',`[\&]') regexp(`abc',`\(a\|\)bc',`[\1]') regexp(`bc',`\(a\|\)bc',`[\1]') regexp(`abcd',`\(a\(b\(c\)\)\)d',`\1 \2 \3') regexp(`ab',`\(\(a\)\|\(b\)\)*',`[\1][\2][\3]')
