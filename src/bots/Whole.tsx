// Text in a block that shows all of it: a line that is too long goes on in the next one,
// further in.
export function Whole({ text }: { text: string }) {
  return (
    <figure className="code whole">
      <pre>
        {text.split("\n").map((line, at) => (
          // One without a letter would not be copied.
          <div key={at}>{line || "\n"}</div>
        ))}
      </pre>
    </figure>
  );
}
