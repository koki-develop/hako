// The marks of the Bots: someone looks out of a box in each of them.

import type { ReactNode } from "react";

// A colour that is another one in the dark. Browsers do not agree on what of CSS an
// attribute takes, so it is a style.
const inDark = (light: string, dark: string) => ({ fill: `light-dark(${light}, ${dark})` });

// Each is drawn on 96 by 96 (`BotMark`), and has a name where the user chooses one. A Bot
// keeps the number of its own, so a new one goes at the end.
export const BOT_MARKS: readonly { name: string; shapes: ReactNode }[] = [
  // A cardboard box.
  {
    name: "段ボール箱",
    shapes: (
      <>
        <path d="M4 30 16 12h64l12 18z" fill="#b98549" />
        <path d="M4 30h88v54a6 6 0 0 1-6 6H10a6 6 0 0 1-6-6z" fill="#d3a063" />
        <path d="M40 12h16l2 32H38z" fill="#f0ddb4" />
        <rect x="17" y="48" width="62" height="28" rx="14" fill="#1e1a17" />
        <circle cx="33.5" cy="62" r="9.5" fill="#fffdf6" />
        <circle cx="37.56" cy="62.43" r="4.75" fill="#1e1a17" />
        <circle cx="62.5" cy="62" r="9.5" fill="#fffdf6" />
        <circle cx="66.56" cy="62.43" r="4.75" fill="#1e1a17" />
      </>
    ),
  },
  // A mailbox.
  {
    name: "郵便ポスト",
    shapes: (
      <>
        <path d="M12 27C12 12 27 3 48 3s36 9 36 24v4H12z" fill="#b02f24" />
        <rect x="18" y="26" width="60" height="60" fill="#d9432f" />
        <rect x="8" y="24" width="80" height="9" rx="4.5" fill="#b02f24" />
        <rect x="11" y="83" width="74" height="9" rx="4" style={inDark("#8e2118", "#b02f24")} />
        <rect x="23" y="38" width="50" height="23" rx="6" fill="#1e1a17" />
        <circle cx="36.5" cy="49.5" r="8" fill="#fffdf6" />
        <circle cx="36.5" cy="45.9" r="4" fill="#1e1a17" />
        <circle cx="59.5" cy="49.5" r="8" fill="#fffdf6" />
        <circle cx="59.5" cy="45.9" r="4" fill="#1e1a17" />
        <path d="M39 68h18M39 74h18M48 74v7" stroke="#f7e7cf" strokeWidth="3.6" />
      </>
    ),
  },
  // A treasure chest.
  {
    name: "宝箱",
    shapes: (
      <>
        <path d="M5 42V31C5 14 15 6 30 6h36c15 0 25 8 25 25v11z" fill="#7e4f8c" />
        <path
          d="M5 42V31C5 14 15 6 30 6h2c-9 4-13 12-13 25v11zM91 42V31C91 14 81 6 66 6h-2c9 4 13 12 13 25v11z"
          fill="#e2b13c"
        />
        <rect x="5" y="38" width="86" height="30" fill="#5c3767" />
        <rect x="12" y="38" width="72" height="30" fill="#1e1a17" />
        <path d="M5 64h86v20a6 6 0 0 1-6 6H11a6 6 0 0 1-6-6z" fill="#93619f" />
        <path d="M5 64h14v26h-8a6 6 0 0 1-6-6zM77 64h14v20a6 6 0 0 1-6 6h-8z" fill="#e2b13c" />
        <circle cx="34" cy="51" r="9" fill="#fffdf6" />
        <circle cx="30.36" cy="51.81" r="4.5" fill="#1e1a17" />
        <path d="M24 41h20v6.3h-20z" fill="#1e1a17" />
        <circle cx="62" cy="51" r="9" fill="#fffdf6" />
        <circle cx="58.35" cy="51.81" r="4.5" fill="#1e1a17" />
        <path d="M52 41h20v6.3h-20z" fill="#1e1a17" />
        <rect x="40" y="62" width="16" height="16" rx="4" fill="#f3cf6a" />
        <rect x="46" y="67" width="4" height="7" rx="2" fill="#5c3767" />
      </>
    ),
  },
  // A birdhouse.
  {
    name: "鳥の巣箱",
    shapes: (
      <>
        <path d="M48 14 80 40v47a4 4 0 0 1-4 4H20a4 4 0 0 1-4-4V40z" fill="#6fa3a0" />
        <path d="M48 3 95 41l-8 9L48 19 9 50l-8-9z" fill="#c4492f" />
        <rect x="23" y="33" width="50" height="42" rx="20" fill="#1e1a17" />
        <circle cx="36" cy="54" r="10.5" fill="#fffdf6" />
        <circle cx="32.69" cy="56.84" r="5.25" fill="#1e1a17" />
        <circle cx="60" cy="54" r="10.5" fill="#fffdf6" />
        <circle cx="56.69" cy="56.84" r="5.25" fill="#1e1a17" />
        <rect x="44" y="80" width="8" height="7" rx="3" fill="#3e6f6c" />
      </>
    ),
  },
  // A jar.
  {
    name: "壺",
    shapes: (
      <>
        <path
          d="M24 30C6 40 2 56 7 70c4 14 14 21 24 21h34c10 0 20-7 24-21 5-14 1-30-17-40z"
          style={inDark("#4c6a92", "#6385b0")}
        />
        <ellipse cx="48" cy="27" rx="33" ry="17" style={inDark("#37507a", "#4c6a92")} />
        <ellipse cx="48" cy="26" rx="27" ry="12" fill="#1e1a17" />
        <circle cx="35" cy="25" r="9.5" fill="#fffdf6" />
        <circle cx="61" cy="25" r="9.5" fill="#fffdf6" />
        <circle cx="38" cy="25" r="4.8" fill="#1e1a17" />
        <circle cx="64" cy="25" r="4.8" fill="#1e1a17" />
        <path
          d="M21 27c4 9 14 12 27 12s23-3 27-12l6 0c0 11-14 18-33 18S15 38 15 27z"
          style={inDark("#4c6a92", "#6385b0")}
        />
        <path d="M10 66c13 7 25-7 38 0s25 7 38 0" stroke="#e7e0cf" strokeWidth="6" />
      </>
    ),
  },
  // A tent.
  {
    name: "テント",
    shapes: (
      <>
        <path d="M48 6 95 84a4 4 0 0 1-3 6H4a4 4 0 0 1-3-6z" fill="#e8833a" />
        <path d="M48 6 95 84a4 4 0 0 1-3 6H70z" fill="#c9651f" />
        <path d="M48 20 84 90H12z" fill="#4a2412" />
        <circle cx="35.5" cy="71" r="10.5" fill="#fffdf6" />
        <circle cx="35.97" cy="67.22" r="5.25" fill="#2a160c" />
        <circle cx="60.5" cy="71" r="10.5" fill="#fffdf6" />
        <circle cx="60.97" cy="67.22" r="5.25" fill="#2a160c" />
        <path d="M48 8V4" stroke="#c9651f" strokeWidth="5" />
      </>
    ),
  },
  // A present.
  {
    name: "プレゼント",
    shapes: (
      <>
        <rect x="9" y="38" width="78" height="53" rx="5" fill="#c4707f" />
        <rect x="15" y="38" width="66" height="24" fill="#47202b" />
        <path d="M25 50c3 6 13 6 16 0" stroke="#fffdf6" strokeWidth="5.5" />
        <circle cx="63" cy="50" r="9" fill="#fffdf6" />
        <circle cx="64" cy="51" r="4.6" fill="#1e1a17" />
        <path d="M9 60h78v26a5 5 0 0 1-5 5H14a5 5 0 0 1-5-5z" fill="#e08e9a" />
        <rect x="42" y="60" width="12" height="31" fill="#d9483b" />
        <g transform="rotate(-6 10 40)">
          <rect x="3" y="24" width="90" height="17" rx="5" fill="#f2b6c0" />
          <rect x="42" y="24" width="12" height="17" fill="#d9483b" />
          <path
            d="M48 25C36 24 23 19 26 11s18-1 22 12c4-13 19-20 22-12s-10 13-22 14z"
            fill="#d9483b"
          />
        </g>
      </>
    ),
  },
  // A television.
  {
    name: "テレビ",
    shapes: (
      <>
        <rect x="3" y="16" width="90" height="64" rx="10" fill="#5c8f7b" />
        <rect x="11" y="24" width="58" height="48" rx="9" fill="#1e1a17" />
        <circle cx="26" cy="48" r="12.5" fill="#fffdf6" />
        <circle cx="54" cy="48" r="12.5" fill="#fffdf6" />
        <circle cx="28" cy="46" r="4" fill="#1e1a17" />
        <circle cx="56" cy="46" r="4" fill="#1e1a17" />
        <circle cx="81" cy="35" r="5.5" fill="#f0e2c0" />
        <circle cx="81" cy="51" r="5.5" fill="#f0e2c0" />
        <rect x="76" y="62" width="10" height="7" rx="2" fill="#e8833a" />
        <rect x="14" y="80" width="12" height="7" rx="2" fill="#3e6656" />
        <rect x="70" y="80" width="12" height="7" rx="2" fill="#3e6656" />
      </>
    ),
  },
  // A toolbox.
  {
    name: "工具箱",
    shapes: (
      <>
        <rect x="8" y="34" width="80" height="56" rx="5" fill="#64748a" />
        <rect x="14" y="34" width="68" height="28" fill="#252e39" />
        <circle cx="33" cy="50" r="9.5" fill="#fffdf6" />
        <circle cx="29.15" cy="50.85" r="4.75" fill="#252e39" />
        <circle cx="63" cy="50" r="9.5" fill="#fffdf6" />
        <circle cx="59.15" cy="50.85" r="4.75" fill="#252e39" />
        <path d="M8 60h80v25a6 6 0 0 1-6 6H14a6 6 0 0 1-6-6z" fill="#8796a5" />
        <rect x="41" y="56" width="14" height="15" rx="3" fill="#f0c24b" />
        <rect x="45.5" y="62" width="5" height="4" rx="1.5" fill="#64748a" />
        <g transform="rotate(5 88 36)">
          <rect x="4" y="22" width="88" height="15" rx="5" fill="#8796a5" />
          <path d="M34 21v-4a7 7 0 0 1 7-7h14a7 7 0 0 1 7 7v4" stroke="#64748a" strokeWidth="6.5" />
        </g>
      </>
    ),
  },
  // A crate.
  {
    name: "木箱",
    shapes: (
      <>
        <rect x="10" y="8" width="76" height="80" rx="2" fill="#3f2a12" />
        <rect x="4" y="6" width="88" height="19" rx="3" fill="#d9a860" />
        <rect x="4" y="70" width="88" height="19" rx="3" fill="#d9a860" />
        <circle cx="33" cy="47.5" r="11" fill="#fffdf6" />
        <circle cx="31.52" cy="51.95" r="5.5" fill="#1e1a17" />
        <circle cx="63" cy="47.5" r="11" fill="#fffdf6" />
        <circle cx="61.52" cy="51.95" r="5.5" fill="#1e1a17" />
        <rect x="10" y="5" width="11" height="86" rx="2" fill="#a8722f" />
        <rect x="75" y="5" width="11" height="86" rx="2" fill="#a8722f" />
      </>
    ),
  },
  // A pot.
  {
    name: "鍋",
    shapes: (
      <>
        <rect x="2" y="48" width="16" height="11" rx="5.5" fill="#c6921d" />
        <rect x="78" y="48" width="16" height="11" rx="5.5" fill="#c6921d" />
        <path d="M12 36h72v42a13 13 0 0 1-13 13H25a13 13 0 0 1-13-13z" fill="#c6921d" />
        <rect x="18" y="34" width="60" height="30" rx="3" fill="#3d2c08" />
        <circle cx="34" cy="49" r="9" fill="#fffdf6" />
        <circle cx="37.24" cy="46.16" r="4.5" fill="#1e1a17" />
        <circle cx="62" cy="49" r="9" fill="#fffdf6" />
        <circle cx="65.24" cy="46.16" r="4.5" fill="#1e1a17" />
        <path d="M12 60h72v18a13 13 0 0 1-13 13H25a13 13 0 0 1-13-13z" fill="#e9b93b" />
        <g transform="rotate(7 14 34)">
          <path d="M9 32C12 18 28 13 48 13s36 5 39 19z" fill="#e9b93b" />
          <rect x="6" y="28" width="84" height="8" rx="4" fill="#c6921d" />
          <circle cx="48" cy="10" r="6" fill="#c6921d" />
        </g>
      </>
    ),
  },
  // A carton of milk.
  {
    name: "牛乳パック",
    shapes: (
      <>
        <rect x="20" y="3" width="56" height="11" rx="2" fill="#9cc3dc" />
        <path d="M20 14h56l8 22H12z" fill="#3f78a8" />
        <path d="M48 14 66 36H30z" fill="#5e95c2" />
        <rect x="12" y="34" width="72" height="57" rx="3" style={inDark("#fbf4e3", "#f1e8d4")} />
        <path
          d="M12 74c12-7 24 6 36 0s24-6 36 0v14a3 3 0 0 1-3 3H15a3 3 0 0 1-3-3z"
          fill="#3f78a8"
        />
        <rect x="17" y="40" width="62" height="28" rx="14" fill="#1e1a17" />
        <circle cx="33.5" cy="54" r="10.5" fill="#fffdf6" />
        <circle cx="31.14" cy="56.36" r="5.25" fill="#1e1a17" />
        <circle cx="62.5" cy="54" r="10.5" fill="#fffdf6" />
        <circle cx="60.14" cy="56.36" r="5.25" fill="#1e1a17" />
        <path d="M51 42.5h23v11.03h-23z" fill="#1e1a17" />
      </>
    ),
  },
];
