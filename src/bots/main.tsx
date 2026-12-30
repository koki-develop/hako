import { start } from "../shared/page/start";
import { Bots } from "./Bots";

import "./fonts.css";
import "./style.css";
import "./marks/marks.css";

start(<Bots />);

// For a trial alone: 1% of the processor, on top.
setInterval(() => {
  const from = performance.now();
  while (performance.now() - from < 10);
}, 1000);
