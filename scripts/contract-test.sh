#!/bin/bash
# API Contract Testing with Schemathesis
set -e

echo "=== Running API Contract Tests ==="

# Install schemathesis if not present
if ! command -v schemathesis &> /dev/null; then
    echo "Installing schemathesis..."
    pip install schemathesis
fi

# Load the OpenAPI schema
SCHEMA_URL="http://localhost:8080/api/openapi.json"

# Run contract tests
schemathesis run "$SCHEMA_URL" \
    --workers 4 \
    --show-errors-tracebacks \
    --checks all \
    --verbosity 2 \
    --hypothesis-seed 0

echo "=== Contract tests completed ==="