#!/usr/bin/env bash
set -euo pipefail
sw_vers -productVersion
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1
brew --version
python3 probe/probe.py
