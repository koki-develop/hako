# How the windows look and behave

Read this before you add or change what a window, a menu or a dialog shows. The words are in `AGENTS.md`, the values in `values.css` and `radius.css`, each named by its use, and the reasons in `DESIGN-REASONS.md`: read that before you change a rule or a value.

All of Hako has one look, its words and corners included, and these rules hold in every window. What may differ is how things act: Hako itself does what someone expects of an app of the Mac, and the window of the Bots is nearly an app of its own.

The menu of the menu bar and the dialogs macOS draws (`src-tauri/src/dialog.rs`) look as macOS has them: there, only what is asked and said counts.

## Leave out

- Take away noise, not what the user needs to know, in the plainest window too. One thing on a screen stands out, and the eye goes from it straight down.
- Say a thing once. In a row, a state that has a sign has no label beside it, and no word comes twice.
- Explain in one quiet line at most, and only what the name leaves out: what a setting does, the one fact a question is decided by. What a deletion takes along has a line each.
- The placeholder of a field to write freely in says what goes in it, in the place of a label.
- Give no advice, no warning about what the user chose on purpose, and no button to what is in sight.
- What differs in kind looks different. What is of one kind has one look, side and size.

## Shape and place

- Choose a corner by what the part is for, not by its size: `radius.css` has the names, and `radius.spec.ts` fails on a number. A corner that lies on a line or on the next part is not round. A control in a frame is less round than the frame.
- Nothing jumps when a state changes: a sign that comes and goes keeps its room, a field its width, and text its place. Only a line that says what failed may push down what is below.
- Names start at one place in every row.
- Cut a long text on one line with 「…」, but never what the user decides by: a command to allow, a question, keys.

## Colour and depth

- Every window is near white in light and near black in dark, and none is light in one part and dark in another. Choose each shade for light and for dark apart, and look at both.
- Text reads at 4.5:1, quiet text (`--quiet`) too, on glass over any desktop and on a selected row. Only what cannot be used now may be fainter: a button that cannot be pressed yet, a feature that lacks a permission or is off.
- The font is that of macOS, and for code `--mono`. Text to read or to choose from is `--text-body`. A button, a menu, a setting, code, a note of a line or two is `--text-control`. The name of a page, what a whole window asks, and the parts of a long answer are `--text-title`; what is asked over a page or in it is `--text-body`.
- Bold is 700: a heading, a name with rows of its own below it, the button that ends a group, what Return does. Options and settings are not. What is lost or allowed is never quiet.
- Red (`--danger`) is for the name or button of what deletes or forces, before anyone presses it, for what failed, and for the lines a change removed. A sentence is red as a whole or not at all. The × of a row stays grey. The logo has a red of its own. Colour never says a thing alone.
- At most one button of a group is filled and strong. The others are faint.
- Only what floats in a page has a shadow: `--shadow-menu`, `--shadow-dialog`, and `--shadow-rest` for the box to write in.
- With Increase Contrast (`prefers-contrast: more`), what stands out by a faint surface or line alone gets an edge, as in `settings/style.css`.

## Pointer and keys

- What can be pressed looks like it, and what cannot does not.
- Enter acts on the row that shows as selected at that moment. While something over a list has the keyboard, the selected row of the list is fainter, so that one selection stands out.
- Escape goes back one step. A screen with no other way back in sight has a button for it.
- A button that is seldom used may show only under the pointer. The keyboard and VoiceOver reach it all the same, and it shows then.
- What has the keyboard shows `--focus-ring`, but not a box that is the one place to type. While Japanese is being composed, Enter, Escape and the arrows belong to that.

## Lists and menus

- What can be set is there from the start: nobody adds a row first in order to set it.
- A row has what it is chosen by, and an icon only where the icons differ. In its menu, what deletes is last, below a line, with 「…」 when a question follows.
- A row without a menu that can be taken away has a × at its end (`CrossButton.tsx`, `CrossMark` in the Bots), not a bin. A pencil means editing in place.
- Write nothing the next feature makes untrue, such as a count or a list of features.

## Asking, waiting, failing

- Ask before an act only where it cannot be undone or weighs much, as uninstalling an app does, and not where the answer is always the same: who typed a text and pressed 「保存」 is not asked 「上書きしますか？」. So one hotkey or one clip goes without a question, and a Bot or all the clips do not.
- What cannot be undone has no button chosen at first, so that an Enter too many does nothing: `src/Question.tsx`, not `dialog.rs`, where Enter accepts.
- Say what goes: which, how many, how large, in the names macOS or Hako shows for it. Leave out what stays. When something else than 「削除」 was pressed, say first what is so, then ask.
- Of two buttons side by side, キャンセル is on the left and faint, the act on the right.
- A button that cannot be pressed yet is there and faint. So is a feature that lacks a permission or is not turned on, and pressing it leads to where the user does that.
- What is over within a second or less shows no sign of waiting (`src/launcher/extension/useSlow.ts`). When it can go on for long, a spinner alone looks stuck: after about three seconds, say beside it what is being done (`src/bots/Working.tsx`).
- What failed says so in one line where it happened, with the button to try again by it, and the cause when the user can act on it. Do not only refuse: offer the way on, as 「置き換える」 does for a hotkey in use.
- Say that something worked only where the result is out of sight: with a ✓ in what was pressed, or, once the window is gone, in a notice that takes neither keys nor clicks.
- An empty list says so in one quiet line in its place, and not how to fill it.
- Add no step to what is done often.
- Movement is short and tells something. With Reduce Motion it is left out, and a spinner turns slowly.

## Hako itself, without the Bots

- The pointer stays an arrow over buttons and rows, and is a hand over links alone. Whether a button changes its shade under it goes by those beside it.
- In the list of the launcher the row under the pointer is lit more faintly than the selected one, and not selected. What can be done with a row is in ⌘K.
- In the settings, a feature with something to set has a page of its own, and 「一般」 is for Hako itself and what several features share. A long list is in the order of the names.

## The window of the Bots

- The pointer is a hand over all that can be pressed, and that changes its shade under it. What cannot be pressed now does neither.
- What can be done with a row is in its right click.
- Escape, with nothing open, stops the Bot at work.
- Choosing what to fill in only fills it in: it sends nothing. A message that was sent shows a sign of waiting at once, and after a while how long it has been.
- Do not line up the stock controls of macOS: where the window has no part for something, draw one for it. Space and surfaces set groups apart, and lines are few.

## A new screen

Look at how good apps solve it, and have someone who knows nothing of the task look at your picture. Then show the owner a picture of a new screen or mark, light and dark, and wait for the OK before you build it. What is small inside a screen is yours to decide.
