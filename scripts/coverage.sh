#!/bin/bash
# Code coverage script using cargo-tarpaulin
set -e

echo "=== Running code coverage ==="

# Install tarpaulin if not present
if ! command -v cargo-tarpaulin &> /dev/null; then
    echo "Installing cargo-tarpaulin..."
    cargo install cargo-tarpaulin
fi

# Run coverage
cd backend
cargo tarpaulin \
    --verbose \
    --all-features \
    --workspace \
    --timeout 120 \
    --out Html \
    --out Xml \
    --output-dir ../coverage \
    --exclude-files '*/tests/*' \
    --exclude-files '*/benches/*' \
    --exclude-files '*/migrations/*' \
    -- \
    --test-threads=4

echo "=== Coverage report generated in coverage/ ==="

# Check if coverage is above threshold
COVERAGE_FILE="../coverage/tarpaulin-report.xml"
if [ -f "$COVERAGE_FILE" ]; then
    COVERAGE=$(grep -oP 'line-rate="\K[^"]+' "$COVERAGE_FILE" | head -1)
    COVERAGE_PERCENT=$(echo "$COVERAGE * 100" | bc)
    echo "Line coverage: ${COVERAGE_PERCENT}%"

    # Fail if coverage is below 80%
    if (( $(echo "$COVERAGE_PERCENT < 80" | bc -l) )); then
        echo "Coverage is below 80% threshold!"
        exit 1
    fi
fi