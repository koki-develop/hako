import type { ExtensionRow } from "../backend";

// A row of an extension, whose parts are cut at its end: the subtitle first, and the title last.
export function Row({ row: { title, subtitle, detail } }: { row: ExtensionRow }) {
  return (
    <>
      <span className="hit-name">{title}</span>
      {/* Drawn as nothing, and read as the space between two of them. */}{" "}
      {subtitle && <span className="hit-place">{subtitle}</span>}{" "}
      {detail && <span className="hit-detail">{detail}</span>}
    </>
  );
}
