#!/usr/bin/env bash
# Fails when two names in the repository differ only in upper and lower case.
# The disk of a Mac does not tell them apart: two such files are one there, and
# so are two such folders. An import that leaves out .ts or .tsx finds either
# file, so List.tsx and list.ts count too, which nothing on Linux notices.
# It reads what is staged, which in CI is what is committed.
#
# usage, at the root of the repository: unique-names.sh
set -euo pipefail

git ls-files | awk '
  function differs(name, shown,    key) {
    key = tolower(name)
    if (!(key in names)) {
      names[key] = name
      first[key] = shown
    }
    if (names[key] == name) return 0
    if (!(name in told)) {
      told[name] = 1
      print "FAILED: " first[key] " and " shown " differ only in upper and lower case, which macOS does not tell apart: rename one of them"
    }
    failed = 1
    return 1
  }
  {
    folder = ""
    count = split($0, parts, "/")
    for (i = 1; i < count; i++) {
      folder = folder parts[i]
      # What is in it differs along with it.
      if (differs(folder, folder)) next
      folder = folder "/"
    }
    name = $0
    sub(/(\.d)?\.tsx?$/, ".ts", name)
    differs(name, $0)
  }
  END { exit failed }
' >&2

echo "ok: no two names differ only in upper and lower case"
