import { AlertMark } from "../shared/marks/marks";
import type { Trouble as TroubleOf } from "./backend";

type TroubleProps = {
  trouble: TroubleOf;
  // Both only for what keeps the Bot from going on now.
  onOpenFile?: () => void;
  onGoOn?: () => void;
};

// What went wrong, where the answer would be.
export function Trouble({ trouble, onOpenFile, onGoOn }: TroubleProps) {
  const { says, why, files, goesOn } = trouble;
  return (
    <div className="trouble">
      <AlertMark />
      <p>{says}</p>
      {why && <code>{why}</code>}
      {files.map(({ name, errors }) => (
        <div key={name}>
          <code>{name}</code>
          <dl className="code">
            {errors.map(({ setting, message }, at) => (
              <div key={at}>
                {setting && <dt>{setting}</dt>}
                <dd>{message}</dd>
              </div>
            ))}
          </dl>
        </div>
      ))}
      {goesOn && onGoOn && (
        // The box to write in keeps the keyboard.
        <div className="ways" onMouseDown={(event) => event.preventDefault()}>
          {files.length > 0 && (
            <button type="button" onClick={onOpenFile}>
              ファイルを開く
            </button>
          )}
          <button type="button" onClick={onGoOn}>
            {goesOn}
          </button>
        </div>
      )}
    </div>
  );
}
