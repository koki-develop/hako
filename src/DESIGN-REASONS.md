# Why the design is as it is

`DESIGN.md` has the rules and `values.css` the values. This is what they are meant to do, for whoever changes one, or has to decide something that neither names. Contrast is worked out from the colours.

## How a choice is made

1. **What is each part for?** Name the use before the look: read, choose from, press, look up, warn. A part whose use you cannot name is left out.
2. **Which one comes first?** One thing on a screen stands out: what the user came for, or what happens next. It stands out because the rest steps back, not because more is added to it.
3. **Is it of a kind that is there already?** Then it looks the same, to the pixel. What looks a little different reads as a mistake, or has the user look for a meaning that is not there.
4. **Is it of another kind?** Then it looks clearly different. Take the first of these that is enough: its place and the room around it, its shade, its weight, a surface or an edge, and only then a size. Sizes are last as each new one has to be told from all the others.
5. **Can you say why?** Every value has a use and a reason in a line. When there is none, take the value that is there.

Others go by the same: Raycast has the name of the main action white and the next one grey, at one size, and [made its search field larger](https://www.raycast.com/blog/a-fresh-look-and-feel) to set it apart from the results. [Linear](https://linear.app/now/behind-the-latest-design-refresh) holds that not every part should weigh the same, and dims what only leads to the work. [Things](https://culturedcode.com/things/features/) keeps the fields of a to-do out of sight until they are needed.

## Red

- **It means one thing: stop and read.** So deleting and failing share it, and their shape tells them apart: a name or a button, and a sentence.
- **There is one, with two values in dark.** Text has to be light on a dark page, and a button dark under white text: no single red has 4.5:1 for both.
- **A deletion the user chose is red too.** Apple advises against that in an alert. Here the button that loses something is to be told from キャンセル before either is read. What prevents a slip is not the red. Where nothing can be undone, no button is chosen at first. What goes to the Trash can be put back, so there Enter goes ahead, but not one pressed as the question comes up (`useSeen.ts`).
- **Where the button changes under the pointer, it gets darker**, as white text could not be read on a lighter red.

- **The red of the logo is another one, and stays with it.** The one part beside the logo that has it is the line of the step the user is at in the first start: it is the red box that goes into the H there, so the two are read as one, and nothing on that screen fails or deletes.

## The dot of what is not seen yet

- It is blue. It was as dark as text, and so was lost among it and looked like the mark of a chosen answer, which is a dark round as well. What is new is another thing than what is chosen, so it looks like another thing.
- Not red: an answer that came is no failure. [Mail](https://support.apple.com/en-gb/guide/mail/mlhlp1010) on the Mac has a blue dot for the same.
- The ring of the keyboard is the same blue. A dot and a line around something are told apart by their shape, and a second blue would only be one more to tell apart.

## The ring of the keyboard

- It is blue, as a red line looks like an error and a dark one like the picture that is chosen. As a line, blue has no other meaning in Hako; as a dot it is what is not seen yet. It has 3.9:1 or more on each plain surface, where [WCAG](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) asks for 3:1.
- Two pixels of room around a button show that the ring is no edge of it, on a black button and on a blue switch alike. A field and a row that reach an edge have it inside, where it is not cut off.
- A box that is the one place to type has none: the caret says it.

## Shadow

- A shadow says how near a thing is, and there are three relations: always there with the page passing below, opened by the part that was pressed, and over the whole window. More steps would tell of an order that is not there. [Atlassian](https://atlassian.design/foundations/elevation) ties each step to a kind of surface as well.
- Groups in a page are told apart by room or a surface, not by a shadow: nothing in them is nearer than the rest.
- In dark a shadow hardly shows, so what floats is also lighter than the page, and each has a line where it ends.
- How strong they are was chosen from pictures of three strengths. Weaker, a menu over the white box to write in was only its line. Stronger, it darkened the text beside it.
