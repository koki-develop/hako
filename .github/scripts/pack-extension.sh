#!/usr/bin/env bash
# Puts an extension of Hako's own (extensions/) in the file Hako installs it
# from: its folder as a zip, as it is in the commit that is checked out.
#
# usage: pack-extension.sh <name> <path to the .hakoext to make>
set -euo pipefail

name="$1"
file="$2"
git -C "$(dirname "$0")/../.." archive --format=zip HEAD:extensions "$name" >"$file"
