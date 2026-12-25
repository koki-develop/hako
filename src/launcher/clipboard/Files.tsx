import type { File, Found } from "../backend";
import { Marked } from "./Marked";

// The files that were copied at once. `found` is where they are now, once that is
// known: until then they are where they were.
export function Files({ files, found }: { files: File[]; found: Found[] | undefined }) {
  if (files.length === 1) return <Alone file={files[0]} found={found?.[0]} />;
  return (
    <ul className="files">
      {files.map((file, index) => (
        // Several can have the same name, and their order stays.
        // react-doctor-disable-next-line react-doctor/no-array-index-as-key
        <li key={index} className={found?.[index] === null ? "file gone" : "file"}>
          <img className="hit-icon" src={file.icon} alt="" draggable={false} />
          <Name file={file} found={found?.[index]} />
          {found?.[index] === null && <span className="unseen">ファイルが見つかりません</span>}
        </li>
      ))}
    </ul>
  );
}

function Alone({ file, found }: { file: File; found: Found | undefined }) {
  const isGone = found === null;
  return (
    <div className={isGone ? "file-alone gone" : "file-alone"}>
      <img src={file.icon} alt="" draggable={false} />
      {isGone ? <span>ファイルが見つかりません</span> : <Name file={file} found={found} />}
      <span className="file-folder">{(found ?? file).folder}</span>
    </div>
  );
}

// The name it has now. What was found is marked in the one it had.
function Name({ file, found }: { file: File; found: Found | undefined }) {
  const isRenamed = found && found.name !== file.name;
  return (
    <span className="file-name">
      {isRenamed ? found.name : <Marked text={file.name} marks={file.marks} />}
    </span>
  );
}
