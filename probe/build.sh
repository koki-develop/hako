#!/usr/bin/env bash
# Builds the checks and packs them.
set -euo pipefail
swift build --package-path checks -c release --build-tests 2>&1 | grep -vE "^\[" | tail -n 40
tar -czf checks.tar.gz checks/.build
