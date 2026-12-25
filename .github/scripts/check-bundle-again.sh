#!/usr/bin/env bash
# Checks when bundle.sh tries again: only while hdiutil is busy, and not
# forever. bun is a stand-in, which fails as the files below say.
#
# usage: check-bundle-again.sh
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/bundle.sh"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
cd "$workdir"
export PATH="$workdir/bin:$PATH" BUNDLE_PAUSE=0

mkdir bin
cat >bin/bun <<'BUN'
#!/usr/bin/env bash
printf '%s\n' "$*" >>calls
error="$(sed -n "$(wc -l <calls)p" errors)"
if [[ -n "$error" ]]; then
  echo "failed to bundle project: error running bundle_dmg.sh: \`failed to run bundle_dmg.sh: $error\`" >&2
  exit 1
fi
BUN
chmod +x bin/bun

# usage: expect <what> <passes|fails> <how many times it bundles> <the error of each time>...
expect() {
  local what="$1" expected="$2" times="$3" seen=passes
  shift 3
  : >calls
  printf '%s\n' "$@" >errors
  "$script" --config old.json --config '{"a": 1}' >output 2>&1 || seen=fails
  if [[ "$seen" != "$expected" || "$(sort calls | uniq -c | xargs)" != "$times run tauri bundle --no-sign --config old.json --config {a: 1}" ]]; then
    echo "FAILED: $what: it $seen, not $expected $times times" >&2
    sed 's/^/  /' calls output >&2
    exit 1
  fi
}

busy="hdiutil: create failed - Resource busy"
expect "when nothing fails" passes 1 ""
expect "when hdiutil is busy once" passes 2 "$busy" ""
expect "when hdiutil is busy twice" passes 3 "$busy" "$busy" ""
expect "when hdiutil stays busy" fails 3 "$busy" "$busy" "$busy" ""
expect "when hdiutil fails otherwise" fails 1 "hdiutil: create failed - No space left on device" ""
expect "when Tauri tried again and something else fails" fails 1 "hdiutil: couldn't eject disk4 - Resource busy; hdiutil: convert failed - No space left on device" ""
expect "when it fails otherwise after hdiutil was busy" fails 2 "$busy" "no such file" ""
echo "ok: the app is bundled again only while hdiutil is busy"
