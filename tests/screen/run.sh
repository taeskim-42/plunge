#!/bin/bash
# run.sh <folder for logs> <part> <parts>: runs its share of the lines "<test file> <test name>" of screen-tests.txt with the programs named in programs.txt, each by itself and ended after 90 s, then prints a summary; two that hang one after the other end the run
out=${1:?folder}; part=${2:-1}; parts=${3:-1}; mkdir -p "$out"; failed=0; at=0; hung=0; summary=()
limited() { perl -e 'my $s = shift; my $p = fork(); if (!$p) { setpgrp(0,0); exec @ARGV; exit 127 } $SIG{ALRM} = sub { kill "TERM", -$p; sleep 2; kill "KILL", -$p; print "CUT OFF after $s s\n"; exit 124 }; alarm $s; waitpid($p, 0); exit($? >> 8)' "$@"; }
while read -r file name; do
  [ -n "$file" ] && [ "$file" != units ] || continue
  at=$((at + 1)); [ $((at % parts)) = $((part % parts)) ] || continue
  [ "$hung" -lt 2 ] || { summary+=("NOT RUN $file $name"); continue; }
  program=$(awk -v f="$file" '$1 == f {print $2}' programs.txt)
  log="$out/$file-$name.log"; began=$(date +%s)
  PLUNGE_FRONT_LOG="${log%.log}.front" PLUNGE_TEST_PICTURES="$out" limited 90 "$program" --ignored --nocapture --test-threads=1 --exact "$name" > "$log" 2>&1 < /dev/null
  code=$?; [ "$code" = 124 ] && hung=$((hung + 1)) || hung=0; took=$(( $(date +%s) - began ))
  if [ "$code" = 0 ] && grep -q '^test result: ok. 1 passed' "$log"; then word=ok; else word=FAILED; failed=$((failed + 1)); fi
  summary+=("$word $took s $file $name")
  echo "::group::$word ($took s) $file $name"; cut -c1-1500 "$log" | tail -150; grep -h 'first asked back after [0-9]' "${log%.log}.front" 2>/dev/null; echo "::endgroup::"
  pkill -f 'user-data-dir=.*/plunge-' || true; sleep 1
done < screen-tests.txt
echo; printf '%s\n' "${summary[@]}"
exit $(( failed > 0 ))
