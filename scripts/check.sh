#!/usr/bin/env bash
# The check before every commit: typecheck, window tests, core unit tests. Fails on the first red
# (a grep on test output must never let a failure through again; see LESSONS LES-011).
set -euo pipefail
cd "$(dirname "$0")/.."
npx tsc --noEmit -p .
out="$(node --test --experimental-strip-types "src/**/*.test.ts" 2>&1)" || { echo "$out" | sed -n '/failing tests/,$p' | head -80; exit 1; }
echo "$out" | grep -E "^ℹ (pass|fail)"
# The release gate's own helpers (scripts/bench/test_*.py).
python3 -m unittest discover -s scripts/bench -p 'test_*.py' -q 2>&1 | tail -1
# A red Rust run names each failing test with its whole message, an assert's left and right
# values included (a filter that dropped them let a flake be misread once: FIX-0084, G18.3).
rust="$(cd src-tauri && cargo test -q --lib 2>&1)" || { echo "$rust" | awk '/^---- /,/^$/' | head -60; echo "$rust" | grep -A20 "^failures:$" | tail -20; echo "$rust" | tail -3; exit 1; }
echo "$rust" | tail -3
