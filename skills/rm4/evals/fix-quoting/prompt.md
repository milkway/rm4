---
tags: [rm4]
max_turns: 30
timeout_seconds: 900
allowed_tools: [Read, Glob, Grep, Skill, Write, Edit, Bash]
---

Este arquivo m4 dá a saída errada; descubra por quê e conserte, explicando cada problema:

```
define(greeting, Hello)
define(`shout', `translit($1, a-z, A-Z)')
define(`item', `- $1: $2')

greeting, world. The index of this list:
item (first, `a, b')
item(second, shout(`loud, and clear'))
# item(third, x)
```

O esperado era:

```
Hello, world. The index of this list:
- first: a, b
- second: LOUD, AND CLEAR
```

(sem linhas em branco antes, e sem a linha de comentário na saída).
