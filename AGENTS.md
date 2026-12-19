# Hako — Everyday tools in one box for macOS

Hako lives in the menu bar and has no Dock icon. Option+Space shows the launcher, a search input on the display under the cursor; pressing it again, Escape, or giving the keyboard to anything else hides it. With nothing typed it lists every app: the ones opened from Hako lately first, the rest by name. Typing lists every app that matches, by their Japanese or English name, each with its icon, eight rows at a time: a longer list scrolls. Apps that match about as well come in the order of how much they were opened from Hako lately; an app that clearly matches better stays above. ctrl+n / ctrl+p move the selection, the list follows it, and Enter opens the selected app. A click on a row opens its app. Once the mouse moves, the row under it is lit, more faintly than the selected row, until a key is pressed or the launcher is hidden; the selection stays where the keys put it.

## Layout

The behaviour lives in Rust (`src-tauri/src/`); the webview draws the input and the list.

- `lib.rs` — wires the modules into the Tauri app.
- `logging.rs` — the record Hako keeps of what it did and what failed (see "The record" below), and the `record_page_error` command.
- `launcher.rs` — the launcher window: show, hide, toggle, and the `hide_launcher` and `resize_launcher` commands. Every way the launcher is hidden goes through one function, which tells the page. When the Mac changes between light and dark, every source is asked to bring its items up to date. When the launcher hid its window for an app that then did not take the keyboard, it gives the keyboard back to the app that had it, unless it is showing again. The page sizes the window, also while it is hidden, and the window is shown as tall as the page left it. Before the launcher is first shown, it finishes the window to its material and records which one it is; whenever the window shows or changes size, macOS draws its shadow again.
- `launcher/platform.rs` — what only macOS can do for the launcher window: tell the material behind the page (Liquid Glass, the HUD or none), and, on Liquid Glass, clip the window to its round corners, which the glass leaves square for the shadow, and tint the glass toward black in dark mode and toward white in light mode, as Spotlight stays dark or light whatever is behind it: on its own the glass takes the brightness of what is behind it, and text on it would not read over a page of the other brightness. The class of the glass is looked up by its name before it is named as a type, as macOS 15 and earlier do not have it. Linux gets stand-ins.
- `items.rs` — what the launcher lists, whatever kind each item is: the sources of items, the `search_items` and `run_item` commands, and the `items-changed` event. Every source is registered in `lib.rs`. A search runs once over the items of every source and puts them in one order, given how much each item was used; with nothing typed it lists every item of the sources that say so (the apps), and the items of the others used lately. Running an item hands its key to the source of its kind, and `run_item` answers the page once the source says how the run ended, waiting off the main thread; an item that ran is recorded as used, and the page hears `items-changed`. An item's id is `<kind>:<key>` and the page reads nothing in it. Each time the launcher is shown, and each time the look of the Mac changes (light or dark, the icon style), every source is asked to bring its items up to date.
- `apps.rs` — the apps the launcher can open, as the source of items of kind `app` (keyed by path): the list of them, opening one, and the `icon` protocol. Opening one asks macOS to launch it on the main thread and hides the launcher at once; macOS says later whether it launched, and when it did not, Hako gives the keyboard back to the app that had it. The list is rebuilt on a background thread at start, each time the launcher is shown, and each time the look macOS draws icons in changes: light or dark, and the icon style (System Settings, Appearance, "Icon & widget style"), which macOS says has changed with a notification Hako watches from the start. One rebuild runs at a time, followed by one in the look last asked for meanwhile when it differs. The page hears `items-changed` when the list is ready. An item carries the address of its app's icon, not the picture, and the protocol answers the page asking at that address, for the apps in the list alone.
- `apps/scan.rs` — looking for the apps on disk: where it looks, their names, and when the folder and the Info.plist of each last changed. No Tauri types.
- `apps/icons.rs` — the icons: the address of one, the PNGs made so far, and the one thread that makes them. It makes what the page asks for first, and after a rebuild the icons not made yet. An icon is made again when the folder or the Info.plist of its app has changed: macOS reads an icon again when the folder changes, and until then may keep handing out the icon it had. It is also made again in each new look (light or dark, and how many times the icon style changed), drawn in the appearance of that look, and its address carries a number that each new look counts up, so that the page never gets an earlier picture back. An icon style set to Auto (System Settings) gives the icon for the light or the dark the Mac is in when the icon is made. The record says which icons took a second or more to make. No Tauri types.
- `apps/platform.rs` — what only macOS can do for the apps: the name the Finder shows for one, its icon as a PNG drawn in light or dark, hearing that the icon style changed, and launching one. An app is launched as an app, never opened as a location (`openURL`): macOS takes that for Hako changing the app, and App Management stops it and tells the user. `src-tauri/clippy.toml` forbids those methods. Linux gets stand-ins. The `unsafe` code of the app is here and in `launcher/platform.rs`, and each use says why it is sound.
- `search.rs` — fuzzy matching of a query against names, and the order of the results: how well each matches, plus less than half a matched letter for use, then by name; with no query, the items used lately, then the rest by name. Pure, no Tauri types.
- `usage.rs` — the items opened from the launcher: each opening in the database, and in memory the weight of each item, which halves every 30 days. Searches read the memory alone. No Tauri types.
- `store.rs` — the database (see "What Hako remembers" below): opening it, and the one list of the migrations of its tables. No Tauri types.
- `placement.rs` — where the launcher goes on a display. Pure, no Tauri types.
- `hotkey.rs` — the global hotkeys. Every system-wide key is defined here.
- `tray.rs` — the menu bar icon and its menu.
- `menu.rs` — the application menu, which is what makes ⌘C / ⌘V work in the input.
- `autostart.rs` — starting at login. A start at login passes `--login`, and does not show the launcher.
- `licenses/` (in `src-tauri/`, not `src-tauri/src/`) — the licenses of the libraries Hako is built with, which go in the app. `generate.sh` writes them, `about.toml` says which licenses a crate may have and where the text of a license is for the crates cargo-about finds none for, and `rust-crates.hbs` is the page cargo-about fills in. oxfmt leaves `.hbs` files alone (`ignorePatterns` in `.oxfmtrc.json`): it reads them as Glimmer templates, and cannot read this one.
- `src/App.tsx` — the input and the list, a row of which is the icon of an item and its name. It asks Rust for the items that match, every item when nothing is typed, runs the selected one on Enter and the one in a row clicked, telling items apart by id, hides the launcher on Escape, sizes the window to what it shows, and searches again when Rust says the items changed. When Rust says the launcher was hidden, it empties the input, puts back at once the list it had for an empty input and asks for it again, so that the launcher is shown again with that list from its first frame; when it was shown, it empties itself again only when text reached the input meanwhile. It draws only the rows `list.ts` says to, and keeps the image of a row whose icon gets a new address, so that it shows the icon it had until the new one has loaded (macOS can take seconds to make the icons of a new style), scrolls the list only when `list.ts` places it, and keeps the keyboard in the input when anything else is pressed. It lights the row under the pointer only once the pointer has moved or the wheel has turned, as WebKit also reports a move by nothing when the list scrolls or grows under a pointer at rest, and stops when a key is pressed or the launcher is hidden.
- `src/list.ts` — a list longer than the window that shows it: which row is selected, how far it is scrolled, and which rows are drawn. The sizes of the list are written here, and the page hands them to the CSS. Pure, no React and nothing about apps.
- `src/uncaught.ts` — hands Rust the errors and rejections nothing on the page handled, and what the content security policy blocked, for the record. `main.tsx` starts it before the first render.
- `src/backend.ts` — what the page asks of Rust (`search_items`, `run_item`, `hide_launcher`, `resize_launcher`, `record_page_error`) and hears from it (`launcher-hidden`, `launcher-shown`, `items-changed`). The names of the commands and the events are written here and nowhere else in the page.
- `checks/` — the Swift package that checks the built app on a Mac by starting it and driving it as a person would (see "Tests"). `Sources/HakoDriver/` is how the checks drive the app and the desktop: keys, the pointer, what assistive technology reads of the launcher, the windows on the screen, the record, the test apps, a recording of the screen, pictures of it read as sRGB and contrast, System Settings (light or dark, and the icon style), what the Mac looks like for the checks of the glass (light or dark, the desktop picture, less transparency, more contrast) and putting it back, and what is kept when a check fails. `Tests/HakoChecks/` holds the checks, one suite for each part of the app.

The window (size, no decorations, and the material behind the page: Liquid Glass, or the HUD where macOS has no Liquid Glass, with the radius of its corners) is declared in `src-tauri/tauri.conf.json`. Tauri puts the material there before `setup` runs. So is what goes in the app besides the code: the licenses, in `Contents/Resources/licenses`. So is the content security policy of the page, which allows only what the page loads: its own script and style, the icons (`icon:`) and its calls to Rust (`ipc:`). Something new the page loads needs its own allowance there, or it is blocked, and once the page runs, the record says so. The policy applies to the built app: `bun run tauri dev` loads the page from Vite, without it. `src-tauri/Info.plist` is merged into the bundle: it hides the Dock icon, and declares Japanese and English, without which macOS gives Hako the English names of apps.

Development happens on Linux, so the Rust code has to compile there: APIs that exist on macOS alone go behind `#[cfg(target_os = "macos")]`, and crates that build only for Apple targets (objc2 and its frameworks) go under `[target.'cfg(target_os = "macos")'.dependencies]`. Linux builds are for `cargo check` and `cargo test`, not for use.

The Swift package in `checks/` is the exception: it uses what only macOS has (ScreenCaptureKit, assistive technology, the events of the keyboard and the mouse) and compiles on macOS alone. Swift is not installed on Linux, so it is formatted, built and run in CI (see "CI").

## The record

Hako keeps a record of what it did and what failed in `~/Library/Logs/me.koki.hako/hako.log`, through the official log plugin (`tauri-plugin-log`), set up in `logging.rs` alone. The rest of the code writes to it with the `log` macros: `log::error!` for a failure, `log::info!` for an event worth knowing about later (starting, the hotkeys, the material behind the launcher, a rebuild of the list, opening an app). Printing to standard output or error is denied by clippy (`[lints.clippy]` in `Cargo.toml`), as nothing keeps it; a build script that has to print allows it there alone.

- A file is set aside at 1 MB and four are kept, so the record stays under about 5 MB and the oldest lines go first. Nothing is removed by age. When the file cannot be kept, the record goes to standard error alone and Hako starts all the same.
- Panics are recorded. A failure before `setup` runs, while Tauri makes the window and the plugins, is not: the record starts in `setup`.
- The start says the commit Hako was built from, which CI passes in `HAKO_COMMIT` (the head of a pull request). A build made elsewhere says `local`.
- The record keeps what Hako tried to do and what happened: paths of apps, counts, times, the text of errors. It never keeps what the user typed or the content they work with (the clipboard, tasks, what is said to an agent), and Hako's own errors do not put that content in their text. A message from the page is put on one line and cut. The keys of items are recorded, so a key never holds that content (see `items.rs`). The lines of dependencies are theirs: when a dependency is added, look at what it records at Info and above.

## What Hako remembers

Hako keeps what it learns on this Mac in one SQLite database, `~/Library/Application Support/me.koki.hako/hako.db`, opened in `store.rs` alone. SQLite is built into the app (rusqlite's `bundled`), so every macOS gets the same one. Each part of Hako that remembers something has its own tables; the migrations that make and change them are one list in `store.rs`, applied when Hako starts. A migration that has shipped is never edited: a change is a new one at the end. Settings are not kept there.

- What is in it now: the openings of items from the launcher (`item_uses`: the id of the item and the time), deleted after a year.
- A file that is not a database, or is damaged, is set aside as `hako.db.broken` and a new one is made. A file made by a newer Hako, or one that cannot be opened for another reason, is left as it is, and Hako remembers what it learns until it quits. Either way the record says why.
- It never holds what the user typed. The ids of items are kept, so a key never holds the content the user works with (see `items.rs`).
- The cask removes it with `zap`.

## Stack

- **Desktop**: Tauri v2 (Rust backend, system webview). macOS only.
- **Frontend**: React 19 + TypeScript 7 + Vite 8
- **Package manager**: Bun (not npm / pnpm / yarn). Tool versions managed by `mise`.
- **Lint / format**: oxlint + react-doctor + oxfmt for the frontend, clippy + rustfmt for Rust, ghasec (with ShellCheck for the `run:` steps) for the GitHub Actions workflows
- **Licenses of the libraries**: cargo-about for the crates, Vite for the packages in the page

## Commands

| Command             | What it does                                                            |
| ------------------- | ----------------------------------------------------------------------- |
| `mise bootstrap`    | Install the tools, the git hooks and the dependencies (first time only) |
| `bun run dev`       | Vite dev server on port 1420 (frontend only)                            |
| `bun run build`     | `tsc && vite build` (typecheck + bundle)                                |
| `bun run typecheck` | `tsc` (typecheck only)                                                  |
| `bun run tauri`     | Tauri CLI passthrough (e.g. `bun run tauri dev`, `bun run tauri build`) |
| `bun run licenses`  | Write the licenses of the libraries to `src-tauri/target/licenses`      |
| `bun run lint`      | `oxlint --deny-warnings` (warnings fail)                                |
| `bun run doctor`    | `react-doctor --no-telemetry` (React checks, warnings fail)             |
| `bun run fmt`       | `oxfmt` (format)                                                        |
| `bun run fmt:check` | `oxfmt --check` (check formatting)                                      |
| `bun run test`      | `vitest run` once                                                       |

`bun run doctor` also looks up each direct dependency, by name and version, at `firewall-api.socket.dev`, and passes when it cannot reach it. In CI and in an agent's session, react-doctor prints an "Agent guidance" block. It is the tool's own text, and where it differs from this file (it suggests `npx react-doctor@latest`), this file wins.

`bun run tauri build` runs `bun run build`, builds the Rust code, then runs `bun run licenses`, and puts what that wrote in the app. Nothing else needs the licenses: `bun run tauri dev`, `cargo test` and clippy work without them. `bun run licenses` takes the licenses of the packages in the page from `dist/`, so on its own it comes after `bun run build`.

The Rust commands run in `src-tauri/`:

| Command                                     | What it does                                                                                    |
| ------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| `cargo test`                                | Run the tests. Works without `dist/`: only `bun run tauri build` embeds it, and builds it first |
| `cargo fmt`                                 | rustfmt (format). `cargo fmt --check` checks formatting                                         |
| `cargo clippy --all-targets -- -D warnings` | clippy on the code and its tests (warnings fail)                                                |

clippy sees only the code of the platform it checks for, so on Linux the command above misses what is behind `#[cfg(target_os = "macos")]`. This one checks that code from Linux:

```sh
CC_aarch64_apple_darwin=clang LIBSQLITE3_SYS_USE_PKG_CONFIG=1 cargo clippy --target aarch64-apple-darwin --all-targets -- -D warnings
```

It needs the target (`rustup target add aarch64-apple-darwin`, once for each version of Rust) and `clang`: a dependency compiles Objective-C, and without the variable it calls `cc`, which on Linux does not take Apple's flags. `LIBSQLITE3_SYS_USE_PKG_CONFIG=1` has libsqlite3-sys leave out the SQLite it builds into the app, whose C needs the headers of macOS, which Linux does not have: the Rust it checks is the same, and a check links nothing. It only checks. Tests for macOS cannot run on Linux, and CI runs them.

The Swift checks in `checks/` build and run on a Mac alone, from the root of the repository:

| Command                                                                                                 | What it does                                                      |
| ------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| `swift build --package-path checks --build-tests`                                                       | Build the checks                                                  |
| `swift format lint --strict --recursive checks/Sources checks/Tests checks/Package.swift`               | Check their formatting (`swift format format --in-place` formats) |
| `CI=true HAKO_APP=<path to Hako.app> swift test --package-path checks --no-parallel --skip IconStyle`   | Run them on a built app. They take the keyboard and the screen    |
| `CI=true HAKO_APP=<path to Hako.app> swift test --package-path checks --no-parallel --filter IconStyle` | Then the checks of the icon style, which change System Settings   |

## Dependencies

Only versions published at least 7 days ago are installed.

- **npm**: `bunfig.toml` enforces it (`minimumReleaseAge`), and versions are pinned exactly.
- **Tools** (`mise.toml`): nothing enforces it, and versions are pinned exactly. Each tool is installed from the builds its project publishes, never built from source: a crate comes from its GitHub releases through mise's `github:` backend, not `cargo:`, which builds it. CI installs every tool in each job that sets them up, and the cache of the tools is made again each time `mise.toml` changes, so a tool built from source slows every job after each change.
- **Cargo**: nothing enforces it. Direct dependencies are pinned with `=` in `src-tauri/Cargo.toml`. After a change to `Cargo.lock`, check the publish date of every changed crate and pin back the ones that are too new with `cargo update -p <crate> --precise <version>`.
- **Xcode**: the Swift checks in `checks/` are built with the Xcode that `DEVELOPER_DIR` names in `.github/workflows/_verify.yml`, pinned there because macos-latest moves to new versions of Xcode on its own. The package has no dependencies.

The licenses in the app are written from `Cargo.lock` and from what Vite bundles, each time the app is built, so a dependency that is added, updated or removed needs nothing done by hand. Two things stop the build. One is a crate under a license that `accepted` in `src-tauri/licenses/about.toml` does not list: read the license, and add it to the list if Hako can be given to people under it. The other is a crate that comes with the text of its license where cargo-about does not find it, which it would replace with the text the license is published with, leaving out the crate's copyright notice: say where the text is, under `clarify` in `about.toml`. A crate that comes with no text gets the published one, and the page says so. The list of crates is wider than what is in the app: cargo-about also lists the crates that procedural macros are made of, which only run while Hako is built.

The version of the app lives in `package.json` only. `src-tauri/tauri.conf.json` reads it from there, and release-please writes it (see Releases).

## Git hooks

lefthook (`lefthook.yml`). pre-commit runs a check only when a staged file matches its `glob`:

- `bun run lint` and `bun run fmt:check`, on the staged files they cover.
- `bun run doctor --staged`, when a JavaScript, TypeScript or HTML file is staged.
- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`, on the whole of `src-tauri/`, when a Rust file is staged (clippy also when a `.toml` or `.lock` file in `src-tauri/` is, which takes in `licenses/about.toml`).
- The clippy for macOS (see the Rust commands), on the same files as clippy, when the commit is made on Linux. On a Mac, clippy is that check already.
- `ghasec` on the staged workflows and `action.yml` files. Its online rules ask the GitHub API, so the hook runs the others and CI runs them all.
- `betterleaks git --pre-commit --staged`, always.

pre-push runs `betterleaks git`.

## Tests

Vitest + Testing Library in jsdom. Spec files are `*.spec.ts` / `*.spec.tsx`, colocated next to the source they cover.

Rust unit tests sit at the bottom of the module they cover, and what the tests of the apps share is in `apps/testing.rs`. A test that asks macOS something is compiled for macOS alone (`#[cfg(all(test, target_os = "macos"))]`), so it runs in CI and not on Linux. What only a real Mac can show (the hotkey, focus, the window appearing, the Japanese names of apps, their icons on the screen, opening them, the list scrolling, clicks, which open apps and leave the keyboard in the input, the apps opened from Hako coming first, also after it starts again, the record, what the first frames of the launcher shown again have in them, icons following the icon style and light or dark, how the launcher reads on its glass, light and dark, over a white and a black desktop, with less transparency and with more contrast, the corners and the shadow of the window as it shows and changes size, what the content security policy blocks) is checked in CI by the Swift tests in `checks/`, written with Swift Testing and run by `.github/scripts/check-app.sh`, which shares them among the jobs that run at the same time: each sorts the tests `swift test list` gives, takes every n-th, and fails when it takes none or runs another number than it took. The tests of `IconStyle` change System Settings, then put it back in the Default icon style and in light or dark as it was, so each job runs those it took apart, after its others. Whether and how the row under the pointer is lit is not: it is checked by hand. Nor is the launcher on macOS 27, whose runners leave the page out of pictures of the screen, or on macOS 15 and earlier, where it keeps the HUD. What the Homebrew cask does (installing, upgrading and uninstalling Hako, and what it removes) is checked by `.github/scripts/check-cask.sh`.

Each of those tests starts Hako afresh from the app in `HAKO_APP`, with an empty record and nothing remembered (a test of what Hako remembers starts it a second time keeping it), and stops it at the end, so a test does not depend on the ones before it. After each test, the record must have nothing pasted into the launcher and nothing the content security policy blocked, must say that the launcher shows Liquid Glass (the HUD before macOS 26), and must have no failure of the material. A test that changes what the Mac looks like keeps what it looked like in a file first; every test puts it back at its start and its end, so a test that was stopped leaves the Mac as it was. The runners start light, on a black desktop, with less transparency, which makes the glass opaque: the tests of the glass turn it off, apart from those of less transparency and more contrast. A wait gives up after 30 seconds, and at once when Hako has stopped. A test that fails says what it waited for and what it saw last, and leaves a picture of the screen, the windows on it, the record and what Hako wrote to standard error, which CI keeps as the `check-evidence-<n>` artifact of the job that ran it. The tests drive the whole desktop, so they run outside CI only when `CI` is `true`: on a Mac in use they would take its keyboard and its screen. They fail rather than skip without it. `ReopenVerdictTests` is the exception: it checks the verdict on a recording of the launcher shown again, on frames it makes up, and asks nothing of the screen. That verdict cuts the frames by the times the check took (the launcher seen hidden, Option+Space pressed) and takes a picture while the launcher is hidden, because the recording sends a frame only when the screen changes.

## CI

The workflows in `.github/workflows/` are of two kinds, kept apart by file. A workflow that an event starts never calls another one that an event starts. The file of a workflow that only other workflows call (`workflow_call` and nothing else) has a name that starts with `_`. What two workflows share goes in such a workflow, or in a composite action (like `.github/actions/setup`) when it is steps rather than jobs.

- `ci.yml` (CI) runs on pull requests and on pushes to `main`, and only calls `_verify.yml`.
- `release.yml` (Release) runs on pushes to `main` and makes the releases (see Releases).
- `_verify.yml` (Verify) holds the checks of every build, below. Its jobs show as `verify / <job>` in the run that called it. It takes `notarize` (false unless given), and the secrets of the certificate and the key to notarize with: none is required, so that a run without them still lints and builds. `ci.yml` passes the certificate alone, and `release.yml` passes the key too and asks for the app to be notarized.

The jobs of `_verify.yml`:

- `lint` (Ubuntu): `ghasec --online`, which checks the workflows and the actions in the repository with the job's own read-only token, `bun run fmt:check`, `cargo fmt --check`, `bun run lint`, `bun run doctor`, `bun run typecheck`, `bun run test`.
- `build` (macOS, Apple silicon): `bun run tauri build --no-sign`, then uploads the unsigned dmg as `hako-unsigned`. It has no secrets.
- `test` (macOS): `swift format lint --strict` and `swift build -c release --build-tests` on the checks in `checks/`, so that a mistake there shows before there is an app to check, then `cargo clippy --all-targets -- -D warnings` and `cargo test`. It runs beside `build`, which nothing in it waits for. It has no secrets.
- `sign` (macOS): signs the app in that dmg, then the dmg, with the Developer ID Application certificate (`.github/scripts/sign.sh`), and uploads it as the `hako-macos-arm64` artifact. When it is asked to notarize (for a release) it also notarizes the app, then the dmg, and staples each ticket. The certificate comes from the secrets `APPLE_CERTIFICATE` (a `.p12` in base64) and `APPLE_CERTIFICATE_PASSWORD`, and the Team API key of App Store Connect it notarizes with from the secret `APPLE_API_KEY` (the `.p8`) and the variables `APPLE_API_KEY_ID` and `APPLE_API_ISSUER_ID`, all given to that one step. Only `release.yml` passes the key. The job sets up neither Bun nor Rust and only Apple's tools touch the key, so that no dependency of the build sees it: keep third-party code out of it. An expired certificate fails it. Without the secrets (a pull request from a fork or from Dependabot) it fails.
- `package` (macOS): `.github/scripts/check-signature.sh`, which checks that the app and the dmg are signed with the Developer ID of the team in the repository variable `APPLE_TEAM_ID` and that the app has the designated requirement every build has (when they were notarized, also that both carry their tickets and that Gatekeeper takes them as notarized), then `.github/scripts/check-bundle.sh`, which mounts the dmg and checks that the app hides its Dock icon, says it is in Japanese and has the licenses of its libraries, then `.github/scripts/check-cask.sh`, which puts the cask (`.github/scripts/cask.sh`) in a tap on the runner with that dmg and installs, starts, upgrades and uninstalls Hako with it. It has no secrets.
- `check` (macOS), three jobs at once beside `package`, shown as `check (1/3)` to `check (3/3)`: `.github/scripts/check-app.sh`, which mounts the dmg and runs its share of the Swift tests in `checks/` on the app (see Tests). They start the app, press its keys (Option+Space, Escape, typing, ctrl+n, ctrl+p, Enter), click and turn the wheel, to check that the launcher shows and hides, listing every app before anything is typed, that apps are found, shown with their icons and opened, by Enter and by a click on their row, that an app opened from Hako comes first, also after Hako starts again, that a long list scrolls and keeps the selected app in the window, that the pointer over a row leaves the selection where it is, that the launcher shown again has none of the text it was hidden with, recording the screen frame by frame, that the names, the typed text and the placeholder read at 4.5:1 on the glass, light and dark, over white and black, with less transparency and with more contrast, which also outlines the selected row, that the corners and the shadow follow the window, that an app that cannot be opened hides the launcher and gives the keyboard back, what the record keeps, and that the content security policy blocked nothing the page needs, and, apart from the others, that icons take the icon style chosen and are drawn for light or dark while Hako runs and when it starts in dark. One that fails leaves the others running. When a check fails, its job keeps what the screen and Hako looked like as the `check-evidence-<n>` artifact. They have no secrets.

`build` and `test` keep the crates Hako depends on, built, with `.github/actions/rust-cache` (Swatinem/rust-cache): Hako itself is built every time. Only runs on `main` save that cache, and pull requests read it. A new push to a pull request cancels the CI run of the last one; runs on `main` are never cancelled. The account runs at most five macOS jobs at once, and one run of CI takes up to five, so runs of several pull requests wait for each other.

The jobs of `release.yml`:

- `release-please` (Ubuntu): keeps the pull request of the next release up to date and, when it is merged, makes the tag and a draft release.
- `verify`, for a release alone: the jobs of `_verify.yml` above, on the commit released, with the app and the dmg notarized. On that commit CI builds the app as well, without notarizing it, so the build that goes in the release is the one in the Release run.
- `publish`, `brew-check` and `tap`, for a release alone: `publish` (Ubuntu) waits for `verify`, puts the dmg on the draft release and publishes it; `brew-check` (macOS) installs Hako from the release with the cask and checks that Gatekeeper takes it as notarized; `tap` (Ubuntu) writes that cask to `Casks/hako.rb` of koki-develop/homebrew-tap with a token of a GitHub App, whose client ID (`HOMEBREW_TAP_APP_CLIENT_ID`) and key (`HOMEBREW_TAP_APP_PRIVATE_KEY`) are in the `release` environment, which `main` alone can use. `tap` runs GitHub's own actions and `gh` alone: keep third-party code out of it.

The licenses are checked by `.github/scripts/check-licenses.sh`, against what cargo links into the app and what `package.json` depends on. It takes a folder, so it runs on Linux too, on what `bun run licenses` wrote: `.github/scripts/check-licenses.sh src-tauri/target/licenses aarch64-apple-darwin`.

clippy sees only the code of the platform it checks for. CI runs it on macOS, where the app is built. The pre-commit hook runs it for the platform the commit is made on. Commits are made on Linux, which covers the Linux side, and there the hook runs it for macOS too, so that a mistake in the macOS side shows before CI does.

CI signs every build, for pull requests and for `main`, with the Developer ID of one team. macOS remembers a permission given to an app by its designated requirement, and every build has the same one, so a permission carries over from one build to the next. A build made by hand on a Mac is ad-hoc signed (`bundle.macOS.signingIdentity` is `-`), and macOS sees it as another app. The certificate is valid for a year; `sign` warns 30 days before it expires. There is no auto update yet.

## Releases

release-please (`release-please-config.json`, `.release-please-manifest.json`) reads the Conventional Commits on `main` and keeps a pull request open with the next version in `package.json` and its entry in `CHANGELOG.md`. Merging that pull request is what makes a release: the Release workflow then makes the tag (`vX.Y.Z`) and a draft release, builds, checks and notarizes that commit, and publishes the release and updates the tap only once every check has passed. A run that fails before `publish` leaves the release a draft; one that fails after it (in `brew-check` or `tap`) has published the release but not touched the tap, and the fix goes out as the next version. `CHANGELOG.md` is release-please's, so oxfmt leaves it alone (`ignorePatterns` in `.oxfmtrc.json`).

The pull request of a release is opened with the token of the workflow, so no workflow runs on it; the push of its merge runs CI and Release. When a release fails for a reason outside the code (Apple, a key), fix that and re-run the failed jobs of the Release run alone: re-running all of them runs release-please again, which then sees the release made and releases nothing. The unsigned dmg is kept one day, so a day later re-run `verify / build` of the Release run instead, which runs the jobs after it again and not release-please. A Release run whose release-please made the release of another commit (as when the run of the merge was cancelled) fails at once; to release that commit, delete the draft release and its tag, put the label `autorelease: pending` back on the merged pull request of the release, and re-run all the jobs of the Release run of its merge commit. When it needs a change in the code, delete the draft release and its tag and release the change as the next version (a `Release-As: X.Y.Z` footer in its commit sets the version).
