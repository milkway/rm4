---
tags: [rm4]
max_turns: 30
timeout_seconds: 900
allowed_tools: [Read, Glob, Grep, Skill, Write, Edit, Bash]
---

Tenho uma lista de servidores (web1 10.0.0.1, web2 10.0.0.2, db1 10.0.0.10). Quero um arquivo m4 que gere, a partir de UMA lista, tanto um bloco de /etc/hosts quanto um bloco `upstream` do nginx só com os web. A lista tem de ficar num lugar só.
