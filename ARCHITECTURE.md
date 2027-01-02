# Architecture

Where new code goes, and what may use what. Read it before you add a module or have one use another.

## The folders of `src-tauri/src/`

`main.rs` and `lib.rs` put Hako together and may use everything. Beside them are only `testing.rs`, `layers.rs` and the lists of the modules in each folder. Every other module is in one of four folders, and uses only its own folder and those below it:

| Folder      | What is in it                                                                                                                   |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `app/`      | What knows which features there are: the menu, the settings, updates, quitting, the welcome, the commands of Hako               |
| `features/` | One module for each feature. Without it, every other feature still works                                                        |
| `base/`     | What features stand on: the launcher, its items, the windows, the hotkeys, the permissions, the AI switch. It calls no feature  |
| `support/`  | Tools that know nothing of the launcher or of what a window shows: the store, search, panels, the keyboard, what macOS is asked |

- A feature does not use another feature. What two of them need goes in `base/` or `support/`.
- Modules in `base/` may use each other.
- There are no more folders between these and the modules.

To choose a folder, ask what stops working without the module. If other features do, it is `base/`, or `support/` when it knows nothing of the launcher or of what a window shows.

`src-tauri/src/layers.rs` checks, in `cargo test`, that nothing uses a folder above its own and no feature another. Only a module for tests inside a file may.

### When something below has to reach something above

It does not call it. The one above registers, in `lib.rs`, and the one below calls what registered:

- `items::Source`: what the launcher lists, and what running it does
- `ai::Feature`: what works in Claude Code
- `copying::Follower`: what hears of what Hako puts on the clipboard itself, and knows when a copy was read and which are for Hako alone
- `icons::serve`: where the icon of an item comes from
- `permissions::Told`: what goes by the permissions, each time that they were read
- `hotkey::Action`: what a hotkey does. All but the one of the launcher are in `app/hotkeys.rs`
- `hotkey::OfItems`: the items of the launcher that the user can give a hotkey
- `hotkey::AlsoForTheLauncher`: the window of the first start, which waits for the hotkey of the launcher
- `launcher::Part`: a feature with a screen in the launcher
- `launcher::Over`: what shows over the launcher, which is the clipboard history

Give a new trait only the methods that a caller has today.

## The pages (`src/`)

A folder for each window, and `shared/` for what more than one of them uses:

- A window uses its own folder and `shared/`, and no other window. The screens of the launcher are in its folder, and so are the parts of the window of the Bots in that of theirs: `sidebar/`, `conversation/`, `composer/` (the box to write in), `asking/` (what waits for an answer), `making/` (a new Bot, and what one is) and `marks/`. These may use each other, and what most of them use is directly in `bots/`.
- `shared/` uses no window.
- The clipboard history over the launcher (`launcher/over/`) is a window of its own, but shows a screen of the launcher, so it is in the launcher's folder. So is the card with the translation of a selection in `translation/`.
- What one window alone uses stays in its folder until a second one needs it.

`bun run lint` checks the first two (`no-restricted-imports` in `.oxlintrc.json`), with a rule for each depth of folders. The specs directly in `src/` go over several windows.

## Where a new feature goes

1. Its code in `features/<name>`.
2. Registered in `lib.rs`. A thing Hako does from the launcher is an entry in `app/commands.rs`, and one with a global hotkey in `app/hotkeys.rs` too. A setting or a permission of its own goes where the others are.
3. Its page in a folder of its own in `src/` of the root, or in `src/launcher/<name>/` when it is a screen of the launcher. Such a screen is named in `Screen` (`base/launcher/turns.rs`) too, and is a `launcher::Part` when it has something to get ready or to let go of.
4. When it needs something that is inside another feature, move that to `base/` or `support/` first, in a pull request of its own.

## Decided against

- **More crates.** Hako Bots is a program of its own and has one (`runner/`). Nothing else is shared with another program.
- **Layers inside a feature** (domain, use case, repository). A feature is split when a file holds several jobs, as `bots/talks/` is.
- **An event bus.** Who hears of what is to be found by following the code from `lib.rs`.
