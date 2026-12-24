#!/usr/bin/env bash
# Checks the Homebrew cask of Hako by putting it in a tap of its own on this
# Mac and installing the app with it, the way a person installs it from
# koki-develop/homebrew-tap.
#
# For a pull request, the cask points at the disk image this run built: the
# app is installed, started, upgraded and uninstalled, and nothing it wrote is
# left once the cask zaps it. macOS starts it at login all the while, as an
# older Hako had it do. For a release, it points at the disk image on
# the release, as published: the app is installed, and Gatekeeper is to take
# it as notarized. The cask that passed is written to the path given, for the
# job that puts it in the tap.
#
# usage: check-cask.sh <path to the .dmg> [<url of the .dmg on the release> <path to write the cask to>]
set -euo pipefail

dmg="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
release_url="${2:-}"
cask_out="${3:-}"
scripts="$(cd "$(dirname "$0")" && pwd)"

export HOMEBREW_NO_AUTO_UPDATE=1
export HOMEBREW_NO_ANALYTICS=1
export HOMEBREW_NO_INSTALL_CLEANUP=1

tap="hako-check/local"
cask="$tap/hako"
app="/Applications/Hako.app"
workdir="$(mktemp -d)"
mountpoint="$workdir/mount"
mkdir "$mountpoint"

cleanup() {
  diskutil eject "$mountpoint" >/dev/null 2>&1 || true
  brew uninstall --cask --force "$cask" >/dev/null 2>&1 || true
  brew untap --force "$tap" >/dev/null 2>&1 || true
}
trap cleanup EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

# The process of the app installed in /Applications, not of any other copy, nor one
# that Hako starts for a moment to read the clipboard, convert an image, look for
# files or ask for a permission.
running() {
  pgrep -lf "^$app/Contents/MacOS/" |
    grep -vE ' --(read-clipboard|convert-image|find-copied-files|tell-control|ask-for-control)( |$)' |
    cut -d ' ' -f 1 || true
}

# Waits up to 10 seconds for a check, a function named after what it checks.
wait_until() {
  local what="$1" check="$2"
  for _ in $(seq 1 100); do
    if "$check"; then return 0; fi
    sleep 0.1
  done
  fail "$what"
}
started() { [[ -n "$(running)" ]]; }
restarted() { [[ -n "$(running)" && "$(running)" != "$before" ]]; }
stopped() { [[ -z "$(running)" ]]; }
wrote_record() { [[ -d "$HOME/Library/Logs/me.koki.hako" ]]; }
# Hako registers itself with macOS, which System Events reads.
login_items() {
  osascript -e 'set text item delimiters to linefeed' \
    -e "tell application \"System Events\" to get ($1 of every login item) as text"
}
starts_at_login() { grep -qx "$app" <<<"$(login_items path)"; }
old_login_item_gone() { [[ ! -e "$old_login_item" ]]; }
# What macOS gives an app for the setting. It goes on giving one whose file is gone,
# which `defaults read` does not show.
chosen_hotkey() {
  osascript -l JavaScript -e 'ObjC.import("Foundation")' \
    -e '$.NSUserDefaults.alloc.initWithSuiteName("me.koki.hako").stringForKey("launcherHotkey").js || ""'
}
wrote_data() { [[ -d "$HOME/Library/Application Support/me.koki.hako" ]]; }

diskutil image attach --readOnly --nobrowse --mountPoint "$mountpoint" "$dmg" >/dev/null
version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$mountpoint/Hako.app/Contents/Info.plist")"
diskutil eject "$mountpoint" >/dev/null
sha256="$(shasum -a 256 "$dmg" | awk '{ print $1 }')"

brew tap-new --no-git "$tap" >/dev/null
tap_dir="$(brew --repository "$tap")"
mkdir -p "$tap_dir/Casks"
"$scripts/cask.sh" "$version" "$sha256" "${release_url:-file://$dmg}" >"$tap_dir/Casks/hako.rb"
cat "$tap_dir/Casks/hako.rb"

if brew style --cask "$cask"; then
  echo "ok: the cask passes brew style"
else
  fail "the cask does not pass brew style"
fi

brew install --cask "$cask"
installed="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"
[[ "$installed" == "$version" ]] || fail "the cask installed version $installed, not $version"
echo "ok: the cask installs Hako $version in /Applications"
# macOS runs a quarantined app from a copy nothing can be written to until a
# person has moved it, and Hako could not update itself there.
translocation="$(security translocate-policy-check "$app" 2>&1)"
echo "$translocation"
if ! grep -qi 'not translocate' <<<"$translocation"; then
  fail "macOS would run the installed app from another place than /Applications"
fi
echo "ok: macOS runs the installed app from /Applications"

if [[ -n "$release_url" ]]; then
  # Gatekeeper is asked about the app as Homebrew left it, quarantined. The
  # source is read rather than the exit status: where assessments are turned
  # off, spctl accepts anything.
  spctl --status || true
  assessment="$(spctl --assess --verbose=2 --type execute "$app" 2>&1 || true)"
  echo "$assessment"
  grep -q 'source=Notarized Developer ID' <<<"$assessment" ||
    fail "Gatekeeper does not take the installed app as notarized"
  echo "ok: Gatekeeper takes the installed app as notarized"
  if xcrun stapler validate "$app"; then
    echo "ok: the installed app carries its notarization ticket"
  else
    fail "the installed app carries no notarization ticket"
  fi
  brew uninstall --cask "$cask"
  [[ ! -e "$app" ]] || fail "the cask left $app behind"
  if [[ -n "$cask_out" ]]; then cp "$tap_dir/Casks/hako.rb" "$cask_out"; fi
  exit 0
fi

# A build of a pull request is signed but not notarized, so Gatekeeper would
# stop it opening; the quarantine Homebrew put on it is taken off, as the
# steps for trying a build by hand do.
xattr -dr com.apple.quarantine "$app"
# The file by which Hako 0.3.0 and earlier had macOS start them at login.
old_login_item="$HOME/Library/LaunchAgents/Hako.plist"
mkdir -p "$(dirname "$old_login_item")"
plutil -create xml1 "$old_login_item"
plutil -insert Label -string Hako "$old_login_item"
plutil -insert ProgramArguments -json "[\"$app/Contents/MacOS/hako\", \"--login\"]" "$old_login_item"
plutil -insert RunAtLoad -bool true "$old_login_item"
open "$app"
wait_until "Hako did not start from $app" started
before="$(running)"
echo "ok: Hako runs from $app (pid $before)"
wait_until "macOS does not start Hako at login, as an older one had it do" starts_at_login
wait_until "Hako left $old_login_item behind" old_login_item_gone
echo "ok: Hako takes over starting at login from an older one"

# An upgrade quits Hako, puts the new app in its place and opens it again.
# `brew outdated` lists what a `brew upgrade` that names nothing upgrades; one
# that names Hako could go further.
sed -i '' "s/^  version \"$version\"$/  version \"$version.1\"/" "$tap_dir/Casks/hako.rb"
outdated="$(brew outdated --cask --quiet)"
grep -q 'hako$' <<<"$outdated" ||
  fail "brew upgrade would leave an older Hako as it is (it would upgrade: ${outdated:-nothing})"
echo "ok: brew upgrade upgrades a Hako older than the cask"
brew upgrade --cask "$cask"
wait_until "Hako was not running again after the upgrade" restarted
echo "ok: an upgrade quits Hako and opens the new one (pid $(running))"
wait_until "macOS does not start Hako at login after an upgrade" starts_at_login
echo "ok: macOS starts Hako at login after an upgrade"

# One that has updated itself is newer than what Homebrew installed, and newer
# than a cask that is behind: an upgrade is not to put the older one back.
newer=9999.0.0
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $newer" "$app/Contents/Info.plist"
sed -i '' "s/^  version \"$version.1\"$/  version \"$version.2\"/" "$tap_dir/Casks/hako.rb"
brew upgrade --cask "$cask"
installed="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"
[[ "$installed" == "$newer" ]] || fail "an upgrade put $installed in the place of $newer"
echo "ok: an upgrade leaves a Hako alone that has updated itself"

# The Hako that runs has written its record and its data, which zapping is to
# remove. Nothing else runs Hako in this job before it.
wait_until "Hako wrote no record in ~/Library/Logs" wrote_record
wait_until "Hako wrote no data in ~/Library/Application Support" wrote_data
echo "ok: Hako wrote its record and its data"
# A hotkey the user chose, as Hako keeps it (preferences.rs).
defaults write me.koki.hako launcherHotkey -string '{"key":49,"control":true,"option":true}'
[[ -n "$(chosen_hotkey)" ]] || fail "macOS does not give the hotkey that was chosen"

# A Hako that hangs does not quit when it is asked to. The upgrade above shows that
# Homebrew quits one that does not hang.
kill -STOP "$(running)"

brew uninstall --cask --zap "$cask"
wait_until "a Hako that hangs still runs after it was uninstalled" stopped
echo "ok: uninstalling ends a Hako that hangs"
[[ ! -e "$app" ]] || fail "the cask left $app behind"
echo "ok: uninstalling removes $app"

# By its name, as System Events has no path for one whose app is gone.
left="$(login_items name)"
if grep -qx Hako <<<"$left"; then fail "zapping the cask left the login item behind"; fi
echo "ok: zapping the cask removes the login item"

left="$(chosen_hotkey)"
[[ -z "$left" ]] || fail "a Hako installed after the cask was zapped still has the hotkey $left"
echo "ok: zapping the cask removes the settings"

# What Hako wrote in the Library is under its identifier, or its name for the
# file of the login item of an older one.
left="$(find "$HOME/Library" -maxdepth 3 \( -iname '*me.koki.hako*' -o -name 'Hako.plist' \) 2>/dev/null || true)"
if [[ -n "$left" ]]; then
  fail "zapping the cask left these behind:
$left"
fi
echo "ok: zapping the cask leaves nothing of Hako in ~/Library"
