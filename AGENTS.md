# Hako — A personal launcher for macOS

Hako lives in the menu bar and has no Dock icon. Option+Space shows the launcher, a one-line search input on the display under the cursor; pressing it again, Escape, or giving the keyboard to anything else hides it. The input does nothing yet.

## Layout

The behaviour lives in Rust (`src-tauri/src/`); the webview only draws the input.

- `lib.rs` — wires the modules into the Tauri app.
- `launcher.rs` — the launcher window: show, hide, toggle, and the `hide_launcher` command.
- `placement.rs` — where the launcher goes on a display. Pure, no Tauri types.
- `hotkey.rs` — the global hotkeys. Every system-wide key is defined here.
- `tray.rs` — the menu bar icon and its menu.
- `menu.rs` — the application menu, which is what makes ⌘C / ⌘V work in the input.
- `autostart.rs` — starting at login. A start at login passes `--login`, and does not show the launcher.
- `src/App.tsx` — the input. It asks Rust to hide the launcher on Escape (`hide_launcher`) and empties itself when Rust says the launcher was shown (`launcher-shown`).

The window (size, glass, no decorations) is declared in `src-tauri/tauri.conf.json`. `src-tauri/Info.plist` is merged into the bundle and hides the Dock icon.

Development happens on Linux, so the Rust code has to compile there: APIs that exist on macOS alone go behind `#[cfg(target_os = "macos")]`. Linux builds are for `cargo check` and `cargo test`, not for use.

## Stack

- **Desktop**: Tauri v2 (Rust backend, system webview). macOS only.
- **Frontend**: React 19 + TypeScript 7 + Vite 8
- **Package manager**: Bun (not npm / pnpm / yarn). Tool versions managed by `mise`.
- **Lint / format**: oxlint + oxfmt

## Commands

| Command             | What it does                                                            |
| ------------------- | ----------------------------------------------------------------------- |
| `mise bootstrap`    | Install the tools, the git hooks and the dependencies (first time only) |
| `bun run dev`       | Vite dev server on port 1420 (frontend only)                            |
| `bun run build`     | `tsc && vite build` (typecheck + bundle)                                |
| `bun run typecheck` | `tsc` (typecheck only)                                                  |
| `bun run tauri`     | Tauri CLI passthrough (e.g. `bun run tauri dev`, `bun run tauri build`) |
| `bun run lint`      | `oxlint --deny-warnings` (warnings fail)                                |
| `bun run fmt`       | `oxfmt` (format)                                                        |
| `bun run fmt:check` | `oxfmt --check` (check formatting)                                      |
| `bun run test`      | `vitest run` once                                                       |

The Rust tests run with `cargo test` in `src-tauri/`. They need the frontend built first (`bun run build`), because the Tauri context embeds `dist/`.

## Dependencies

Only versions published at least 7 days ago are installed.

- **npm**: `bunfig.toml` enforces it (`minimumReleaseAge`), and versions are pinned exactly.
- **Cargo**: nothing enforces it. Direct dependencies are pinned with `=` in `src-tauri/Cargo.toml`. After a change to `Cargo.lock`, check the publish date of every changed crate and pin back the ones that are too new with `cargo update -p <crate> --precise <version>`.

The version of the app lives in `package.json` only. `src-tauri/tauri.conf.json` reads it from there.

## Git hooks

lefthook (`lefthook.yml`). pre-commit runs `bun run lint`, `bun run fmt:check` and `betterleaks git --pre-commit --staged`. pre-push runs `betterleaks git`.

## Tests

Vitest + Testing Library in jsdom. Spec files are `*.spec.ts` / `*.spec.tsx`, colocated next to the source they cover.

Rust unit tests sit at the bottom of the module they cover. What only a real Mac can show (the hotkey, focus, the window appearing) is checked in CI by `.github/scripts/check-app.sh`.

## CI

`.github/workflows/ci.yml` runs on pull requests and on pushes to `main`.

- `lint` (Ubuntu): `bun run fmt:check`, `bun run lint`, `bun run typecheck`, `bun run test`.
- `build` (macOS, Apple silicon): `bun run tauri build`, `cargo test`, then `.github/scripts/check-app.sh`, which mounts the dmg, starts the app and presses its keys (Option+Space, Escape) to check that the launcher shows and hides, then uploads the dmg as the `hako-macos-arm64` artifact.

The app is ad-hoc signed (`bundle.macOS.signingIdentity` is `-`). There is no Developer ID signing, notarization, release workflow or auto update.
