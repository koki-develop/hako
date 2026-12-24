const UNITS = ["KB", "MB", "GB", "TB"];

// A size as the Finder writes it: in thousands, and with no more than one figure
// after the point, which only a small number has.
export function bytes(size: number): string {
  if (size < 1000) return `${size} バイト`;
  let value = size / 1000;
  let unit = 0;
  // What is rounded up to 1000 goes on to the next unit.
  while (value >= 999.5 && unit < UNITS.length - 1) {
    value /= 1000;
    unit++;
  }
  const rounded = unit === 0 || value >= 100 ? Math.round(value) : Math.round(value * 10) / 10;
  return `${rounded} ${UNITS[unit]}`;
}
