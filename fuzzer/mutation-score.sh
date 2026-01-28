#!/usr/bin/env bash

set -euo pipefail

CAUGHT=$(wc -l ./mutants.out/caught.txt | awk '{ print $1 }')
MISSED=$(wc -l ./mutants.out/missed.txt | awk '{ print $1 }')

echo -n "Mutation score: "
echo "$CAUGHT $MISSED" | awk '{printf "%.2f\n", $1/($1+$2)*100}' | tee mutation.txt
