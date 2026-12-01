#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Mutation testing for the Rust production code (cargo-mutants).
#
# A mutant is "caught" when at least one test fails; a missed mutant is a
# behaviour change no test notices. This script runs the tool, computes the
# score from mutants.out/outcomes.json and fails when it drops below the gate.
# Migrations and the process bootstrap are excluded in backend/.cargo/mutants.toml,
# matching the coverage scope.
#
#   scripts/mutation-test.sh                        # server code, 80 % gate
#   scripts/mutation-test.sh --threshold 90
#   scripts/mutation-test.sh -F 'like_pattern'      # only matching mutants
#   scripts/mutation-test.sh --list                 # inspect, run nothing
#   scripts/mutation-test.sh --no-fail              # report only
#
# Any argument not listed here is forwarded to `cargo mutants`.
# ---------------------------------------------------------------------------
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT/backend"

THRESHOLD="${MUTATION_THRESHOLD:-80}"
FAIL=1
PASSTHROUGH=()

while [[ $# -gt 0 ]]; do
	case "$1" in
	--threshold)
		THRESHOLD="$2"
		shift 2
		;;
	--no-fail)
		FAIL=0
		shift
		;;
	-h | --help)
		sed -n '2,22p' "$0"
		exit 0
		;;
	*)
		PASSTHROUGH+=("$1")
		shift
		;;
	esac
done

if ! cargo mutants --version >/dev/null 2>&1; then
	echo "cargo-mutants is not installed. Install it with:" >&2
	echo "  cargo install cargo-mutants" >&2
	exit 1
fi

rm -rf mutants.out
status=0
cargo mutants --workspace --all-features "${PASSTHROUGH[@]}" || status=$?

OUTCOMES="mutants.out/outcomes.json"
if [[ ! -f "$OUTCOMES" ]]; then
	# `--list`, `--list-files` and build failures produce no outcome file.
	echo "no outcomes file — passing cargo-mutants exit status ${status} through" >&2
	exit "$status"
fi

if ! command -v python3 >/dev/null 2>&1; then
	echo "python3 is required to score $OUTCOMES" >&2
	exit "$status"
fi

python3 - "$OUTCOMES" "$THRESHOLD" "$FAIL" <<'PY'
import json
import sys

path, threshold, enforce = sys.argv[1], float(sys.argv[2]), sys.argv[3] == "1"
raw = json.load(open(path))
items = raw.get("outcomes", raw) if isinstance(raw, dict) else raw

names = {
    "CaughtMutant": "Caught",
    "MissedMutant": "Missed",
    "Unviable": "Unviable",
    "Timeout": "Timeout",
    "Failure": "Failure",
}
counts = {}
missed = []
for item in items:
    if item.get("scenario") == "Baseline":
        continue
    summary = item.get("summary") or item.get("outcome") or "Unknown"
    if isinstance(summary, dict):
        summary = summary.get("result", "Unknown")
    summary = names.get(summary, summary)
    counts[summary] = counts.get(summary, 0) + 1
    if summary == "Missed":
        missed.append(item)

caught = counts.get("Caught", 0)
undetected = counts.get("Missed", 0)
timeouts = counts.get("Timeout", 0)
tested = caught + undetected + timeouts
score = (caught / tested * 100) if tested else 100.0

print()
print("=== mutation score ===")
for name in sorted(counts):
    print(f"{name:<12}{counts[name]}")
print(f"tested      {tested}")
print(f"score       {score:.1f}%  (caught / (caught + missed + timeout))")

if missed:
    print("\nmissed mutants:")
    for item in missed:
        mutant = item.get("scenario", {}).get("Mutant", {})
        print(f"  {mutant.get('name', '?')}")

if enforce and tested and score < threshold:
    print(f"\nFAIL: {score:.1f}% is below the {threshold:.0f}% mutation gate")
    sys.exit(1)

print(f"\nPASS: mutation gate is {threshold:.0f}%" if enforce else "\ngate disabled (--no-fail)")
PY
