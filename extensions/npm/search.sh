#!/bin/bash
# Lists the packages npm finds for what was typed, in the order npm gives them:
# https://github.com/npm/registry/blob/main/docs/REGISTRY-API.md#get-v1search

# npm refuses less than 2 characters and more than 64, without the spaces around them.
text=$(jq --raw-output --null-input --arg text "$1" \
  '$text | sub("^\\s+"; "") | sub("\\s+$"; "") | select(length >= 2 and length <= 64)') || exit
[ -n "$text" ] || exit 0

found=$(curl --silent --write-out '\n%{http_code}' --get \
  "https://registry.npmjs.org/-/v1/search" --data size=100 --data-urlencode "text=$text") || {
  echo "npm につながりません" >&2
  exit 1
}
# npm was reached and said no, as it does to some texts. Hako has words for that.
[ "${found##*$'\n'}" = 200 ] || exit 1

jq '{
  type: "list",
  rows: [.objects[].package | {
    title: .name,
    subtitle: .description,
    actions: [{ name: "npm で開く", open: .links.npm }]
  }]
}' <<<"${found%$'\n'*}"
