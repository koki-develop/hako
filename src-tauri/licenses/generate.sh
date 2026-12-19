#!/usr/bin/env bash
# Writes the licenses of the libraries Hako is built with to
# src-tauri/target/licenses, the folder `tauri build` puts in the app. It runs
# after the page and the Rust code are built, so each file comes from what was
# built:
#
# - rust-crates.html: the crates, from Cargo.lock, by cargo-about
# - rust-standard-library.html: the standard library, as the Rust toolchain
#   that built Hako documents it
# - javascript.md: the packages in the page, as Vite wrote them when it
#   bundled the page
set -euo pipefail

cd "$(dirname "$0")/.."
rm -rf target/licenses
mkdir -p target/licenses

cargo about generate --locked --fail --config licenses/about.toml \
  --output-file target/licenses/rust-crates.html licenses/rust-crates.hbs
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" target/licenses/rust-standard-library.html
cp ../dist/.vite/license.md target/licenses/javascript.md
