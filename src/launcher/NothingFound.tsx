import { LIST_SIZES } from "./sizes";
import { useAnnounce } from "./useAnnounce";

// Says that nothing is found for what is `typed`, or something else that is to be said of it, in
// the place of the list and as tall as a list of one row.
export function NothingFound({
  shown,
  typed,
  text = "見つかりません",
}: {
  shown: boolean;
  typed: string;
  text?: string;
}) {
  useAnnounce(shown ? text : undefined, typed);

  return (
    shown && (
      <p className="nothing-found" style={LIST_SIZES}>
        {text}
      </p>
    )
  );
}
