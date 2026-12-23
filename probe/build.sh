#!/usr/bin/env bash
# Builds the checks and packs them, and says how large and how long each is.
set -euo pipefail
time swift build --package-path checks -c release --build-tests
cd checks/.build
du -sh . ./* release/* 2>/dev/null | sort -rh | head -40
cd ../..
time tar -czf checks.tar.gz checks/.build
ls -l checks.tar.gz
# What is left without what only a build reads.
time tar -czf small.tar.gz --exclude '*.build' --exclude 'index' --exclude 'ModuleCache' --exclude '*.swiftmodule' checks/.build
ls -l small.tar.gz
rm small.tar.gz
