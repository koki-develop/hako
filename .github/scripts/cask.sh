#!/usr/bin/env bash
# Writes the Homebrew cask of Hako to standard output, as it goes in
# Casks/hako.rb of koki-develop/homebrew-tap. check-cask.sh checks it with the
# disk image of a pull request, then with the one on a release.
#
# usage: cask.sh <version> <sha256 of the .dmg> <url of the .dmg>
set -euo pipefail

version="$1"
sha256="$2"
url="$3"

# Hako updates itself (updates.rs). `auto_updates` tells Homebrew so: it then
# goes by the version of the app that is installed, and `brew upgrade` leaves
# alone one that is as new as the cask or newer.
#
# What Hako writes outside the app: what it remembers (store.rs), the record
# (logging.rs), the login item
# (tauri-plugin-autostart names it after the app), and what the web view and
# macOS keep for it. An upgrade runs `uninstall` too, so these go in `zap`
# alone, which leaves the login item in place across upgrades.
cat <<CASK
# typed: strict
# frozen_string_literal: true

cask "hako" do
  version "$version"
  sha256 "$sha256"

  url "$url"
  name "Hako"
  desc "Everyday tools in one box"
  homepage "https://github.com/koki-develop/hako"

  auto_updates true
  depends_on arch: :arm64
  depends_on :macos

  app "Hako.app"

  uninstall quit: "me.koki.hako"

  zap trash: [
    "~/Library/Application Support/me.koki.hako",
    "~/Library/Caches/me.koki.hako",
    "~/Library/HTTPStorages/me.koki.hako",
    "~/Library/LaunchAgents/Hako.plist",
    "~/Library/Logs/me.koki.hako",
    "~/Library/Preferences/me.koki.hako.plist",
    "~/Library/Saved Application State/me.koki.hako.savedState",
    "~/Library/WebKit/me.koki.hako",
  ]
end
CASK
