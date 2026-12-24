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
# Homebrew asks Hako to quit and, after 10 seconds, removes it even while it runs.
# `signal` ends one that did not quit, which would go on without its files. The
# clipboard history takes that (history.rs). An upgrade leaves the signal out.
#
# What Hako leaves outside the app: what it remembers (store.rs), the record
# (logging.rs), its login item (autostart.rs) and the file that was it up to
# 0.3.0, and what the web view and macOS keep for it. An upgrade runs
# `uninstall` too, so these go in `zap` alone, which leaves the login item in
# place across upgrades.
#
# macOS keeps the settings (preferences.rs) in memory as well and gives them to a
# Hako installed later, even when their file is gone, so `defaults` deletes them
# first. It fails, and says so, where the user never chose any.
#
# The oldest macOS is `bundle.macOS.minimumSystemVersion` in tauri.conf.json.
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
  depends_on macos: :ventura

  app "Hako.app"

  uninstall quit:   "me.koki.hako",
            signal: [["TERM", "me.koki.hako"]]

  zap login_item: "Hako",
      script:     {
        executable:   "/usr/bin/defaults",
        args:         ["delete", "me.koki.hako"],
        must_succeed: false,
        print_stderr: false,
      },
      trash:      [
        "~/.hako/extensions",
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
