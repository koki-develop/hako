#!/usr/bin/env bash
# Prints the key of the mark that says that <job> has saved its Rust cache for
# what is checked out. A job of main leaves the mark once it has succeeded
# (rust-cache/action.yml). When test or build-old has left none, the next push of
# code to main has both run (rust-caches-made/action.yml), whatever became of the
# run before.
#
# The cache itself does not tell, as its key holds what only the Mac knows. It
# is made from the files below: the crates, the versions of Rust and how it is
# made. What else changes it, such as a newer Rust on the image of the Mac, has
# daily.yml make it the next morning. So does a cache that GitHub removed while
# its mark is still there.
#
# usage, at the root of the repository: rust-caches-made-key.sh <job>
set -euo pipefail

files="$(git ls-files --stage -- src-tauri/Cargo.toml src-tauri/Cargo.lock mise.toml .github/actions)"
echo "rust-cache-made-$1-$(git hash-object --stdin <<<"$files")"
