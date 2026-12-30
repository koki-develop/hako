#!/usr/bin/env bash
set -euo pipefail
# shellcheck source=.github/scripts/swift-checks.sh
source "$(dirname "$0")/../.github/scripts/swift-checks.sh"
build_checks
use_app "$1"
restart_finder
run_tests "$(list_tests | grep /Caret/)"
