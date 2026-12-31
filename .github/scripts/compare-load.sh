#!/usr/bin/env bash
# Compares what two versions of Hako took of the same Mac, from what
# measure-load.sh wrote: a line of JSON for each number, with the round, the version
# ("base" or "new"), the scene, the part of Hako, what was measured and how much.
# It prints them as a table in Markdown, and then a line that begins with "more:" for
# each that is more in the new one.
#
# The same Hako takes more or less from one minute to the next, as the Mac gets slower or
# faster. So each number is compared with the one of the other version from the same
# round, which was measured right before or after it. It is more when it is so by the
# share and by the least amount below in every round but one at most, as once in a while
# something else on the Mac gets in the way, and when the medians of the two are apart by
# as much. Without the medians, one round that went far the other way would not count.
#
# The shares are from 19 pairs of the same Hako, or of what was the same in two, on four
# Macs of CI. From one time to the next the processor differed by a tenth, that of
# WindowServer by more, the wakeups by 2% and the memory by 1%. Drawn at random from those,
# chance alone calls out in about 4 of 100 nights, and in 12 on the Mac that differed the
# most. A fifth more of the processor shows in 4 of 10 nights, and half as much again in
# nearly each.
#
# usage: compare-load.sh <what was measured>
set -euo pipefail

jq -rs '
  # What is more: the share of the old one, and the least amount, as twice next to
  # nothing is nothing yet.
  {
    cpu: {share: 1.15, least: 0.3, unit: "%", what: "processor"},
    start: {share: 1.15, least: 100, unit: "ms", what: "processor until ready"},
    each: {share: 1.15, least: 3, unit: "ms", what: "processor each time"},
    wakeups: {share: 1.1, least: 5, unit: "/s", what: "wakeups"},
    memory: {share: 1.07, least: 3, unit: "MB", what: "memory"}
  } as $kinds
  | def median: sort | (.[(length - 1) / 2 | floor] + .[length / 2 | floor]) / 2;
    def shown: . * 10 | round / 10;
    if length == 0 then error("nothing was measured") else . end
  | group_by([.scene, .part, .measure])
  | map(
      .[0] as $first
      | "\($first.scene) \($first.part) \($first.measure)" as $name
      | ($kinds[$first.measure] // error("nothing is known of \($first.measure)")) as $kind
      # That of WindowServer differs more by itself.
      | (if $first.part == "screen" then 1.2 else $kind.share end) as $share
      | def is_more: .new >= .base * $share and .new - .base >= $kind.least;
        group_by(.round)
      | map(
          (map(select(.version == "base").value)) as $base
          | (map(select(.version == "new").value)) as $new
          | if ($base | length) != 1 or ($new | length) != 1
            then error("\($name) was measured \($base | length) times in the old one and \($new | length) in the new in round \(.[0].round)")
            else . end
          | {base: $base[0], new: $new[0]})
      | (map(select(is_more | not)) | length) as $others
      | {base: (map(.base) | median), new: (map(.new) | median)}
      | {
          name: "\($first.scene) | \($first.part) | \($kind.what)", unit: $kind.unit,
          base, new, more: ($others <= 1 and is_more)
        })
  | "| scene | part | what | old | new | |",
    "| - | - | - | -: | -: | - |",
    (.[] | "| \(.name) | \(.base | shown) \(.unit) | \(.new | shown) \(.unit) | \(if .more then "**more**" else "" end) |"),
    (.[] | select(.more) | "more: \(.name | gsub(" \\| "; ", ")): \(.base | shown) \(.unit) to \(.new | shown) \(.unit)")
' "$1"
