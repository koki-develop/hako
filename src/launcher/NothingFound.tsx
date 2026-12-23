import { LIST_SIZES } from "./sizes";

// Says that nothing is found, in the place of the list and as tall as a list of one
// row. The status around it is always in the page, as assistive technology tells of
// what comes into one that is there already:
// https://www.w3.org/WAI/WCAG22/Techniques/aria/ARIA22
export function NothingFound({ shown }: { shown: boolean }) {
  return (
    <div role="status">
      {shown && (
        <p className="nothing-found" style={LIST_SIZES}>
          見つかりません
        </p>
      )}
    </div>
  );
}
