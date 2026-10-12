#!/usr/bin/env bash
# Format, lint and every test. Set RSAGE_PROFILE (for example artifacts/stock.json)
# to include installed-content tests. Tests use the `checked` profile (release
# speed, debug assertions and overflow checks on). Extra arguments go to `cargo test`, e.g.
# `bash tools/check.sh -p rsage-sim`. Each passing run appends step and test-binary
# durations to artifacts/timings.tsv for later process reviews.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
mkdir -p artifacts target
log=artifacts/timings.tsv
stamp=$(date -u +%Y-%m-%dT%H:%M:%SZ)
mode=${RSAGE_PROFILE:+installed}
mode=${mode:-synthetic}
start=$SECONDS
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
lint=$((SECONDS - start))
start=$SECONDS
cargo test --workspace --profile checked --locked "$@" 2>&1 | tee target/test.log
tests=$((SECONDS - start))
printf '%s\t%s\tstep\tfmt+clippy\t%ss\n%s\t%s\tstep\tcargo test %s\t%ss\n' \
    "$stamp" "$mode" "$lint" "$stamp" "$mode" "$*" "$tests" >> "$log"
# One row per test binary: "<binary> <source>" and its run time (excludes compiling).
awk -v stamp="$stamp" -v mode="$mode" '
    /^ *Running / { n = $NF; sub(/^\(.*\//, "", n); sub(/-[0-9a-f]+\)$/, "", n); name = n " " ($2 == "unittests" ? $3 : $2) }
    /^ *Doc-tests / { name = "doctests " $2 }
    /^test result:/ { print stamp "\t" mode "\ttest\t" name "\t" $NF }' target/test.log >> "$log"
if [ "$mode" = synthetic ]; then
    echo "WARNING: installed-content tests were SKIPPED; set RSAGE_PROFILE=artifacts/stock.json" >&2
fi
