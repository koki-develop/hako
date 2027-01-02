import { start } from "../shared/page/start";
import { Screens } from "./Screens";

import "./style.css";

start(<Screens />);

const seen: string[] = [];
const note = (what: string) => {
  const top = document.querySelector(".search")?.getBoundingClientRect().top;
  const place = document.querySelector(".actions-place");
  seen.push(
    `${what}@${Math.round(performance.now())}:${top}/${document.getElementById("root")?.scrollTop}/${scrollY}/${innerHeight}/${place?.getBoundingClientRect().top}`,
  );
};
addEventListener("scroll", () => note("scroll"), true);
addEventListener("resize", () => note("resize"));
addEventListener("keydown", (event) => {
  if (event.key !== "k" || !event.metaKey) return;
  note("k");
  let frames = 0;
  const frame = () => {
    note("raf");
    if (++frames < 14) requestAnimationFrame(frame);
    else void import("./backend").then(({ announce }) => announce(seen.splice(0).join(" ")));
  };
  requestAnimationFrame(frame);
});
