#!/usr/bin/env bash

# requires hyperfine, jq, bc
set -euo pipefail

tempdir=$(./target/release/code-coverage -k -p ./examples/test1/ | head -n 1)
cc -O0 -o ./examples/test1/a.out ./examples/test1/test1.c
hyperfine --warmup 5 -N --export-json benchmark.json "$tempdir/a.out" ./examples/test1/a.out
res1=$(jq '.results[0].mean' benchmark.json)
res2=$(jq '.results[1].mean' benchmark.json)
result=$(echo "$res1 / $res2" | bc -l)
echo "Slow-down: $result"
