define(`foreach', `ifelse(`$2', `', `',
  `pushdef(`$1', `$2')$3`'popdef(`$1')foreach(`$1', shift(shift($@)))')')dnl
define(`each', `foreach(`item', $@)')dnl
foreach(`x', `- x
', red, green, blue)dnl
