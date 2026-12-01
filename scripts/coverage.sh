#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Line coverage for the Rust workspace (cargo-llvm-cov).
#
#   scripts/coverage.sh                     # fail under 90 % everywhere
#   scripts/coverage.sh --threshold 70      # custom gate
#   scripts/coverage.sh --html              # also write coverage/html
#   scripts/coverage.sh --no-fail           # report only
#   scripts/coverage.sh -- --test-threads=1 # extra cargo test arguments
#
# Test helper files and the migration crate (DDL + seed data, exercised by the
# database tests but not application logic) are excluded. The server's
# `main.rs` is process bootstrap — argument handling, .env, logging, listener
# binding and signal shutdown — whose real contract is the container smoke
# test, not an in-process router test; it is excluded rather than covered with
# a fake "call main" test.
# ---------------------------------------------------------------------------
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/coverage"
THRESHOLD="${COVERAGE_THRESHOLD:-90}"
HTML=0
FAIL=1
EXTRA=()

while [[ $# -gt 0 ]]; do
	case "$1" in
	--threshold)
		THRESHOLD="$2"
		shift 2
		;;
	--html)
		HTML=1
		shift
		;;
	--no-fail)
		FAIL=0
		shift
		;;
	--)
		shift
		EXTRA=("$@")
		break
		;;
	-h | --help)
		sed -n '2,15p' "$0"
		exit 0
		;;
	*)
		echo "unknown option: $1 (try --help)" >&2
		exit 2
		;;
	esac
done

if ! cargo llvm-cov --version >/dev/null 2>&1; then
	echo "cargo-llvm-cov is not installed. Install it with:" >&2
	echo "  cargo install cargo-llvm-cov" >&2
	exit 1
fi

mkdir -p "$OUT"
cd "$ROOT/backend"

args=(
	--workspace
	--all-features
	--lcov
	--output-path "$OUT/lcov.info"
	--ignore-filename-regex '(/tests/|/benches/|/crates/migration/|/crates/server/src/main.rs)'
)
if [[ $HTML -eq 1 ]]; then
	args+=(--html --output-dir "$OUT/html")
fi
if [[ $FAIL -eq 1 ]]; then
	args+=(
		--fail-under-lines "$THRESHOLD"
		--fail-under-functions "$THRESHOLD"
		--fail-under-regions "$THRESHOLD"
	)
fi

echo "=== cargo llvm-cov (line gate: ${THRESHOLD}%) ==="
if [[ ${#EXTRA[@]} -gt 0 ]]; then
	cargo llvm-cov "${args[@]}" -- "${EXTRA[@]}"
else
	cargo llvm-cov "${args[@]}"
fi

if [[ -f "$OUT/lcov.info" ]]; then
	read -r hit found < <(awk -F: '/^LH:/{h+=$2} /^LF:/{f+=$2} END{print h + 0, f + 0}' "$OUT/lcov.info")
	percent=$(awk -v h="$hit" -v f="$found" 'BEGIN { printf "%.2f", f ? h / f * 100 : 0 }')
	echo
echo "lines  : $hit / $found (${percent}%)"
fi
echo "lcov   : $OUT/lcov.info"
if [[ $HTML -eq 1 ]]; then
	echo "html   : $OUT/html/index.html"
fi
if [[ $FAIL -eq 1 ]]; then
	echo "gate   : lines, functions and regions must be at least ${THRESHOLD}%"
else
	echo "gate   : disabled (--no-fail)"
fi
