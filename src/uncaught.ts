import { recordError } from "./backend";

// Hands Rust the failures nothing on the page handled, for Hako's record.
// Returns a function that stops.
export function recordUncaught(): () => void {
  const onError = (event: ErrorEvent) => {
    // An error from a script of another origin, or one some APIs report,
    // comes without the error itself.
    recordError(`uncaught error: ${describe(event.error ?? event.message)}`);
  };
  const onRejection = (event: PromiseRejectionEvent) => {
    recordError(`unhandled rejection: ${describe(event.reason)}`);
  };
  window.addEventListener("error", onError);
  window.addEventListener("unhandledrejection", onRejection);
  return () => {
    window.removeEventListener("error", onError);
    window.removeEventListener("unhandledrejection", onRejection);
  };
}

// What a failure says. Rust rejects a command with a string, and an error
// says its kind and its message.
function describe(failure: unknown): string {
  if (failure instanceof Error) return `${failure.name}: ${failure.message}`;
  return String(failure);
}
