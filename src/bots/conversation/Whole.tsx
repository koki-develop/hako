// Text in a block that shows all of it. `isProse` when it is written for someone to read.
export function Whole({ text, isProse = false }: { text: string; isProse?: boolean }) {
  return (
    <figure className={isProse ? "code whole prose" : "code whole"}>
      <Wrapped text={text} />
    </figure>
  );
}

// In a `whole`, a line that is too long goes on in the next one, further in.
export function Wrapped({ text }: { text: string }) {
  return (
    <pre>
      {text.split("\n").map((line, at) => (
        // One without a letter would not be copied.
        <div key={at}>{line || "\n"}</div>
      ))}
    </pre>
  );
}
