#!/bin/bash
# Lists the packages npm finds for what was typed, in the order npm gives them:
# https://github.com/npm/registry/blob/main/docs/REGISTRY-API.md#get-v1search

# npm refuses less than 2 characters and more than 64, without the spaces around them.
text=$(jq --raw-output --null-input --arg text "$1" \
  '$text | sub("^\\s+"; "") | sub("\\s+$"; "") | select(length >= 2 and length <= 64)') || exit
[ -n "$text" ] || exit 0

found=$(curl --silent --fail --get "https://registry.npmjs.org/-/v1/search" \
  --data size=100 --data-urlencode "text=$text") || {
  # 22 is an answer that says no: npm was reached, and Hako has words for the rest.
  [ $? -eq 22 ] || echo "npm につながりません" >&2
  exit 1
}

jq '{
  type: "list",
  rows: [.objects[].package | {
    title: .name,
    subtitle: .description,
    actions: [{ name: "npm で開く", open: .links.npm }]
  }]
}' <<<"$found"
