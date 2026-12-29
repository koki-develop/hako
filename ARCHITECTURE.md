# Architecture

Where new Rust code goes, and what may use what. Read it before you add a module or have one use another.

## The folders of `src-tauri/src/`

`main.rs` and `lib.rs` put Hako together and may use everything. Beside them are only `testing.rs` and `layers.rs`. Every other module is in one of four folders, and uses only its own folder and those below it:

| Folder      | What is in it                                                                                                                  |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `app/`      | What knows which features there are: the menu, the settings, updates, quitting, the welcome, the commands of Hako              |
| `features/` | One module for each feature. Without it, every other feature still works                                                       |
| `base/`     | What features stand on: the launcher, its items, the windows, the hotkeys, the permissions, the AI switch. It calls no feature |
| `support/`  | Small parts that know nothing of Hako's windows: the store, search, calculation, the keyboard, what macOS is asked             |

- A feature does not use another feature. What two of them need goes in `base/` or `support/`.
- Modules in `base/` may use each other.
- There are no more folders between these and the modules.

To choose a folder, ask what stops working without the module. If other features do, it is `base/`, or `support/` when it knows nothing of the launcher or a window.

`src/layers.rs` checks, in `cargo test`, that nothing uses a folder above its own and no feature another. What broke that before the rules were there is listed in it (`TO_MEND`). The list only gets shorter.

### When something below has to reach something above

It does not call it. The one above registers, in `lib.rs`, and the one below calls all that registered:

- `items::Source`: what the launcher lists, and what running it does
- `ai::Feature`: what works in Claude Code
- The hotkeys, the screens of the launcher and who hears of a permission are to follow. Until then they are in the list.

Give a new trait only the methods that a caller has today.

## Where a new feature goes

1. In `features/<name>`. What can be decided without a window goes in a module of its own without Tauri types, with unit tests, as `placement.rs`, `search.rs` and `updates/status.rs` do.
2. Registered in `lib.rs`. A thing Hako does from the launcher is an entry in `app/commands.rs`. A setting or a permission of its own goes where the others are.
3. Its page in a folder of its own in `src/` of the root, or in `src/launcher/<name>/` when it is a screen of the launcher.
4. When it needs something that is inside another feature, move that to `base/` first, in a pull request of its own.

## Decided against

- **More crates.** Hako Bots is a program of its own and has one (`runner/`). Nothing else is shared with another program.
- **Layers inside a feature** (domain, use case, repository). A feature is split when a file holds several jobs, as `bots/talks/` is.
- **An event bus.** Who hears of what is to be found by following the code from `lib.rs`.
