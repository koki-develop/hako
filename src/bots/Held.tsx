import { AlertMark } from "../shared/marks/marks";

// Why what the user sent is in the box again, which looks as what goes wrong does elsewhere.
export function Held({ whys }: { whys: string[] | null }) {
  return (
    // VoiceOver reads only what comes into one that is there already.
    <div role="status">
      {whys && (
        // It has the keyboard when it is pressed, and can be scrolled with it.
        // react-doctor-disable-next-line react-doctor/no-noninteractive-tabindex
        <section className="trouble held" tabIndex={0}>
          <AlertMark />
          <p>Claude Code の hook がメッセージをブロックしました。</p>
          {whys.map((why) => (
            <code key={why}>{why}</code>
          ))}
        </section>
      )}
    </div>
  );
}
