import { LIST_SIZES } from "./sizes";
import { useAnnounce } from "./useAnnounce";

const TEXT = "見つかりません";

// Says that nothing is found for what is `typed`, in the place of the list and as tall as a list of
// one row.
export function NothingFound({ shown, typed }: { shown: boolean; typed: string }) {
  useAnnounce(shown ? TEXT : undefined, typed);

  return (
    shown && (
      <p className="nothing-found" style={LIST_SIZES}>
        {TEXT}
      </p>
    )
  );
}
