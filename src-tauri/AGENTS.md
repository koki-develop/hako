# The Rust code

`src/lib.rs` wires the modules into the app: a new source of launcher items, command, plugin or window event is registered there. Which folder a module goes in, and what it may use: `ARCHITECTURE.md`.

## Rules

- **What only macOS can do** goes in a `platform.rs` (or `panel/material.rs`), behind `#[cfg(target_os = "macos")]`, or in a folder `platform/` beside it, with a stand-in for Linux, so that the code compiles and its tests run there. Crates for Apple alone go under `[target.'cfg(target_os = "macos")'.dependencies]`. `unsafe` stays there, in `system.rs`, in `runner/` and in tests, and each use says why it is sound.
- **What can be decided without a window** goes in a module of its own without Tauri types, with unit tests.
- **A class or method macOS may not have** is looked up before it is used, or Hako stops there. `once_drawn` in `windows/platform.rs` does so.
- **The launcher, the history over it (`clipboard/over.rs`), the switcher, the notice of a copy (`toast.rs`) and a translation's card (`translation/card.rs`)** are panels (`panel.rs`). Tauri's window for one never shows, so its position, size, visibility and focus say nothing.
- **A window besides these and the steps to a permission** (`permissions/steps.rs`) is declared in `tauri.conf.json` with `create`, `visible` and `focus` false, or Tauri makes it at the start, and opened through `windows::open`, or `reopen` after a restart, which has Hako in the Dock first and shows the window once its page has drawn. What its page may ask of Tauri is in `capabilities/`, a file for each window. It does not limit Hako's own commands: any page can call them.
- **What is on the clipboard** is read in a process of its own (`clipboard/read.rs`, `translation/card/borrowed.rs`), as the app it is from can hang. Three exceptions: macOS asks the user (`ask_by_reading`), files pasted for a Bot (`bots/attach/platform.rs`), and a paste of what Hako has just put there into a window of its own (`base/taking.rs`).
- **A file copied on this Mac** is never opened, as macOS would ask the user first, and its disk is asked only in a process of its own too (`clipboard/files.rs`). One the user gives a Bot is opened, in such a process alone (`bots/attach.rs`).
- **Hako quits and reopens itself** to update while nobody uses it, and when the user has it restart (`handover.rs`). Work it does in the background for the user, which that would cut off, gets a field in `updates/in_use.rs`. Nothing calls Tauri's `restart` (`quit.rs`).
- **What works in Claude Code** gets it from `ai::claude_code` alone and is an `ai::Feature` (`base/ai.rs`), which says when it holds up an update, how the next Hako has it go on, and how it stops: the user turns all of them on and off at once.
- **The keys that other apps have** are unknown: macOS does not say.
- **Settings** are read from where they are kept each time. One that macOS keeps itself, such as the start at login, is asked of macOS, and any other goes in the user defaults through `preferences.rs`, not in `hako.db`.

## The record

`log::error!` for a failure, `log::info!` for an event worth knowing about later. The file is `~/Library/Logs/me.koki.hako/hako.log`, and it is how a problem on someone's Mac is found.

- An error in it fails the checks of the built app (`checks/`), so what is to be expected is no `log::error!`.
- Paths, counts, times and the text of errors go in. What the user typed, the content they work with and the path of a file they copied never do, and Hako's own errors do not put them in their text.
- The home folder is written as `~`, as it has the name of the user (`logging/home.rs`).
- The keys of items are recorded and stored, so a key never holds that content (`items.rs`).
- Before adding a dependency, look at what it logs at Info and above: that is recorded too.

## The databases

`hako.db` and the clipboard history, `clipboard/history.db`, in `~/Library/Application Support/me.koki.hako/`. Both are opened by `store.rs`, and each has its own list of migrations (`store.rs`, `clipboard/history.rs`). One that has shipped is never edited: a change is a new one at the end. What a part of Hako needs when it starts is read as the file is opened, so that damage found there makes a new file. When the keychain refuses the key of the history, there is no history: no way around it.

`fixtures/` has what an earlier Hako made of each. When a new version of SQLCipher cannot read one, do not make it again: that version would delete the history of everyone who updates.

## Tests

Unit tests are at the bottom of the module they cover, and what they share is in `testing.rs`. A test that asks macOS something is `#[cfg(all(test, target_os = "macos"))]` and runs on a Mac alone. `check-rust.yml` runs them there, but for those that need Claude Code: CI runs these when a pull request that is ready changes `base/ai*`, `features/bots/` or `runner/`, and every morning. One that needs the main thread goes in `tests/`, as no `#[test]` runs there. What only a running app can show is checked in `checks/`.

## Licenses

The licenses of the libraries are written each time the app is built (`licenses/generate.sh`), so a changed dependency needs nothing by hand unless the build stops:

- A license not in `accepted` in `licenses/about.toml`: read it, and add it if Hako can be given to people under it.
- A crate whose license text was not found: say where the text is, under `clarify` in the same file.

To check them on Linux: `bun run build`, `bun run licenses`, then `.github/scripts/check-licenses.sh src-tauri/target/licenses aarch64-apple-darwin`, from the root of the repository.

## Builds made by hand

A build made on a Mac by hand is ad-hoc signed (`signingIdentity` is `-`). macOS takes it for another app than the builds of CI, so permissions given to one do not carry over to the other. It has neither the entitlements nor the profile that CI adds (`signing/`), so it starts, but has no key and no clipboard history.
