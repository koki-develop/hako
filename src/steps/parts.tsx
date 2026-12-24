// What the steps are written with: buttons of System Settings as they look
// there, though smaller, so that nobody presses them here.

import type { ReactNode } from "react";

export function Press({ alarming = false, children }: { alarming?: boolean; children: ReactNode }) {
  return <span className={alarming ? "press alarming" : "press"}>{children}</span>;
}

const signs = {
  plus: { name: "＋", stroke: "M8 3v10M3 8h10" },
  minus: { name: "−", stroke: "M3 8h10" },
  open: { name: "開閉ボタン", stroke: "M6 3l5 5-5 5" },
};

export function Sign({ of }: { of: keyof typeof signs }) {
  const { name, stroke } = signs[of];
  return (
    <svg className="press sign" viewBox="0 0 22 22" role="img" aria-label={name}>
      <path d={stroke} transform="translate(5.7 5.7) scale(0.66)" />
    </svg>
  );
}

// A switch that is on.
export function Switch() {
  return (
    <svg className="switch" viewBox="0 0 30 18" role="img" aria-label="スイッチ">
      <rect width="30" height="18" rx="9" />
      <rect className="knob" x="11" y="2" width="17" height="14" rx="7" />
    </svg>
  );
}

// What macOS 27.3 warns of, in its words and its order: each has an OK of its own,
// and the button that allows Hako can be pressed once all of them are.
const warnings = [
  "すべてのデータの読み取り、変更、削除、および書き出し",
  "非表示の写真と最近削除した写真を表示",
  "履歴を確認し、あなた本人としてウェブサイトで閲覧",
  "この Mac、アプリ、および設定を制御",
  "すべての読み取りと監視",
];

export function Warnings() {
  return (
    <ul>
      {warnings.map((warning) => (
        <li key={warning}>
          {warning}
          <Press alarming>OK</Press>
        </li>
      ))}
    </ul>
  );
}

// Hako as System Settings lists it.
export function Hako() {
  return (
    <>
      <svg className="hako" viewBox="112 112 800 800" aria-hidden="true">
        <path d="M236.3 265.8a29.5 29.5 0 0 1 29.5-29.5h59.1a29.5 29.5 0 0 1 29.6 29.5v216.7a68.9 68.9 0 0 0 68.9 68.9h177.2a68.9 68.9 0 0 0 68.9-68.9V265.8a29.5 29.5 0 0 1 29.6-29.5h59.1a29.5 29.5 0 0 1 29.5 29.5v492.4a29.5 29.5 0 0 1-29.5 29.5h-59.1a29.5 29.5 0 0 1-29.6-29.5v-69a29.5 29.5 0 0 0-29.5-29.5H384a29.5 29.5 0 0 0-29.5 29.5v69a29.5 29.5 0 0 1-29.6 29.5h-59.1a29.5 29.5 0 0 1-29.5-29.5Z" />
        <rect className="square" x="393.8" y="275.7" width="236.4" height="236.4" rx="29.5" />
      </svg>
      Hako
    </>
  );
}
