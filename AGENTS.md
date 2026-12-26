# Hako

Everyday tools in one box for macOS. Hako lives in the menu bar, and a hotkey, Option+Space at first, shows its launcher. It is a Tauri 2 app: the behaviour is in Rust (`src-tauri/`), and React pages (`src/`) draw what is in the windows.

## Where things are

Read the `AGENTS.md` of a folder before changing anything in it: not every agent loads it by itself.

- `src-tauri/`: the Rust code, the database, the record, the licenses. `src-tauri/AGENTS.md`, for the icons `src-tauri/icons/AGENTS.md`, for signing `src-tauri/signing/AGENTS.md` and for the casks `src-tauri/casks/AGENTS.md`
- `src/`: the pages. `src/AGENTS.md`
- `site/`: the web page, in plain HTML and CSS. What goes into main is published at once, and as no version
- `checks/`: Swift tests that drive the built app on a Mac. `checks/AGENTS.md`
- `.github/`: CI, signing and releases, with the steps for a release that failed. `.github/AGENTS.md`

## What must stay true

- The launcher takes the keyboard without bringing Hako to the front, and hiding it gives the keyboard back to the app that had it.
- A window shows once its page has drawn what it has to show, and the launcher never shows the text it was hidden with. When a page never draws, each window has its own way: one shows after some seconds, another never. The launcher waits for its page to be ready, and for each source of items that does not say otherwise (`is_waited_for`), however long that takes: one that never gets ready keeps it from ever showing.
- How the pages, the menu and the dialogs look and ask is in `src/DESIGN.md`, and the words of their short Japanese are in `src/AGENTS.md`. Read both before you change any.
- Neither the record nor `hako.db` holds what the user typed or the content they work with. The clipboard history holds what was copied, passwords too, so it is encrypted.
- What a new feature can do is found in the launcher too. Quitting Hako and starting it at login are not.
- No fallback, setting or option that nobody asked for.
- The `README.md` says how to use Hako, not how it works inside.

## Commands

Development happens on Linux, and only CI has a Mac. Use Bun, not npm, pnpm or yarn. Rust needs `libssl-dev`, `libgtk-3-dev` and `libwebkit2gtk-4.1-dev` to build there. Without them the hooks stop a commit that has Rust in it, as one that ends a merge can.

- `bun run typecheck`: typecheck the pages
- `bun run lint`: oxlint, warnings fail
- `bun run doctor`: react-doctor, warnings fail. It prints an "Agent guidance" block: where that differs from this file, this file wins.
- `bun run fmt`: format the pages, JSON, YAML, TOML and Markdown
- `bun run test`: Vitest once. One file: `bun run test <path>`

In `src-tauri/`:

- `cargo test`: the Rust tests, without a build of the pages
- `cargo fmt`: format
- `cargo clippy --all-targets -- -D warnings`: lint

Lint the code that only macOS compiles as well, from Linux (`rustup target add aarch64-apple-darwin` first, again after each update of Rust):

```sh
CC_aarch64_apple_darwin=true AR_aarch64_apple_darwin=true cargo clippy --target aarch64-apple-darwin --all-targets -- -D warnings
```

## Commits and pull requests

- Run `mise trust && mise bootstrap` in a new clone before the first commit (`npm i -g @jdxcode/mise` without mise). It installs the tools, the dependencies and the git hooks, without which git commits unchecked and says nothing. The hooks lint for macOS too, so add its target first (see Commands).
- Never go around the hooks (`lefthook.yml`). Where mise is not activated in the shell, go through it: `mise exec -- git commit …`, `mise exec -- git push …`, and `mise exec -- rustup target add …`, which otherwise adds to another Rust.
- Commits and the titles of pull requests follow Conventional Commits. The title becomes the commit on main, which release-please makes the version and `CHANGELOG.md` from: do not edit either by hand.
- Write the title and body of a pull request in Japanese, only the type in English. `src/AGENTS.md` says how, also to merge one of Renovate's.
- The repository is public. Put no number or link of a private tracker in the code, a commit, a branch name or a pull request.
- Open a pull request as a draft, and mark it ready once its review is done and the commands above pass, or sooner when the work needs what only all of CI shows. CI checks a draft on Linux alone, where no Rust test runs: one that changes Rust passes `check-rust.yml` before it is ready (`.github/AGENTS.md`).

## Dependencies

- Add or update only versions published at least 7 days ago (2 for Claude Code), pinned exactly. Bun enforces it for npm packages (`bunfig.toml`). Nothing does for `mise.toml` and Cargo: after a change to `Cargo.lock`, check the publish date of each changed crate and pin back the ones that are too new with `cargo update -p <crate> --precise <version>`.
- Renovate keeps them up to date, in drafts. Update them one at a time, and mark one ready once you read what changed. Pin a new tool where Renovate sees it, with a custom manager if need be.

## Keeping these files short

These files hold what an agent needs before it starts and cannot find in the code: commands, rules, traps, and decisions with their reasons.

- What a file does is in the comment at its top or on its main item, and why a line is as it is, beside the line. A rule is here only when someone can break it without opening the file that says it.
- A rule for one folder goes in the `AGENTS.md` of that folder, and one for how things look or act in `src/DESIGN.md`.
- Each file is 6,000 bytes at most, which the hooks and CI check. When one is full, move something out.
- A pull request that adds a feature usually changes none of these files. When it makes a line in one of them untrue, it fixes the line: read this file and those of the folders you changed again at the end, and search the others for the files you changed.
- A rule of the owner that holds for later changes too goes in with the first pull request that follows it, unless it is private.
