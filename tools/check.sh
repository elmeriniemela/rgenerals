#!/usr/bin/env bash
# Format, then lint and test the selected crates: `bash tools/check.sh -p rsage-sim
# [-p rsage-scenario ...] [cargo test args]`. There is no whole-workspace run; select the
# crates a change affects. Set RSAGE_PROFILE (for example artifacts/stock.json) to
# include installed-content tests. Tests use the `checked` profile (release speed,
# debug assertions and overflow checks on). Each passing run appends step and
# test-binary durations to artifacts/timings.tsv for later process reviews.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
mkdir -p artifacts target
log=artifacts/timings.tsv
stamp=$(date -u +%Y-%m-%dT%H:%M:%SZ)
mode=${RSAGE_PROFILE:+installed}
mode=${mode:-synthetic}
# Lint the selected packages too. Other test arguments stay with cargo test (clippy
# does not accept test filters).
packages=()
args=("$@")
for ((i=0; i<${#args[@]}; i++)); do
    case "${args[i]}" in
        -p|--package)
            packages+=("${args[i]}" "${args[i+1]}")
            i=$((i+1)) ;;
        --package=*) packages+=("${args[i]}") ;;
    esac
done
if [ ${#packages[@]} = 0 ]; then
    echo "select the affected crates: bash tools/check.sh -p <crate> [-p <crate> ...]" >&2
    exit 2
fi
run_stage() {
    local name=$1 output=$2
    shift 2
    if "$@" > "$output" 2>&1; then
        if [ "${RSAGE_VERBOSE:-0}" = 1 ]; then cat "$output"; fi
        echo "$name: PASS (log: $output)"
    else
        echo "$name: FAIL (full log: $output)" >&2
        # First diagnostic block, bounded even for compiler/test cascades.
        awk 'NR <= 20 { first[NR]=$0 }
             /^test .* FAILED/ { print; next }
             /^error|^failures:|^---- .* ----/ { show=1 }
             show && n++ < 20 { print }
             END { if (!show) for (i=1; i<=NR && i<=20; i++) print first[i] }' "$output" >&2
        return 1
    fi
}
start=$SECONDS
run_stage fmt target/fmt.log cargo fmt --all --check
run_stage clippy target/clippy.log cargo clippy "${packages[@]}" --all-targets --locked -- -D warnings
lint=$((SECONDS - start))
start=$SECONDS
run_stage tests target/test.log cargo test --profile checked --locked "$@"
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
