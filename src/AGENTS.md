# The pages

Each window has a page: an HTML file at the root of the repository, an entry in `vite.config.ts`, a folder here with a `main.tsx` that starts it through `start.tsx`, the window in `src-tauri/tauri.conf.json` with the HTML file as its `url`, and a file in `src-tauri/capabilities/`. What the pages share is directly in `src/`.

## Rules

- How round a corner is comes from the names in `radius.css`, by what the part is for. Only the logo has its own (`--corner`).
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

## The words Hako shows

For the menu, the dialogs, the messages and the `Info.plist` files in `src-tauri/` too. These rules win over the apps named at the end, and over older text of Hako.

- Use the words engineers see in their apps: 作成, 変更, 削除, and not the softer 作る, 変える, 消す, which read as if written for children. What names an action ends on such a word: 「名前を変更」, 「スキルを再読み込み」.
- Verbs macOS itself uses in its menus stay verbs, such as 開く, 閉じる, 隠す, 取り消す, やり直す, 切り替える, 置き換える, 戻す, 書き出す, 読み込む and ゴミ箱に入れる. So does 押す, for buttons and keys.
- One thing has one word everywhere. Search `src/`, `src-tauri/src/` and `checks/` for the one Hako has.
- Someone who sees the screen for the first time can tell what it is about, and what a button will do. Add a sentence only where they could not without it, and a 「、」 only where the sentence needs it.
- Name a thing as its screen does. Where a field is not labelled CLAUDE.md, no message about it says so.
- Ask before an act only where it does harm that cannot be undone, and not where the answer is always the same: who typed a text and pressed 「保存」 is not asked 「上書きしますか？」.

| Not                        | But                              |
| -------------------------- | -------------------------------- |
| 選ぶ, 見る                 | 選択, 表示                       |
| 動いている, 止まる         | 実行中, 停止                     |
| 〜し直す                   | 再〜: 再起動, 再読み込み, 再追加 |
| 貼り付け                   | ペースト                         |
| 書き換え (of a file)       | 編集                             |
| クリア (of a conversation) | リセット                         |
| なしにする (a hotkey)      | 解除                             |
| 記憶 (of a Bot)            | メモリー                         |
| つながらない               | 接続できない                     |
| 更新 (of an app)           | アップデート                     |
| 拡張機能を追加, 削除       | インストール, アンインストール   |

- 権限 is what macOS grants Hako. 許可 is to allow: 「Hako を許可」, or a command a Bot asks to run.
- キャンセル closes a question, 取り消す takes back what was done.
- What failed: 「〜できませんでした」, 「エラーが発生しました」. What should be there and is not: 「〜が見つかりません」. A list with nothing in it: 「〜はありません」, and a search that finds nothing: 「見つかりません」.
- Before something is deleted: 「〜を削除しますか？」.

For another word, see how apps written in Japanese, not translated, say it: [CotEditor](https://raw.githubusercontent.com/coteditor/CotEditor/main/CotEditor/Localizables/Application/Localizable.xcstrings), [Misskey](https://raw.githubusercontent.com/misskey-dev/misskey/develop/locales/ja-JP.yml), [Clipy](https://raw.githubusercontent.com/Clipy/Clipy/develop/Clipy/Resources/Localizable.xcstrings).
