#!/usr/bin/env bash
# A probe, not for merge: whether an extension written as a shell script runs on a Mac.
# Written for bash 3.2, which is what macOS has.
# What is in single quotes is for the scripts this writes, and ls shows the mode of a
# file it named itself.
# shellcheck disable=SC2016,SC2012
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=200 # seconds for all of it, less than timeout-minutes in probe.yml
here=$PWD
w=$(mktemp -d)
MAC_PATH=/usr/bin:/bin:/usr/sbin:/sbin
HAKO_PATH=/opt/homebrew/bin:/usr/local/bin:$MAC_PATH
chmod +x npm/search.sh

part() { echo "--- $* ($(date +%T))"; }
# Runs a command for so many seconds at most.
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
# Runs a command with nothing but what Hako would give it: clean <path> <lang> <command…>
clean() {
  local path=$1 lang=$2
  shift 2
  at_most 20 env -i HOME="$HOME" PATH="$path" ${lang:+LANG="$lang"} "$@"
}
# What came of a command, in a line: said <what> <command…>
said() {
  local what=$1 out code
  shift
  out=$("$@" 2>&1)
  code=$?
  echo "$what: exit $code, $(printf %s "$out" | tr '\n' ' ' | cut -c1-300)"
}
marked() { xattr -p com.apple.quarantine "$1" 2>/dev/null || echo none; }

# A script that says it ran, without the network.
mkdir -p "$w/hello"
printf '#!/bin/bash\necho "ran with $1"\n' >"$w/hello/hello.sh"
chmod 755 "$w/hello/hello.sh"

measure() {
  part "1 the Mac"
  sw_vers
  /bin/bash --version | head -1
  said "jq of macOS" /usr/bin/jq --version
  said "curl of macOS" /usr/bin/curl --version
  said "Gatekeeper" spctl --status
  said "SIP" csrutil status
  # What an app started by the system gets, which is not what this shell has.
  launchctl submit -l hako.probe.env -o "$w/env" -- /usr/bin/env
  sleep 2
  launchctl remove hako.probe.env
  grep -E '^(PATH|LANG|LC_)' "$w/env"
  echo "UTF-8 locales: $(locale -a | grep -cE 'UTF-8$'), $(locale -a | grep -E '^(C|en_US|ja_JP)\.UTF-8$' | tr '\n' ' ')"

  part "2 the npm search, with the bash and jq of macOS alone"
  cd "$here/npm" || return
  local lang=${PROBE_LANG:-en_US.UTF-8} text
  for text in zod "react query" "@types/node" "日本語" '"; echo x & $(id)'; do
    if clean "$MAC_PATH" "$lang" ./search.sh "$text" >"$w/out" 2>"$w/err"; then
      echo "$text: $(jq -c '[.type, (.rows | length), .rows[0].title, .rows[0].detail, (.rows[0].actions | map(.name))]' "$w/out")"
    else
      echo "$text: exit $?, $(tail -1 "$w/err")"
    fi
    sleep 1 # npm turns away who asks too often
  done
  said "one letter" clean "$MAC_PATH" "$lang" ./search.sh z
  said "one letter, あ" clean "$MAC_PATH" "$lang" ./search.sh あ
  said "length of あ with LANG" clean "$MAC_PATH" "$lang" /bin/bash -c 'echo ${#1}' _ あ
  said "length of あ without" clean "$MAC_PATH" "" /bin/bash -c 'echo ${#1}' _ あ
  said "no network" clean "$MAC_PATH" "$lang" env https_proxy=http://127.0.0.1:1 ./search.sh zod
  cd "$here" || return

  part "3 commands of Homebrew, with the PATH of Hako"
  said "gh" clean "$HAKO_PATH" "" /bin/bash -c 'command -v gh jq'

  part "4 a downloaded zip"
  # .zip and not .hakoext, as some of these go by the name
  (cd "$w" && zip -qr hello.zip hello)
  xattr -w com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;" "$w/hello.zip"
  echo "the zip: $(marked "$w/hello.zip")"
  local how
  for how in unzip tar ditto python; do
    mkdir -p "$w/$how"
    case $how in
      unzip) at_most 10 unzip -q "$w/hello.zip" -d "$w/unzip" ;;
      tar) at_most 10 tar -xf "$w/hello.zip" -C "$w/tar" ;;
      ditto) at_most 10 ditto -xk "$w/hello.zip" "$w/ditto" ;;
      # Files written by the program itself, as Hako would.
      python) at_most 20 python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' "$w/hello.zip" "$w/python" ;;
    esac
    local file=$w/$how/hello/hello.sh
    echo "$how: $(ls -l "$file" | cut -c1-10), mark $(marked "$file")"
    chmod 755 "$file"
    said "$how, run" at_most 10 "$file" "$how"
  done
  # And one that has the mark for certain.
  cp "$w/hello/hello.sh" "$w/marked.sh"
  xattr -w com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;" "$w/marked.sh"
  said "marked, run" at_most 10 "$w/marked.sh" itself
  said "marked, given to bash" at_most 10 /bin/bash "$w/marked.sh" bash
  launchctl submit -l hako.probe.marked -o "$w/lo" -e "$w/le" -- "$w/marked.sh" launchd
  sleep 2
  launchctl remove hako.probe.marked
  echo "marked, started by launchd: $(cat "$w/lo" "$w/le" 2>/dev/null | head -2 | tr '\n' ' ')"

  part "5 a search that is stopped"
  # Takes the question and never answers.
  perl -MIO::Socket -e '$s = IO::Socket::INET->new(Listen => 9, LocalAddr => "127.0.0.1", LocalPort => 8399) or die; push @c, $s->accept while 1' &
  local deaf=$!
  sleep 1
  printf '#!/bin/bash\nfound=$(curl -s --noproxy "*" --max-time 30 http://127.0.0.1:8399/stopme)\necho "$found"\n' >"$w/slow.sh"
  chmod 755 "$w/slow.sh"
  local one
  for how in "the script alone" "its group"; do
    perl -e 'setpgrp(0, 0); exec @ARGV' "$w/slow.sh" &
    one=$!
    sleep 1
    if [[ $how == "its group" ]]; then kill -TERM -- "-$one"; else kill -TERM "$one"; fi
    sleep 0.3
    echo "$how: curl left $(pgrep -f 'curl.*stopme' | wc -l | tr -d ' ')"
    pkill -f 'curl.*stopme'
  done
  kill "$deaf"

  part "6 how long a start takes, in ms, the first and the middle of 20"
  printf '#!/bin/bash\necho "{}"\n' >"$w/a.sh"
  printf '#!/bin/bash\necho "{}" | /usr/bin/jq .\n' >"$w/b.sh"
  chmod 755 "$w/a.sh" "$w/b.sh"
  for how in a b; do
    perl -MTime::HiRes=time -e 'for (0 .. 20) { $t = time; `$ARGV[0]`; push @t, (time - $t) * 1000 } $f = shift @t; @t = sort { $a <=> $b } @t; printf "%s: %.1f, %.1f\n", $ARGV[1], $f, $t[10]' "$w/$how.sh" "$([[ $how == a ]] && echo "bash" || echo "bash and jq")"
  done
  part "end"
}

measure &
job=$!
(
  sleep "$LIMIT" >/dev/null 2>&1 # does not keep the log open once it is not needed
  echo "--- out of time"
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0
