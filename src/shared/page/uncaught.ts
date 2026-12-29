import { recordError } from "./backend";

// Hands Rust the failures nothing on the page handled, and what the page's
// content security policy blocked, for Hako's record. Returns a function that
// stops.
export function recordUncaught(): () => void {
  const onError = (event: ErrorEvent) => {
    // An error from a script of another origin, or one some APIs report,
    // comes without the error itself.
    recordError(`uncaught error: ${describe(event.error ?? event.message)}`);
  };
  const onRejection = (event: PromiseRejectionEvent) => {
    recordError(`unhandled rejection: ${describe(event.reason)}`);
  };
  // A block shows nothing on the screen, and a blocked call to Rust quietly
  // takes another way, so the record is where a missing allowance shows.
  const onBlocked = (event: SecurityPolicyViolationEvent) => {
    recordError(
      `content security policy blocked ${event.effectiveDirective}: ${source(event.blockedURI)}`,
    );
  };
  window.addEventListener("error", onError);
  window.addEventListener("unhandledrejection", onRejection);
  document.addEventListener("securitypolicyviolation", onBlocked);
  return () => {
    window.removeEventListener("error", onError);
    window.removeEventListener("unhandledrejection", onRejection);
    document.removeEventListener("securitypolicyviolation", onBlocked);
  };
}

// What a failure says. Rust rejects a command with a string, and an error
// says its kind and its message.
function describe(failure: unknown): string {
  if (failure instanceof Error) return `${failure.name}: ${failure.message}`;
  return String(failure);
}

// Where a blocked thing came from: the scheme and the host of its address,
// as the rest of it can hold what the user works with. What is not an
// address is a word the browser gives, such as "inline" or "eval".
function source(blockedURI: string): string {
  let url: URL;
  try {
    url = new URL(blockedURI);
  } catch {
    return blockedURI;
  }
  return url.host ? `${url.protocol}//${url.host}` : url.protocol;
}
