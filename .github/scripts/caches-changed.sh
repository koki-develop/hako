#!/usr/bin/env bash
# Succeeds when the commit checked out changes what the Rust caches are made
# from, so that main has to make them anew: a pull request only reads those of
# main. Without a change, the key of each cache is the one it was saved with,
# and running its job again would save nothing. A diff that fails counts as a
# change.
#
# The key holds the crates, the version of Rust and the name of the job
# (rust-cache/action.yml). When a newer commit stops the run that was to make a
# cache, daily.yml makes it the next morning.
#
# usage, at the root of the repository: caches-changed.sh
set -euo pipefail

! git diff --quiet HEAD^ HEAD -- src-tauri/Cargo.toml src-tauri/Cargo.lock mise.toml \
  .github/actions .github/workflows/_app.yml .github/workflows/_verify.yml
