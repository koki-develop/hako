// Puts the text on the clipboard and says whether it did. Called as the user clicks.
//
// `navigator.clipboard` is there only for pages of a secure origin, and WebKit does not
// take the one of the pages of Tauri for that.
export function copy(text: string): boolean {
  let put = false;
  const onCopy = (event: ClipboardEvent) => {
    event.preventDefault();
    event.stopImmediatePropagation();
    event.clipboardData?.setData("text/plain", text);
    put = event.clipboardData !== null;
  };
  document.addEventListener("copy", onCopy, true);
  try {
    return document.execCommand("copy") && put;
  } finally {
    document.removeEventListener("copy", onCopy, true);
  }
}
