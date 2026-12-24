import type { ExtensionRow } from "../backend";

// A row of an extension. What is beside the title is cut first.
export function Row({ row: { title, subtitle, detail } }: { row: ExtensionRow }) {
  return (
    <>
      <span className="hit-name">{title}</span>
      {subtitle && (
        <>
          {/* Drawn as nothing, and read as the space between the two. */}{" "}
          <span className="hit-place">{subtitle}</span>
        </>
      )}
      {detail && (
        <>
          {/* Drawn as nothing, and read as the space between the two. */}{" "}
          <span className="hit-detail">{detail}</span>
        </>
      )}
    </>
  );
}
