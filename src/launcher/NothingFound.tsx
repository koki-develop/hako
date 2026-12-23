import { LIST_SIZES } from "./sizes";
import { useAnnounce } from "./useAnnounce";

const TEXT = "見つかりません";

// Says that `query` finds nothing, in the place of the list and as tall as a list of
// one row.
export function NothingFound({ shown, query }: { shown: boolean; query: string }) {
  useAnnounce(shown ? TEXT : undefined, query);

  return (
    shown && (
      <p className="nothing-found" style={LIST_SIZES}>
        {TEXT}
      </p>
    )
  );
}
