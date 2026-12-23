// Leaves the right click to the text fields of the page, whose menu cuts, copies
// and pastes. Anywhere else WebKit would open a menu of its own, whose Reload
// starts the page over and throws away what was typed. Returns a function that
// stops.
export function ignoreRightClicks(): () => void {
  // Whether the last press outside a text field was a ctrl+click, the other right
  // click of macOS. With no menu to open, it goes on to end in a click, and that
  // click has ctrl only if it is still held when the button goes up.
  let ctrlPressed = false;

  const onPress = (event: MouseEvent) => {
    ctrlPressed = event.ctrlKey && !inTextField(event);
  };
  const onMenu = (event: MouseEvent) => {
    if (!inTextField(event)) event.preventDefault();
  };
  const onClick = (event: MouseEvent) => {
    if (!ctrlPressed) return;
    // A key clicks a button with no press before, so a press counts for one click.
    ctrlPressed = false;
    event.preventDefault();
    event.stopPropagation();
  };
  // Ahead of what the page itself does on a click.
  document.addEventListener("mousedown", onPress, true);
  document.addEventListener("contextmenu", onMenu, true);
  document.addEventListener("click", onClick, true);
  return () => {
    document.removeEventListener("mousedown", onPress, true);
    document.removeEventListener("contextmenu", onMenu, true);
    document.removeEventListener("click", onClick, true);
  };
}

function inTextField(event: MouseEvent): boolean {
  return event.target instanceof HTMLInputElement;
}
