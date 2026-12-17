# Hako — A personal launcher for macOS

The app is a single window that shows a greeting. There are no Tauri commands or plugins.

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

## Dependencies

Only versions published at least 7 days ago are installed.

- **npm**: `bunfig.toml` enforces it (`minimumReleaseAge`), and versions are pinned exactly.
- **Cargo**: nothing enforces it. Direct dependencies are pinned with `=` in `src-tauri/Cargo.toml`. After a change to `Cargo.lock`, check the publish date of every changed crate and pin back the ones that are too new with `cargo update -p <crate> --precise <version>`.

The version of the app lives in `package.json` only. `src-tauri/tauri.conf.json` reads it from there.

## Git hooks

lefthook (`lefthook.yml`). pre-commit runs `bun run lint`, `bun run fmt:check` and `betterleaks git --pre-commit --staged`. pre-push runs `betterleaks git`.

## Tests

Vitest + Testing Library in jsdom. Spec files are `*.spec.ts` / `*.spec.tsx`, colocated next to the source they cover.

## CI

`.github/workflows/ci.yml` runs on pull requests and on pushes to `main`.

- `lint` (Ubuntu): `bun run fmt:check`, `bun run lint`, `bun run typecheck`, `bun run test`.
- `build` (macOS, Apple silicon): `bun run tauri build`, then mounts the dmg, launches the app and checks that it is still running after 10 seconds, then uploads the dmg as the `hako-macos-arm64` artifact.

The app is ad-hoc signed (`bundle.macOS.signingIdentity` is `-`). There is no Developer ID signing, notarization, release workflow or auto update.
