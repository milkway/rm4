define(`sign', `ifelse(eval($1 < 0), 1, `negative',
                      eval($1 > 0), 1, `positive',
                      `zero')')dnl
sign(-3) sign(0) sign(7)
ifdef(`sign', `the macro exists', `no such macro')
