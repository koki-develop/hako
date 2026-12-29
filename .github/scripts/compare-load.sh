#!/usr/bin/env bash
# Compares what two versions of Hako took of the same Mac, from what
# measure-load.sh wrote: a line of JSON for each number, with the pass, the version
# ("base" or "new"), the scene, the part of Hako, what was measured and how much.
# It prints them as a table in Markdown, and then a line that begins with "more:" for
# each that is more in the new one.
#
# The same Hako takes more or less from one time to the next, so a number is more
# only when all of this holds of every pass:
# - the median is more by the share and by the least amount below: twice next to
#   nothing is nothing yet
# - of all pairs of a number of the old one and one of the new, the new is the lower or
#   the same in one at most. With five of each, chance alone does so in 2 of 252 cases,
#   and in two passes in about 1 of 16,000. A night compares about 80 numbers, so
#   chance is behind one of 200 nights at most
#
# usage: compare-load.sh <what was measured>
set -euo pipefail

jq -rs '
  # What is more: the share of the old one, and the least amount.
  {
    cpu: {share: 1.2, least: 0.3, unit: "%", what: "processor"},
    start: {share: 1.2, least: 100, unit: "ms", what: "processor until ready"},
    each: {share: 1.2, least: 3, unit: "ms", what: "processor each time"},
    wakeups: {share: 1.2, least: 5, unit: "/s", what: "wakeups"},
    memory: {share: 1.1, least: 5, unit: "MB", what: "memory"}
  } as $kinds
  | def median: sort | (.[(length - 1) / 2 | floor] + .[length / 2 | floor]) / 2;
    def shown: . * 10 | round / 10;
    if length == 0 then error("nothing was measured") else . end
  | group_by([.scene, .part, .measure])
  | map(
      .[0] as $first
      | ($kinds[$first.measure] // error("nothing is known of \($first.measure)")) as $kind
      | group_by(.pass)
      | map(
          (map(select(.version == "base").value)) as $base
          | (map(select(.version == "new").value)) as $new
          | if ($base | length) != ($new | length) or ($base | length) == 0
            then error("\($first.scene) \($first.part) \($first.measure) was measured \($base | length) times in the old one and \($new | length) in the new")
            else . end
          | ($base | median) as $old
          | ($new | median) as $now
          | {
              base: $old, new: $now,
              more: ($now >= $old * $kind.share and $now - $old >= $kind.least
                and ([$base[] as $b | $new[] as $n | select($n <= $b)] | length) <= 1)
            })
      | {
          name: "\($first.scene) | \($first.part) | \($kind.what)", unit: $kind.unit,
          base: (map(.base) | median), new: (map(.new) | median), more: all(.more)
        })
  | "| scene | part | what | old | new | |",
    "| - | - | - | -: | -: | - |",
    (.[] | "| \(.name) | \(.base | shown) \(.unit) | \(.new | shown) \(.unit) | \(if .more then "**more**" else "" end) |"),
    (.[] | select(.more) | "more: \(.name | gsub(" \\| "; ", ")): \(.base | shown) \(.unit) to \(.new | shown) \(.unit)")
' "$1"
