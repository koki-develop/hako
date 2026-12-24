# The pages

Each window has a page: an HTML file at the root of the repository, an entry in `vite.config.ts`, a folder here with a `main.tsx` that starts it through `start.tsx`, the window in `src-tauri/tauri.conf.json` with the HTML file as its `url`, and a file in `src-tauri/capabilities/`. What the pages share is directly in `src/`.

## Rules

- What a page asks of Rust and hears from it is in its `backend.ts`, or in `src/backend.ts` when other pages ask it too, and the names of commands and events are written nowhere else.
- Tauri gives an event sent to one window to every page that listens for it without a `target`. A page does not listen for the names of another window's events.
- What can be worked out without React goes in a file of its own, as `launcher/list.ts` and `launcher/results.ts` do.
- VoiceOver says nothing of a live region (`role="status"`, `aria-live`) in the launcher. What it is to say by itself goes through `launcher/useAnnounce.ts`.
- The voice of VoiceOver passes over signs such as ⌘. What shows keys says them in words too, through `HotkeyText.tsx`, `ShortcutKey.tsx` or `Spoken.tsx`.
- The content security policy of the built app blocks what it does not name: a new kind of picture, font, style or address needs its own allowance in `src-tauri/tauri.conf.json`. Neither jsdom nor `bun run tauri dev` shows a mistake, only the checks in CI do.
- The launcher is shown with what it drew last. So it empties itself as it is hidden, and when it is shown only if text reached the input meanwhile.
- The launcher's window has more than one screen (`launcher/Screens.tsx`), and Rust says which is on. A new one says it has turned like the others do (`launcher_turned`), and leaves nothing of the user's in the page once the window hides.
- The clipboard history over the launcher is a window of its own, and its page is in `launcher/over/`: it shows the screen the launcher's window has for the history (`launcher/clipboard/`), and asks Rust for it through `launcher/backend.ts` too.
- A page tells Rust once it has what to show, and Rust shows the window once the page has drawn that out of sight: WebKit says when for an ordinary window (`window_ready`), the notice of a copy (`toast_ready`) and the clipboard history over the launcher (`over_opened`), and the page itself for the launcher (`launcher_ready`, `launcher_drawn`) and the switcher (`switcher_ready`, `switcher_drawn`).

Specs sit beside what they cover (`*.spec.ts`, `*.spec.tsx`), with Testing Library in jsdom. jsdom lays nothing out: what depends on layout, focus between apps or the screen is checked in `checks/`.
