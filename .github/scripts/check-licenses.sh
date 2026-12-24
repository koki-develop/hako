#!/usr/bin/env bash
# Checks that a folder holds the licenses of every library Hako is built
# with. What it expects comes from the dependencies themselves, so it follows
# them as they change:
#
# - each crate that cargo links into the app, with a link to the source of the
#   version in use
# - each package the page depends on in package.json
# - the Rust standard library
# - SQLCipher, whose license asks for its notice to come with the app
#
# usage: check-licenses.sh <folder with the licenses> [<target triple>]
#
# The crates are the ones cargo links for the target, which is the platform
# the script runs on unless one is given.
set -euo pipefail

licenses="$1"
target="${2:-$(rustc -vV | sed -n 's/^host: //p')}"
root="$(cd "$(dirname "$0")/../.." && pwd)"

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

for name in rust-crates.html rust-standard-library.html javascript.md sqlcipher.txt; do
  [[ -s "$licenses/$name" ]] || fail "$name is missing from $licenses, or empty"
done
echo "ok: the files are there"

# The crates cargo links into the app, as "<name> <version>" lines: not the
# ones that only run while it is built (build scripts, procedural macros and
# what those use). Hako is the one whose path cargo prints, and it is not a
# library of itself. It is named, as the app has nothing of the other packages
# in the workspace but what Hako depends on.
crates="$(cargo tree --manifest-path "$root/src-tauri/Cargo.toml" --locked --package hako \
  --edges no-build,no-dev,no-proc-macro --target "$target" --prefix none --format '{p}' |
  grep -v ' (/' | sed -E 's/^([^ ]+) v([^ ]+).*$/\1 \2/' | sort -u)"
[[ -n "$crates" ]] || fail "cargo lists no crates for $target"
missing=()
while read -r name version; do
  grep -qF "\"https://crates.io/crates/$name/$version\"" "$licenses/rust-crates.html" ||
    missing+=("$name $version")
done <<<"$crates"
((${#missing[@]} == 0)) ||
  fail "rust-crates.html does not link to the source of: $(printf '%s, ' "${missing[@]}")"
echo "ok: rust-crates.html links to the source of each of the $(wc -l <<<"$crates" | tr -d ' ') crates for $target"

# The ${} in it is JavaScript's.
# shellcheck disable=SC2016
packages="$(node -p 'Object.entries(require(process.argv[1]).dependencies).map(([name, version]) => `${name} ${version}`).join("\n")' "$root/package.json")"
[[ -n "$packages" ]] || fail "package.json lists no dependencies"
missing=()
while read -r name version; do
  grep -qF "## $name - $version (" "$licenses/javascript.md" || missing+=("$name $version")
done <<<"$packages"
((${#missing[@]} == 0)) ||
  fail "javascript.md does not have: $(printf '%s, ' "${missing[@]}")"
echo "ok: javascript.md has each of the $(wc -l <<<"$packages" | tr -d ' ') packages the page depends on"

grep -qF "The Rust Standard Library" "$licenses/rust-standard-library.html" ||
  fail "rust-standard-library.html is not about the Rust standard library"
echo "ok: rust-standard-library.html is about the Rust standard library"

grep -qF "ZETETIC LLC" "$licenses/sqlcipher.txt" ||
  fail "sqlcipher.txt is not the license of SQLCipher"
echo "ok: sqlcipher.txt is the license of SQLCipher"
