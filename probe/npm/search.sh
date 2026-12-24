#!/bin/bash
# $1 = 打った文字
[ "${#1}" -ge 2 ] || exit 0  # npm は1文字だと断る

found=$(curl -sfG --max-time 10 --retry 2 --retry-delay 1 \
  "https://registry.npmjs.org/-/v1/search" -d size=100 --data-urlencode "text=$1") ||
  { echo "npm につながりません" >&2; exit 1; }

jq --arg text "$1" '
  def round2: . as $n | (log10 | floor - 1) as $d | ($n / pow(10; $d) | round) * pow(10; $d);
  def short: if . >= 1e6 then "\(round2 / 1e6)M" elif . >= 1e3 then "\(round2 / 1e3)K" else "\(.)" end;
  def github: (.links.repository // "" | capture("github\\.com[/:](?<at>.+?)(\\.git)?$")
    | { name: "GitHub で開く", open: "https://github.com/\(.at)" });
  { type: "list", rows: (.objects
    | sort_by([.package.name != $text, -.downloads.weekly])
    | map({
        title: .package.name,
        subtitle: .package.description,
        detail: "↓ \(.downloads.weekly | short)/週",
        actions: [
          { name: "npm で開く", open: .package.links.npm },
          (.package | github),
          { name: "名前をコピー", copy: .package.name }
        ]
      })) }' <<<"$found"
