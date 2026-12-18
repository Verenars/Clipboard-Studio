#!/bin/bash
# Run one exact libtest per process. Cargo invokes time around the test binary,
# so Cargo, compilation and other test fixtures do not inflate peak memory.
set -euo pipefail
export LC_ALL=C
export CARGO_TERM_COLOR=never
export CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER="/usr/bin/time -l"

sw_vers
uname -m
sysctl -n hw.ncpu hw.memsize
rustc -Vv

# Optional second source tree, never a second copy in the same target dir.
# Build both before starting the clock, then alternate which one runs first.
current=$PWD
previous=${1:-}
build_tests() (
  cd "$1"
  cargo test --locked --release --lib --no-run \
    -p clipboard-core -p clipboard-presentation -p clipboard-imaging
)
build_tests "$current"
if [[ -n "$previous" ]]; then
  previous=$(cd "$previous" && pwd -P)
  if [[ "$previous" == "$(pwd -P)" || -n "${CARGO_TARGET_DIR:-}" ]]; then
    echo 'Comparison needs two distinct trees with separate target directories.' >&2
    exit 1
  fi
  build_tests "$previous"
fi

run_case() {
  local package=$1 test=$2 round=$3 output
  echo "BENCH $test round=$round"
  if ! output=$(cargo test --locked --release --lib -p "$package" -- \
    --exact "$test" --ignored --nocapture --test-threads=1 2>&1); then
    printf '%s\n' "$output" >&2
    return 1
  fi
  # Libtest exits successfully for an unmatched filter. A missing test must fail CI.
  if ! grep -Fq 'test result: ok. 1 passed; 0 failed' <<<"$output"; then
    printf '%s\n' "$output" >&2
    return 1
  fi
  grep -E 'indexed [0-9]+ entries|measure |median, samples|test result:|maximum resident set size|peak memory footprint' <<<"$output"
}

run_version() (
  local version=$1
  shift
  echo "VARIANT $version"
  if [[ "$version" == previous ]]; then
    cd "$previous"
  fi
  run_case "$@"
)

run_pair() {
  if [[ -z "$previous" ]]; then
    run_case "$@"
  elif (( $3 % 2 == 1 )); then
    run_version previous "$@"
    run_version current "$@"
  else
    run_version current "$@"
    run_version previous "$@"
  fi
}

# Round 0 warms up caches. Use the next 11 rounds for timing and memory.
for round in {0..11}; do
  run_pair clipboard-core history::tests::index_workload::large_clip "$round"
  run_pair clipboard-core history::tests::index_workload::full_history "$round"
  run_pair clipboard-presentation workload::history_workload "$round"
  run_pair clipboard-presentation workload::queue_workload "$round"
done

# This test warms up internally, alternates order and checks pixel equality.
for round in {1..3}; do
  run_pair clipboard-imaging tests::rotation_6k "$round"
done
