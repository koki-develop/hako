# Hako

Everyday tools in one box for macOS. Hako lives in the menu bar: a hotkey, Option+Space at first, shows a launcher that finds and opens apps and the panes of System Settings, and other windows, such as the settings, are ordinary windows of a Mac app. It is a Tauri 2 app: the behaviour is in Rust (`src-tauri/`), and React pages (`src/`) draw what is in the windows. macOS only.

## Where things are

Read the `AGENTS.md` of a folder before changing anything in it. Some agents load it by themselves and some do not.

- `src-tauri/`: the Rust code, the database, the record, the licenses. `src-tauri/AGENTS.md`, for the icon `src-tauri/icons/AGENTS.md`, for signing `src-tauri/signing/AGENTS.md` and for the casks `src-tauri/casks/AGENTS.md`
- `src/`: the pages, one folder for each window. `src/AGENTS.md`
- `checks/`: Swift tests that drive the built app on a Mac. `checks/AGENTS.md`
- `.github/`: CI, signing and releases, with the steps for a release that failed. `.github/AGENTS.md`

Most files say what they are for, at their top or on their main item, and the reason behind a line is in a comment beside it.

## What must stay true

- The launcher takes the keyboard without bringing Hako to the front, and hiding it gives the keyboard back to the app that had it.
- A window shows once its page has drawn what it has to show, and the launcher never shows the text it was hidden with. Another window shows after some seconds even so (`PAGE_WAIT`, `DRAW_WAIT` in `switching.rs`), the notice of a copy and the history over the launcher not at all, but the launcher, and the steps to a permission, wait for their page however long that takes: a page or a source of items it waits for that never gets ready keeps the launcher from ever showing.
- On the first start the welcome shows in the place of the launcher. The hotkey of the launcher works only while it asks for it, and the others once it closes. One the user chooses in the settings works at once.
- The text Hako shows is short, plain Japanese, in the pages, the menu and the dialogs. Do not add sentences that explain, and put a 「、」 only where the sentence needs it.
- The record never holds what the user typed or the content they work with. `hako.db` never holds what the user typed. The clipboard history holds what was copied, passwords too, so it is encrypted, and what was deleted does not stay in its file for long.

## Commands

Development happens on Linux, and only CI has a Mac. Use Bun, not npm, pnpm or yarn. On Linux, SQLCipher needs OpenSSL to build (`libssl-dev`).

| Command             | What it does                                 |
| ------------------- | -------------------------------------------- |
| `bun run typecheck` | Typecheck the pages                          |
| `bun run lint`      | oxlint, warnings fail                        |
| `bun run doctor`    | react-doctor, warnings fail                  |
| `bun run fmt`       | Format the pages, JSON, YAML, TOML, Markdown |
| `bun run test`      | Vitest once. One file: `bun run test <path>` |

In `src-tauri/`:

| Command                                     | What it does                                 |
| ------------------------------------------- | -------------------------------------------- |
| `cargo test`                                | The Rust tests, without a build of the pages |
| `cargo fmt`                                 | Format                                       |
| `cargo clippy --all-targets -- -D warnings` | Lint                                         |

Lint the code that only macOS compiles as well, from Linux (`rustup target add aarch64-apple-darwin` first, again after each update of Rust):

```sh
CC_aarch64_apple_darwin=true AR_aarch64_apple_darwin=true cargo clippy --target aarch64-apple-darwin --all-targets -- -D warnings
```

`react-doctor` prints an "Agent guidance" block. Where it differs from this file, this file wins.

## Commits and pull requests

- Run `mise trust && mise bootstrap` in a new clone before the first commit (`npm i -g @jdxcode/mise` where there is no mise). It installs the tools, the dependencies and the git hooks. The hooks lint for macOS too, so add its target first (see Commands), and without the hooks git commits unchecked and says nothing.
- Never go around the hooks (`lefthook.yml`). Where mise is not activated in the shell, go through it: `mise exec -- git commit …`, `mise exec -- git push …`.
- Commits follow Conventional Commits: release-please makes the version and `CHANGELOG.md` from them. Do not edit either by hand.
- Open a pull request as a draft, and mark it ready once its review is done and the commands above pass, or sooner when the work needs what only all of CI shows. One that changes Rust passes `check-rust.yml` first either way. CI checks a draft on Linux alone, and on macOS too once it is ready (`.github/AGENTS.md`).

## Dependencies

- Add or update only versions published at least 7 days ago (2 for Claude Code), pinned exactly. Bun enforces it for npm packages (`bunfig.toml`). Nothing does for `mise.toml` and Cargo: after a change to `Cargo.lock`, check the publish date of each changed crate and pin back the ones that are too new with `cargo update -p <crate> --precise <version>`.
- Renovate keeps them up to date. Pin a new tool where Renovate sees it, with a custom manager if need be.

## Keeping these files short

These files hold what an agent cannot find in the code and needs before it starts: commands, rules, traps, and decisions with their reasons.

- What a file does goes in the comment at its top, and why a line is as it is goes beside the line. Do not repeat either here.
- A rule for one folder goes in the `AGENTS.md` of that folder.
- Each file is 6,000 bytes at most, which the hooks and CI check. When one is full, move something out rather than write more densely.
- A pull request that adds a feature usually changes none of these files. When a line here is no longer true, fix it in the same pull request.
