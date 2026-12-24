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
#   bundled the page, and the fonts, which are no code and Vite leaves out
# - sqlcipher.txt: SQLCipher, the C code of a crate that only a build script
#   uses, which cargo-about therefore leaves out
set -euo pipefail

cd "$(dirname "$0")/.."
rm -rf target/licenses
mkdir -p target/licenses

# With --frozen, cargo-about cannot download the text of a license (clarify.git),
# as GitHub does not always answer, and that would stop the build. It then needs
# the crates for every platform to be there, and the build of the app fetches
# those for macOS alone.
cargo fetch --locked
cargo about generate --frozen --fail --config licenses/about.toml \
  --output-file target/licenses/rust-crates.html licenses/rust-crates.hbs

# Where cargo-about finds no text of a crate's license, it uses the text the
# license is published with, which names no copyright holder, without a word.
# That is all there is for a crate that comes with no text, and the page marks
# the crates that got it. For a crate that comes with a text, or that
# about.toml says where to find one for, it leaves out the crate's copyright
# notice, so it stops the build.
left_out=()
while read -r name version; do
  [[ -n "$name" ]] || continue
  sources=("${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"$name-$version")
  [[ -d "${sources[0]}" ]] || {
    echo "cannot find the source of $name $version, to see if it comes with a license" >&2
    exit 1
  }
  if grep -qF "[$name.clarify]" licenses/about.toml ||
    [[ -n "$(find "${sources[0]}" -maxdepth 1 -type f \( -iname '*licen[cs]e*' -o -iname '*copying*' -o -iname '*copyright*' -o -iname '*notice*' \) -print -quit)" ]]; then
    left_out+=("$name $version")
  fi
done < <(grep -o 'class="standard-text"><a href="https://crates.io/crates/[^"]*"' target/licenses/rust-crates.html |
  sed -E 's|.*/crates/([^/]+)/([^"]+)"|\1 \2|')
if ((${#left_out[@]} > 0)); then
  echo "rust-crates.html has the published text of a license in place of the one these crates come with:" >&2
  printf '  %s\n' "${left_out[@]}" >&2
  echo "Say where the text is, under clarify in licenses/about.toml." >&2
  exit 1
fi

cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" target/licenses/rust-standard-library.html
cp ../dist/.vite/license.md target/licenses/javascript.md
while read -r font; do
  # The ${} in it is JavaScript's.
  # shellcheck disable=SC2016
  title="$(node -p '(({ name, version, license }) => `${name} - ${version} (${license})`)(require(process.argv[1]))' \
    "$PWD/../node_modules/$font/package.json")"
  printf '\n## %s\n\n' "$title"
  cat "../node_modules/$font/LICENSE"
done < <(jq -r '.dependencies | keys[] | select(startswith("@fontsource"))' ../package.json) \
  >>target/licenses/javascript.md

manifest="$(cargo metadata --locked --format-version 1 |
  jq -r '.packages[] | select(.name == "sqlcipher-src") | .manifest_path')"
cp "$(dirname "$manifest")/sqlcipher/LICENSE-sqlcipher" target/licenses/sqlcipher.txt
