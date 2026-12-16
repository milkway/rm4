changequote(`[', `]')dnl
define([say], [It's $1.])dnl
say([fine])
changequote`'dnl
define(`joined', `$1`'$2')dnl
joined(`mac', `ro')
