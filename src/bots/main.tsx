import { start } from "../start";
import { Bots } from "./Bots";

import "./fonts.css";
import "./style.css";

start(<Bots />);

// Only to look: what WebKit says of each key.
const keys = document.createElement("p");
keys.style.cssText = "position:fixed;left:0;bottom:0;font-size:4px;width:280px;opacity:.3";
document.body.append(keys);
const all: string[] = [];
for (const type of ["keydown", "beforeinput", "compositionstart", "compositionend", "focusin"])
  document.addEventListener(
    type,
    (event) => {
      const e = event as KeyboardEvent & InputEvent;
      const what = [e.key, e.keyCode, e.isComposing, e.shiftKey, e.metaKey, e.inputType];
      const place = (event.target as Element).tagName;
      all.push(`${type}(${what.filter((one) => one !== undefined).join(" ")} ${place})`);
      keys.textContent = `KEYS ${all.slice(-14).join(" | ")}`;
    },
    true,
  );
