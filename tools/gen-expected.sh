#!/bin/sh
# Regenerate the expected results of tests/cases from GNU m4, the oracle.
#   tools/gen-expected.sh [path-to-gnu-m4]
# Each case is NAME.m4, with optional NAME.args (one argument per line).
# GNU m4 runs as "m4" so that diagnostics do not carry a local path.
set -eu
M4=${1:-$(command -v gm4 || command -v m4)}
# GNU regex matches characters in the locale's encoding; rm4 assumes UTF-8
export LC_ALL=en_US.UTF-8
cd "$(dirname "$0")/../tests/cases"
dir=$(mktemp -d)
ln -s "$M4" "$dir/m4"
"$dir/m4" --version | head -1
for src in *.m4; do
  name=${src%.m4}
  set --
  if [ -f "$name.args" ]; then
    while IFS= read -r a; do set -- "$@" "$a"; done < "$name.args"
  fi
  status=0
  # a case that runs away must not fill the disk: 20 s and 8 MiB at most
  ( ulimit -f 16384
    PATH="$dir:$PATH" perl -e 'alarm 20; exec @ARGV' m4 "$@" "$src" \
      > "$name.out" 2> "$name.err" < /dev/null ) || status=$?
  if [ "$status" -gt 100 ]; then
    echo "gen-expected: $name ran away (status $status)" >&2
    exit 1
  fi
  echo "$status" > "$name.status"
done
rm -r "$dir"
