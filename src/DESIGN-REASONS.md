# Why the design is as it is

`DESIGN.md` has the rules and `values.css` the values. This is what they are meant to do, for whoever changes one, or has to decide something that neither names. Contrast is worked out from the colours, most of it by `contrast.spec.ts`.

## How a choice is made

1. **What is each part for?** Name the use before the look: read, choose from, press, look up, warn. A part whose use you cannot name is left out.
2. **Which one comes first?** One thing on a screen stands out: what the user came for, or what happens next. It stands out because the rest steps back, not because more is added to it.
3. **Is it of a kind that is there already?** Then it looks the same, to the pixel. What looks a little different reads as a mistake, or has the user look for a meaning that is not there.
4. **Is it of another kind?** Then it looks clearly different. Take the first of these that is enough: its place and the room around it, its shade, its weight, a surface or an edge, and only then a size. Sizes are last as each new one has to be told from all the others.
5. **Can you say why?** Every value has a use and a reason in a line. When there is none, take the value that is there.

The parts there are, and what each is for. Take one of these before you make another:

| To                                                   | Take                                                                                                                                                  |
| ---------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| end a group of parts with the act it is for          | the strong button (`--strong`), one to a group                                                                                                        |
| do anything else                                     | a grey button (`--fill`)                                                                                                                              |
| go back, close, copy, add                            | an icon, with a surface only under the pointer                                                                                                        |
| take away a row, or what a field holds               | the round × of `CrossButton.tsx`; in the Bots `CrossMark`                                                                                             |
| find something in a long list                        | `SearchField.tsx`, at the end of the line of its heading                                                                                              |
| write, press a key or choose a value                 | a field: `--field-edge` and the shade of the page                                                                                                     |
| turn on or off                                       | a switch, strong when on, which acts at once                                                                                                          |
| choose one or some of a few that are all shown       | the marks of `bots/asking/Choices.tsx`                                                                                                                |
| choose one of many in what is asked                  | the menu of macOS, with the edge of a field (`bots/asking/Form.tsx`)                                                                                  |
| choose what a text is in                             | its name and a ∨ above that text or below it (`translation/Target.tsx`), with a surface only under the pointer: an edge would be seen before the text |
| choose one of many by how it looks                   | the grid of `launcher/emoji/`, with the name of the one that is selected in words below                                                               |
| show which row or thing is chosen                    | `--chosen` in a list, a ✓ in a menu, a dark line around a picture                                                                                     |
| show what is decided on: a command, a plan, a URL    | a grey surface with a faint line, below the question (`bots/asking/Asking.tsx`)                                                                       |
| ask before something is lost                         | `Question.tsx`                                                                                                                                        |
| say what failed                                      | one line in `--danger` where it happened; in a conversation `bots/conversation/Trouble.tsx`, above the box to write in `bots/composer/Held.tsx`       |
| say in a conversation what is no failure             | the quiet line of a step (`bots/conversation/Line.tsx`), which opens what it is about                                                                 |
| say what went between two Bots, or was told a worker | the same line with a picture of the other Bot (`bots/conversation/MessageLine.tsx`), which opens the message                                          |
| say that something began at its time                 | the same line with a clock (`bots/conversation/ScheduleLine.tsx`), which opens what is to be done                                                     |
| warn of what may deceive the user                    | `AlertMark` and a line in `--danger`, below the question (`bots/asking/OfServer.tsx`)                                                                 |
| say that a list is empty                             | one quiet line in its place                                                                                                                           |
| let something float                                  | `--shadow-menu`, `--shadow-dialog`, `--shadow-rest`                                                                                                   |
| go back to where a page goes on by itself            | the round ↓ above the box to write in (`bots/conversation/ToEnd.tsx`)                                                                                 |
| say what is not seen yet                             | the blue dot (`--unread`)                                                                                                                             |
| say that something goes on once the user answers     | the filled speech bubble with a ? (`AskMark` in `bots/marks/marks.tsx`)                                                                               |

Not decided, as nothing has needed it: a form or a field of several lines in the settings, and a dialog that is filled in. Whoever needs one shows it to the owner first, and adds it here.

The tests hold what can be held. `values.spec.ts` fails on a size, a weight, a colour, a ring or a shadow that has no name, and on a surface that changes under the pointer and not when pressed. `contrast.spec.ts` fails when text or an edge gets too faint on one of the surfaces it lists, so a new surface goes in there. Room and measures are not checked, as most are of one part alone. Whether the right part was taken nobody checks but you and the review.

Others go by the same: Raycast has the name of the main action white and the next one grey, at one size, and [made its search field larger](https://www.raycast.com/blog/a-fresh-look-and-feel) to set it apart from the results. [Linear](https://linear.app/now/behind-the-latest-design-refresh) holds that not every part should weigh the same, and dims what only leads to the work. [Things](https://culturedcode.com/things/features/) keeps the fields of a to-do out of sight until they are needed.

## Text

- **13px is the smallest for Japanese.** By [measurements of AIST](https://www.aist.go.jp/pdf/aist_j/synthesiology/vol06_01/vol06_01_p34_p44.pdf), a kanji of 11 to 15 strokes needs about 8.4pt at 50cm with good eyes. On a MacBook Air 13px is 7.3pt and 15px is 8.4pt. So 13px is a little short, and is kept to familiar words and short notes, while what is read is 15px. macOS uses 13pt, but its tables say nothing of Japanese.
- **There is no 12px or 14px.** They are 8% away from 13px, which looks like a mistake and not like another use.
- **Bold is 700, and there is no other weight but 400.** On a Mac (macOS 26, 13px) Japanese at 500 and at 600 is the same, with only 15% more ink than at 400, and a heading of the settings could not be told from the rows below it. At 700 it has 34% more. Latin letters have 29% more at 600 and 39% at 700, so at 700 the two scripts are also about as strong as each other. Look at a weight on a Mac: the fonts of Linux show another one.
- **Bold is for few things on a screen.** When the options of a question are as bold as the question, nothing comes first. So a question is bold and what it offers is not, and of two buttons only the one that ends it is.
- **Long text has 1.8.** [JLReq](https://www.w3.org/TR/jlreq/) asks for 1.5 on short lines, and for about 2 on lines over 35 characters. The Bots have 45 to a line. At 1.8 the room between paragraphs is twice that between lines; at 1.9 the paragraphs come less apart. It was chosen from pictures of 1.7, 1.8 and 1.9, not measured with readers.
- **A page has its name at 18px.** At 15px it was bold like the heading of a group on it, and near it in size.
- **In a long answer the two highest headings are 18px, with 24px above them, and the others 15px**, so that its parts are seen before it is read. In a plan they stay at 15px: larger, they would come before the question whether to go ahead.

## Shade

- Dark is what can be opened or is decided by, and quiet what only goes with it, such as a line under one of several options. In the list of the Bots a worker, which opens, is dark, and the last words of a Bot are quiet. The note under a question is dark: it says what is lost.
- Under the list of the launcher only what Return does is dark and bold, as it happens next. The name of the selected emoji there is dark too: it is what Return pastes.
- A link in a sentence has an underline, as bold there would look like a heading.

## Black, white and blue

- **There is as little colour as there can be, so that what has some says something.** Before, there were four blues, two greens and three families of grey, each chosen for its own window. Which blue was a matter of place, not of meaning.
- **The black is near that of the H in the logo.** What is strong is so by its depth, and not by a colour: the button that ends a group, a switch that is on.
- **Blue is the user's turn.** It is on what was not seen yet, on what waits for an answer and on what has the keyboard. Who sees blue has something to look at or to do. On a link, a switch or a chosen row it would say so where there is nothing, and hide it where there is.
- **The greys have hardly a hue**, that of the H. The pictures of the Bots have many colours, and are seen first on a ground that has none. [Radix](https://www.radix-ui.com/colors/docs/palette-composition/composing-a-palette) says of such a grey that it goes with any hue. Not chosen: the warm grey the Bots had to be told from the other windows. The pictures in its list do that, and a paper colour turns brown in dark.
- **Four surfaces are enough**: what is read, what goes around it, what is in front, and what opens over all. In dark the nearer one is lighter, and what goes around a conversation is lighter than it, as the owner chose from pictures. A conversation is not white in light, so that the white box to write in stands out on it. The settings and the first start have no such box, and are as white as one: there the rows are what is a shade darker. A dark one is not black, as a shadow would be lost there.
- **Quiet text is one shade, and a share of the ink where that is too faint**: on a chosen row, in a menu, over the sidebar of the settings.
- **Right on the glass of the launcher the shares are of black and white.** The desktop shows through, and with shares of the ink the row that is chosen and the small text came below what reads. What is written there in full is ink, as elsewhere, and so are the shares in what lies over it, as the actions. The notice alone has black and white text, as its glass lets the most through.
- **A knob that is off is grey in dark.** White, it was as light as a switch that is on.
- **A ✓ is no green**: its shape says it. Green is left for the lines a change added, as in every diff.
- **Pictures keep their colours**: the switch of System Settings in the steps is the blue of macOS, as the user looks for that one.

## Red

- **It means one thing: stop and read.** So deleting and failing share it, and their shape tells them apart: a name or a button, and a sentence.
- **What only cannot be shown is no failure.** An answer in a form that Hako does not know has a grey line where it came, also when the rest of the answer is there and nothing went wrong. Red would have the user stop for it.
- **There is one, with two values in dark.** Text has to be light on a dark page, and a button dark under white text: no single red has 4.5:1 for both.
- **A deletion the user chose is red too.** Apple advises against that in an alert. Here the button that loses something is to be told from キャンセル before either is read. What prevents a slip is not the red. Where nothing can be undone, no button is chosen at first. What goes to the Trash can be put back, so there Enter goes ahead, but not one pressed as the question comes up (`useSeen.ts`).
- **A warning is red only where the user could be deceived**: an address with letters that look like those of another site (`bots/asking/OfServer.tsx`). Yellow would be a colour for this alone. It may also be a Japanese name and all right, so it says 「可能性」, nothing is blocked, and only the button that opens it is no longer the strong one.
- **Where the button changes under the pointer, it gets darker**, as white text could not be read on a lighter red.
- **The red of the logo is another one, and stays with it.** The one part beside the logo that has it is the line of the step the user is at in the first start: it is the red box that goes into the H there, so the two are read as one, and nothing on that screen fails or deletes.

## The dot of what is not seen yet

- It is blue. It was as dark as text, and so was lost among it and looked like the mark of a chosen answer, which is a dark round as well. What is new is another thing than what is chosen, so it looks like another thing.
- Not red: an answer that came is no failure. [Mail](https://support.apple.com/en-gb/guide/mail/mlhlp1010) on the Mac has a blue dot for the same.
- The ring of the keyboard is the same blue. A dot and a line around something are told apart by their shape, and a second blue would only be one more to tell apart.
- What a Bot says when another one asked, and not the user, brings neither the dot in the list nor a notice: the one that asked tells the user what comes of it, and there would be two for one thing. When it needs the user, for a permission or as it broke off, it says so as ever.

## What Bots say to each other, and to their workers

- Only what the user said is in a bubble, their answers to a question included. What the Bot wrote was in one too, with its picture, and read as if the user had said it.
- It is a line that opens, as a step is. The user wants what comes of it, and seldom how the Bot put it. The answers can be read with it closed, as what the worker is for stands above the conversation, and a Bot tells the user what another one replied.
- What comes unasked has more room above it than a step, 24px, as it starts something new. With less, it reads as part of the answer before it. What the Bot sends, and a reply it gets, goes on with what it is at, and has the room of a step.
- The picture is that of the list, so that the Bot is known before its name is read. It is 20px, as the line is 23px high.
- The line of what a Bot sent says that it was sent, and nothing shows that the Bot waits for a reply, in its row in the list neither. It had a spinner and the time there, and the user has no use for that: a message is often only to let the other one know, and what comes of it is said when it comes.
- The Bot that was asked has a line for its reply as well. Without it, the short answer after that reads as if it were for the user.
- That no reply comes is told to the Bot alone. It was a line of its own, and looked as if something had gone wrong where no reply was to come. What the Bot does about it has the 24px above it, as with nothing in between it reads as part of the answer before it.

## What a Bot does at set times

- That it began is a line, as with what another Bot asks: the user did not write it now, and wants what comes of it. A clock stands in the place of the face.
- The line has the day and the time, as it can be read days later, and nothing else in a conversation says when it was. When it began five minutes late or more, as the Mac slept, the time that it was for stands behind it. Before that, the two would only look like a mistake.
- What the Bot did with a schedule has its times behind it: they are what the user checks, and what the Bot can have got wrong.
- The one that is asked about has the times and all that is to be done in the frame, also what stays as it was. A change of the time alone would not say what runs then.
- They are listed with what the Bot is, above its memos: both are what it does without being told again, and a schedule does more. All of what is to be done opens below, as with a memo.
- A switch stops one, as it is on or off and nothing else, and what is off is pale: the user looks for what runs. Deleting is in the menu alone, and asks nothing first, as the Bot makes it again when told to. Not chosen: a button in each row for it, which would stand beside the switch all the time.
- They are made and changed by telling the Bot, so there is no button for that here.

## The bubble of what waits for an answer

- A worker, or a Bot, that asks something does nothing more until the user answers. So the bubble stays until then, while the dot goes once the user looked. The two never show on one row: the bubble comes first, and the last words of a Bot stay dark for what is new.
- It has the blue of the dot, as both are there for the user. It is told from it by its shape and size, and is the only sign in the list that is filled and large, so that it is seen first. Yellow, as other apps have it, turned brown in light where it had 3:1.
- A ? fits a permission, a question and a plan alike. An ! would say that something failed, and a clock that waiting is enough.
- It is on the row of the one that asks, or on that of its Bot while the workers are folded. All signs are in one column at the right, so there is one place to look. The question itself is in the conversation of the Bot, where it is answered. Not chosen: its text in the list as well, which was cut off before it said what is to be allowed.

## The button to the end of a conversation

- It is round, as nothing in the box below it is: it floats on what is read, and is no part of what is written. It has the surface and the shadow of that box, as both are always in front with the conversation passing below.
- An arrow with a shaft goes somewhere. The ∨ without one opens a menu in Hako.
- It is in the middle, away from the button that sends, so that one is not pressed for the other. A line as wide as the conversation has about two letters behind it there, and a small move shows them.
- It comes once half of what shows of the conversation is out of sight below. With less, the last lines are still there and the user only looks back a little. It is a share and not a number of pixels, as a low window loses the end sooner. Once there it stays until the end, so that it does not come and go as the user reads around the half.
- What is said meanwhile brings it however little the user went up, with the blue dot: that is out of sight in any case. An answer, a question, a failure and a worker that is done count. What a Bot does on the way does not, as there are dozens of it to one answer, and so there is no number either.
- It goes the last window of the way in sight and the rest at once: a long conversation passing by is a blur, and with no move at all the user does not see that it went down.

## The ring of the keyboard

- It is blue, as a red line looks like an error and a dark one like the picture that is chosen. As a line, blue has no other meaning in Hako; as a dot or a bubble it is what is there for the user. It has 4:1 or more on each plain surface, and 3.5:1 on a chosen row, where [WCAG](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) asks for 3:1.
- Two pixels of room around a button show that the ring is no edge of it, on a black button and on a grey one alike. A field and a row that reach an edge have it inside, where it is not cut off.
- A box that is the one place to type has none: the caret says it.

## Buttons

- Apple [asks for a pressed state](https://developer.apple.com/design/human-interface-guidelines/buttons) in a button of one's own: one without it seems not to react. The button answers the press before the act is over.
- Every button changes under the pointer. Where only some do, the others look as if they could not be pressed. A line that folds open, as a step of a Bot, is text first: only its text gets darker.
- The one that ends a group is at the bottom right, where the eye is after reading. It is at the left in two places where the text it belongs to goes on above it at the left and nothing is at the right: under what failed in a conversation, and in the first start.
- The grey shades are shares of the colour of the text and not greys, so that a step is as large on every surface, light or dark. Under the pointer something without a surface gets 6%, which is not to be taken for the chosen row at 11%.
- The strong button gets lighter in light, as nothing is darker than black. The red one gets darker, as white could not be read on a lighter red.
- One height for each place: 24px in a row of settings, 28px for an icon or in the line of a heading (32px in the box to write in, beside the button that sends), 32px for all else and for the rows of a menu. The keys under the launcher are a hint first and a button second, and as high as their line. A place that seems to need another height usually has the wrong kind of part.
- A button that cannot be pressed yet is grey with fainter text, the strong and the red one too, for both colours ask to be pressed. It stays where it will be, as wide.
- A second button has the grey surface, not an outline: an outline is for what holds a value.

## Edges

There are two kinds, and which it is decides the shade.

- **It says where to write, press or choose** (`--field-edge`, 57%): the search and the values in the settings, the search of the notes of a Bot, a hotkey, 「自由に入力」, the fields and menus of what a Bot asks, an empty mark. Without the edge nobody could tell where the part is, so it is 3:1 or more, as [WCAG 1.4.11](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) asks of what is needed to find a control, and as [Primer](https://primer.style/foundations/color/accessibility) asks of the border of every input. All that hold a value have it, not only the empty ones, or one kind of field would have two looks. A hotkey that is not set holds none: 「なし」 is plain in a list of hundreds of apps, where the few that are set are what someone looks for, and the edge comes with the pointer. One that cannot be pressed, as of an app that is gone, has none either.
- **It only parts things** (9 to 24%): around a frame, code, a plan, between rows. The page can be used without it, and a darker one would draw the eye from what is in it.

The edge against what is around it and what is in it, the lower of the two:

| On                                   | Light | Dark |
| ------------------------------------ | ----- | ---- |
| the page of the settings, the search | 4.21  | 5.57 |
| a row of settings                    | 3.93  | 4.98 |
| a row of settings that is chosen     | 3.15  | 3.62 |
| what a Bot asks, the search there    | 4.13  | 5.23 |

Not chosen: 18%, which looked calmer and is 1.5:1, 30%, at most 2.5:1, and 52%, which is 2.7:1 in the chosen row.

The box to write to a Bot in, the form of a Bot, the search of the launcher and that of its actions have no such edge. Each is a surface of its own that is there for nothing but writing, has words in it that say so, and has the keyboard when it opens. The model and the effort below the box are buttons that open a menu, with ∨ to say it.

## What a Bot asks

- What the user decides on, a command, a plan or a URL, lies on one grey surface below the question. It is what was handed over, and the answers are of Hako. A plan had a line above it alone, and looked like more of the question.
- What an MCP server asks says so in a line above the question. The server wrote the question, not the Bot, and what is filled in goes to it.
- The question and what it is about are 8px or less apart, and the answers further away: what belongs together is nearer.

## The question before something is lost

- The settings and the window of the Bots ask it over the page, in one way (`question.css`), so that the place to press and what the red button means are learnt once. The launcher has no page to ask over: there it is asked in the place of the list of actions, or on a screen of its own as for uninstalling, where the keys are.
- What is asked and the note under it are one thing, 4px apart. The answer is another, 24px away.
- The text starts at the left and the answers are at the bottom right, as when an app is uninstalled, an extension is installed or a Bot asks: the eye goes down from the question to the act, which is the last thing it meets. Not chosen: all of it centred, with two buttons of half the width. They are easier to hit, but only this question would then be answered in another place. An Enter or a click too many is not kept away by the place, but by no button being chosen at first.
- 380px with 24px inside holds 25 letters of 13px in a line, which is the longest note there is.
- A button is 32px high, as those that answer for uninstalling and installing are, and 80px wide at least: 「削除」 alone would be too small to hit.
- The page behind is darker, as it cannot be used until this is answered.

## Room

- What belongs together is nearer than what does not, and the step is large enough to see: 4px within one thing (a heading and its note), 8px between parts of one group (two buttons), 12px to the next group, 24px to another matter. A step from 10 to 12 says nothing. Older parts have other steps too; a new one has these.
- Text in a frame lines up with the text above and below it. Where a row has a surface of its own, the surface goes out to the side and the text stays in line.

## What differs on purpose

- The pointer stays an arrow over all of the launcher, which is used in turn with other apps of the Mac and is nearly all rows. Every other window goes by the next section.
- The selected row of the launcher, and the selected window when switching, are stronger than what is chosen elsewhere, as the desktop shows through.

## The pointer

- A click feels heavier under the hand than under the arrow. So what is pressed to have something done has the hand: a button, a switch, a link, and the button or field that opens a menu. The rows, pressed all day and mostly to look at something, have the arrow: a Bot or a worker in the list, a line that folds open, a category of the settings, and the rows of a menu and of options.
- The kind of the part decides, and not what a press does: 「キャンセル」 does nothing, and the pointer would change on the way from it to 「作成」.
- Where the look leaves it open, what is beside it decides, so that the pointer does not change back and forth. In the settings the fields for a hotkey and for one of many have the hand of the switches above and below them, while in the list of the apps the hotkey is a part of the row. In the row of a permission all of it presses the switch, and so has the hand. The sign that shows the workers of a Bot is a part of its row too.
- A picture and a file in a conversation have the hand, each a thing by itself with a surface. Over the large picture it is the arrow again, as all of the window closes it.
- [Apple](https://developer.apple.com/design/human-interface-guidelines/pointing-devices) has the hand over links alone. [Radix](https://www.radix-ui.com/themes/docs/theme/cursors) starts from the arrow too, but lets an app choose for buttons, switches and the rows of menus apart, as is done here.

## Movement

- It shows where something came from and what became of it: a menu opens from the place that was pressed, and a line that folds open pushes the ones below it down. What tells nothing of that kind stays as it is.
- Nobody waits for it. What something is changes at once, and only its look catches up, so the next key or click counts as if nothing moved. What still goes out of sight cannot be pressed, and VoiceOver passes over it.
- What comes takes 200 ms and what goes 120 ms, as nobody needs that any more. The curve is `cubic-bezier(0.25, 1, 0.5, 1)`: 70% of the way is over in 50 ms, so that it is there as soon as the eye is, and the rest is slow enough to be seen. A menu gets larger by 8px at most, a step between two parts of one group, so that what is read stays in its place.
- Nothing goes past its end and comes back, and a button does not sink when it is pressed. Both draw the eye each time, and what is seen a hundred times a day gets tiring. A button changes its shade at once under the pointer and when pressed, and only goes back by degrees.
- At once, as it is done many times a day, mostly with keys: the launcher that shows, what is selected, switching windows, another screen, category or conversation, and an entry or an attachment that ⌫ takes out, as a letter goes.
- A long text, of more than 10,000 letters, opens and closes at once in a conversation. It pushes the rest away by many windows, which no eye follows, and to draw it by degrees holds up the page. Elsewhere only its frame is seen going.
- Only what happens moves. What a window has as it opens, what was said before and what gets there late are just there.
- What pushes others down is as high as it will be from the start, and they lie over it, so its text is laid out once. In the long pages, a conversation and the list of the Bots, all else is in its last place from the start too, and only what is in sight goes there from where it was, so a long conversation moves as smoothly as a short one.
- Some have a pace of their own. The sign of the first start takes 420 ms, as it goes a long way. An answer comes letter by letter (`conversation/useComing.ts`), and the way to the end of a conversation is as far as it is (`conversation/useFollowing.ts`). The mark on the box to write in falls faster and faster as it goes down behind it.

## The marks of the Bots that move

- The eyes alone move at rest, and stay where they are. What goes from one place to another draws the eye from the text, and a small change in place does so far less.
- They blink about as often as people do at rest. With long pauses between, each blink was a surprise.
- A Bot that nothing was said to yet stands on the box to write in, large, and looks at where the text begins. That shows where to write without a word, and its name is in the list and in the box already. It only blinks there, along with its mark in the list, as the two are one Bot. Once something is said it goes down behind the box: what comes next is in the conversation.
- In the list the whole mark moves only when an answer is over that nobody has seen, so that it tells something, and one after another, so that it is seen whose answer it was.

## Shadow

- A shadow says how near a thing is, and there are three relations: always there with the page passing below, opened by the part that was pressed, and over the whole window. More steps would tell of an order that is not there. [Atlassian](https://atlassian.design/foundations/elevation) ties each step to a kind of surface as well.
- Groups in a page are told apart by room or a surface, not by a shadow: nothing in them is nearer than the rest.
- In dark a shadow hardly shows, so what floats is also lighter than the page, and each has a line where it ends.
- How strong they are was chosen from pictures of three strengths. Weaker, a menu over the white box to write in was only its line. Stronger, it darkened the text beside it.
