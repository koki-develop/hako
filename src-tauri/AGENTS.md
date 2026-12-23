# The Rust code

`src/lib.rs` wires the modules into the app: a new source of launcher items, command, plugin or window event is registered there.

## Rules

- **What only macOS can do** goes in a `platform.rs` (or `panel/material.rs`), behind `#[cfg(target_os = "macos")]`, with a stand-in for Linux, so that the code compiles and its tests run there. Crates for Apple alone go under `[target.'cfg(target_os = "macos")'.dependencies]`. `unsafe` stays in those files, `system.rs` and `testing.rs`, and each use says why it is sound.
- **What can be decided without a window** goes in a module of its own without Tauri types, with unit tests, as `placement.rs`, `search.rs` and `updates/status.rs` do.
- **A class or method macOS may not have** is looked up before it is used, or Hako stops there. One is not public, as nothing public does it: WebKit's word that the page has drawn (`once_drawn` in `windows/platform.rs`).
- **The launcher's window is a panel** (`panel.rs`). Tauri's window for it never shows, so its position, size, visibility and focus say nothing.
- **A window besides the launcher and the steps to a permission** (`permissions/steps.rs`) is declared in `tauri.conf.json` with `create`, `visible` and `focus` false, or Tauri makes it at the start, and opened through `windows::open`, which has Hako in the Dock first and shows the window once its page has drawn. What its page may ask of Tauri is in `capabilities/`, a file for each window. Hako's own commands are not limited by it: any page can call them.
- **An app is launched, never opened as a location** (`openURL`): macOS takes that for Hako changing the app and stops it. clippy forbids it. The address of a pane of System Settings is no app, and is opened so.
- **What is on the clipboard** is read in a process of its own (`clipboard/read.rs`), never in Hako: the app it was copied in can hang, and would take Hako with it for minutes. The one exception has macOS ask the user, off the main thread (`clipboard::ask_by_reading`).
- **A file copied on this Mac** is never opened, as macOS would ask the user first. Its disk is asked only in a process of its own too (`clipboard/files.rs`).
- **Hako quits and reopens itself** to update while nobody uses it. Work it does in the background for the user, which that would cut off, gets a field in `updates/in_use.rs`.
- **Settings** are read from where they are kept each time. One that macOS keeps itself, such as the start at login, is asked of macOS, and any other goes in the user defaults through `preferences.rs`, not in `hako.db`.
- **A hotkey** is an `Action` in `hotkey.rs`. While one is chosen, Hako registers the shortcuts of macOS to hear of them, and macOS acts on them too (`hotkey/listener.rs`). macOS does not say which keys other apps have.
- **The content security policy** (`tauri.conf.json`) allows only what the pages load today. Something new needs its own allowance there. `bun run tauri dev` runs without the policy, so only the built app shows a mistake, in the record.

## The record

`log::error!` for a failure, `log::info!` for an event worth knowing about later. The file is `~/Library/Logs/me.koki.hako/hako.log`, and it is how a problem on someone's Mac is found.

- Paths, counts, times and the text of errors go in. What the user typed, the content they work with and the path of a file they copied never do, and Hako's own errors do not put them in their text.
- The home folder is written as `~`, as it has the name of the user (`src/logging/home.rs`).
- The keys of items are recorded and stored, so a key never holds that content (`src/items.rs`).
- Printing is denied by clippy, as nothing keeps it. A build script that has to print allows it there alone.
- Before adding a dependency, look at what it logs at Info and above: it goes in the record too.

## The databases

`hako.db` and the clipboard history, `clipboard/history.db`, in `~/Library/Application Support/me.koki.hako/`. Both are opened by `src/store.rs`. A migration that has shipped is never edited: a change is a new one at the end of the list. What a part of Hako needs when it starts is read as the file is opened, so that damage found there makes a new file.

The images of the history are files in `clipboard/images/`, each encrypted with a key that only its row has. A file there without a row is deleted.

`fixtures/` has what an earlier Hako made of each. When a new version of SQLCipher cannot read one, do not make it again: that version would delete the history of everyone who updates.

The key of the history is in the data protection keychain, with no way around it when that refuses: there is no history then.

## Tests

Unit tests are at the bottom of the module they cover, and what they share is in `testing.rs`. A test that asks macOS something is `#[cfg(all(test, target_os = "macos"))]` and runs on a Mac alone. `check-rust.yml` runs them all there, as its first lines say. One that needs the main thread goes in `tests/`, as no `#[test]` runs there. What only a running app can show is checked in `checks/`.

## Licenses

The licenses of the libraries are written each time the app is built (`licenses/generate.sh`), so a changed dependency needs nothing by hand unless the build stops:

- A license that is not in `accepted` in `licenses/about.toml`: read it, and add it if Hako can be given to people under it.
- A crate whose license text was not found: say where the text is, under `clarify` in the same file.

To check them on Linux before CI does: `bun run build`, `bun run licenses`, then `.github/scripts/check-licenses.sh src-tauri/target/licenses aarch64-apple-darwin`, from the root of the repository.

## Builds made by hand

A build made on a Mac by hand is ad-hoc signed (`signingIdentity` is `-`). macOS takes it for another app than the builds of CI, so permissions given to one do not carry over to the other. It has neither the entitlements nor the profile that CI adds (`signing/`), so it starts, but has no key and no clipboard history.
