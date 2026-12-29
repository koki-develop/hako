import { fromServer } from "../asking/asks";
import type { Given, OfServer, What } from "../backend";
import { Decided } from "./Decided";

type OutcomeProps = { of: Extract<What, { type: "server" }>; onOpened: () => void };

// What became of what an MCP server asked.
export function Outcome({ of, onOpened }: OutcomeProps) {
  const { became } = of;
  if (became.type === "answered") return <Answered of={of} given={became.value} />;
  return <Decided what={of} chosen={undefined} onOpened={onOpened} />;
}

type AnsweredProps = { of: OfServer; given: Given[] };

// What the user answered to an MCP server. What the server wrote is quoted, so that only
// the answers read as words of the user.
function Answered({ of: { server, message }, given }: AnsweredProps) {
  return (
    <div className="said to-server" role="group" aria-label="自分">
      <p className="from">{fromServer(server, "answer")}に回答</p>
      <dl className="answers">
        <dt className="quoted">{message}</dt>
        {given.length === 0 && <dd className="none">入力なし</dd>}
        {given.length === 1 && <dd>{given[0].value}</dd>}
        {given.length > 1 && (
          <div className="given">
            {given.map(({ label, value }, at) => (
              <div key={at}>
                <dt>{label}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </div>
        )}
      </dl>
    </div>
  );
}
