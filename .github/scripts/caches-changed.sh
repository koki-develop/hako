#!/usr/bin/env bash
# Succeeds when a push to main changes what the Rust caches are made from, so that
# main has to make them anew: a pull request only reads those of main. Without a
# change, the key of each cache is most often the one it was saved with, and
# running its job again would save nothing. A diff that fails counts as a change.
#
# The key holds the crates, the versions of Rust and the name of the job
# (rust-cache/action.yml). What else changes it, such as a newer Rust on the
# image of the Mac, has daily.yml make the caches the next morning.
#
# usage, at the root of the repository: caches-changed.sh <before> <commit>
# <before> is what main was before the push, which can bring several commits.
set -euo pipefail

! git diff --quiet "$1" "$2" -- src-tauri/Cargo.toml src-tauri/Cargo.lock mise.toml .github/actions
