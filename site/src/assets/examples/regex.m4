regexp(`rm4 version 0.1', `[0-9]+\.[0-9]+')
regexp(`rm4 version 0.1', `\([a-z0-9]+\) version \(.*\)', `\2 of \1')
patsubst(`one  two   three', ` +', `_')
patsubst(`width height depth', `\w+', `<\&>')
