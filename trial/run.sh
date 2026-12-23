#!/usr/bin/env bash
# A trial, not for merge (DEV-415): whether the signed app keeps its key in the
# data protection keychain, and a build put in its place reads it without
# macOS asking. No key is printed.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
dmgs="$1"
log="$HOME/trial.log"
db="$HOME/trial.db"
app=/Applications/Hako.app
service="Hako クリップボード履歴"
failed=0
: >"$log"
sw_vers
swiftc "$here/window.swift" -o "$here/window"

install() { # <build> <where>
  local mount
  mount="$(mktemp -d)"
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mount" "$dmgs/$1.dmg"
  rm -rf "$2"
  ditto "$mount/Hako.app" "$2"
  hdiutil detach -quiet "$mount"
}
ask() { # <what is tried> <app> <what> <the answer expected>
  local before answer="NO ANSWER in 10 s"
  before="$(wc -l <"$log")"
  open -n "$2" --args "$log" "$3" "$db" || answer="did not start"
  for _ in $(seq 1 40); do
    if (($(wc -l <"$log") > before)); then
      answer="$(tail -n 1 "$log")"
      break
    fi
    sleep 0.25
  done
  if [[ "$answer" == *"$4"* ]]; then
    echo "ok: $1 → $answer"
  else
    echo "FAILED: $1 → $answer; $("$here/window")"
    failed=1
    pkill -x hako
  fi
}

install A "$app"
codesign -dvv --entitlements - "$app" 2>&1 | grep -vi 'info.plist'
ask "A, no key yet" "$app" read "no key"
ask "A makes the key" "$app" make "key made"
ask "A reads it" "$app" read "from the first build"
ask "A adds another" "$app" add-again "second key refused; key read, database opened"
install B "$app"
ask "B in the place of A" "$app" read "from the first build"
install B "$HOME/Hako.app"
ask "B in another folder" "$HOME/Hako.app" read "from the first build"
install A "$app"
ask "back to A" "$app" read "from the first build"

if security find-generic-password -s "$service" >/dev/null 2>&1; then
  echo "FAILED: the older keychain has an item"
  failed=1
else
  echo "ok: the older keychain has no item"
fi

adhoc="$HOME/adhoc/Hako.app"
mkdir -p "$HOME/adhoc"
install B "$adhoc"
rm "$adhoc/Contents/embedded.provisionprofile"
codesign -f -s - "$adhoc"
ask "the same app, ad-hoc signed" "$adhoc" read "-34018"
find ~/Library/Logs/DiagnosticReports -name "hako*" 2>/dev/null
exit "$failed"
