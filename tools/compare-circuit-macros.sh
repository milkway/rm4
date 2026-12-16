#!/bin/sh
# Compare rm4 with GNU m4 on the examples that ship with circuit_macros,
# under three output configurations. Not part of `cargo test`: it needs
# circuit_macros (it comes with TeX Live) and GNU m4 1.4.21.
#   tools/compare-circuit-macros.sh <circuit_macros dir> <gnu m4> <rm4>
set -eu
CM=$1; G=$2; R=$3
tmp=$(mktemp -d)
same=0; diff=0
cd "$CM/examples"
for cfg in pgf.m4 svg.m4 pstricks.m4; do
  for f in *.m4; do
    gs=0; rs=0
    "$G" -I "$CM" "$cfg" "$f" > "$tmp/g.out" 2> "$tmp/g.err" || gs=$?
    "$R" -I "$CM" "$cfg" "$f" > "$tmp/r.out" 2> "$tmp/r.err" || rs=$?
    sed "s|^$G:|m4:|" "$tmp/g.err" > "$tmp/g.e"; sed "s|^$R:|m4:|" "$tmp/r.err" > "$tmp/r.e"
    if cmp -s "$tmp/g.out" "$tmp/r.out" && cmp -s "$tmp/g.e" "$tmp/r.e" && [ "$gs" = "$rs" ]; then
      same=$((same+1))
    else
      diff=$((diff+1)); echo "differs: $cfg $f (status $gs/$rs)"
    fi
  done
done
rm -r "$tmp"
echo "identical: $same, different: $diff"
