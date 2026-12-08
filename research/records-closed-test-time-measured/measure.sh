#!/bin/bash
# Runs the fast workflow on each measured commit, five rounds in rotating order, one run at a time, and keeps each run's
# JUnit. Usage: measure.sh <out dir> <named tests file> <new tests file> <control tests file>
set -u
OUT=$1; NAMED=$(cat "$2"); NEW=$(cat "$3"); CONTROL=$(cat "$4")
REPO=Ming-Research/wf-agents
sha() {
  case $1 in
    B0) echo d7dae1e31b1aa0731294097e26e1d4c01fc4c9dc;;
    H|Ht) echo 80a324650071dd74c55f76e8759b4d9c580e73c6;;
    H1) echo 57bf868f9698ad03b6550642d801ffeb2cc45481;;
    HD) echo 236fb9b5697c8d22169bb0d5a6090e5103f72858;;
    HDC) echo c900c6f4d69ff40abad3f801402c610d82239acc;;
    P3) echo 1e170f1edc9b60b9242e55dc0a996f320f70201b;;
  esac
}
ORDERS=("HDC B0 H P3 H1 Ht HD" "Ht HD P3 B0 HDC H H1" "H1 P3 HDC Ht B0 HD H" "HD H H1 HDC P3 B0 Ht" "P3 Ht B0 H1 H HDC HD")
mkdir -p "$OUT"
for r in 1 2 3 4 5; do
  for c in ${ORDERS[$((r-1))]}; do
    call="tt3c-$c-r$r-$(date +%s)"
    tests="$NAMED"$'\n'"$CONTROL"
    case $c in H*|P3) tests="$tests"$'\n'"$NEW";; esac
    ok=""
    for i in 1 2 3 4 5; do
      gh workflow run fast.yml --repo $REPO --ref main -f commit="$(sha $c)" -f call="$call" -f runner=14900k -f tests="$tests" >/dev/null 2>&1 && { ok=1; break; }
      sleep 30
    done
    [ -n "$ok" ] || { echo "$c r$r dispatch failed" >> "$OUT/log"; continue; }
    id=""
    for i in $(seq 1 10); do
      sleep 30
      id=$(gh run list --repo $REPO --workflow fast.yml --limit 10 --json databaseId,displayTitle --jq ".[] | select(.displayTitle | contains(\"$call\")) | .databaseId" | head -1)
      [ -n "$id" ] && break
    done
    [ -n "$id" ] || { echo "$c r$r run not found" >> "$OUT/log"; continue; }
    while :; do
      sleep 60
      st=$(gh run view "$id" --repo $REPO --json status,conclusion --jq '"\(.status) \(.conclusion)"')
      case "$st" in completed*) break;; esac
    done
    mkdir -p "$OUT/$c-r$r"
    got=""
    for i in 1 2 3 4 5; do
      gh run download "$id" --repo $REPO --name test-results --dir "$OUT/$c-r$r" >/dev/null 2>&1 && { got=1; break; }
      sleep 30
    done
    [ -n "$got" ] || echo "$c r$r no results" >> "$OUT/log"
    echo "$c r$r $id $st $(date -u +%H:%M:%S)" >> "$OUT/log"
  done
done
echo done >> "$OUT/log"
