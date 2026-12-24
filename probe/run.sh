#!/usr/bin/env bash
# A probe, not for merge: whether search.sh runs with nothing but what macOS has.
# What is in single quotes is typed as it is.
# shellcheck disable=SC2016
set -uo pipefail
cd "$(dirname "$0")/../extensions/npm" || exit 1
/usr/bin/curl --version | head -1
/usr/bin/jq --version
/bin/bash --version | head -1
/usr/bin/sw_vers -productVersion
said() {
  local out code
  out=$(env -i HOME="$HOME" PATH=/usr/bin:/bin:/usr/sbin:/sbin LANG=en_US.UTF-8 ./search.sh "$1" 2>/tmp/error)
  code=$?
  printf '[%s] code %s, rows %s, first %s, error "%s"\n' "$1" "$code" \
    "$(/usr/bin/jq '.rows | length' <<<"$out")" "$(/usr/bin/jq -r '.rows[0].title' <<<"$out")" "$(cat /tmp/error)"
}
for text in "" " " "　" z "あ" zod " react query　" "日本" "@types/node" 'zzzzqqqqxxxxnnn' '$(id)' 'foo;ls' \
  "$(printf 'x%.0s' {1..64})" "$(printf 'x%.0s' {1..65})"; do said "$text"; done
echo "--- what --fail would have said"
/usr/bin/curl --silent --fail --get https://registry.npmjs.org/-/v1/search --data-urlencode 'text=$(id)' >/dev/null
echo "code $?"
echo "--- out of reach"
printf 'connect-to = "registry.npmjs.org:443:127.0.0.1:9"\n' >/tmp/.curlrc
env -i HOME=/tmp PATH=/usr/bin:/bin LANG=en_US.UTF-8 ./search.sh zod
echo "code $?"
