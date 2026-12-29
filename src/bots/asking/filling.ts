// What an MCP server wants filled in: what is wrong with what the user has so far, and
// what goes back to the server. Claude Code hands it on unchecked, and servers take a
// number only as a number. Nothing here draws or asks anything.

import type { Field } from "../backend";

// What is in each field, by its key, as the user sees it. One to choose from has the values
// of what is chosen, which can be an empty one. A yes or no is "true" or "false". Nothing at
// all is an empty list, also where the user took away what was written.
export type Filled = Record<string, string[]>;

export type Option = { value: string; label: string };

const YES_NO = [
  { value: "true", label: "はい" },
  { value: "false", label: "いいえ" },
];

// None is a field to write in.
export function optionsOf(field: Field): Option[] | null {
  if (field.type === "yesNo") return YES_NO;
  return field.type === "one" || field.type === "several" ? field.options : null;
}

// With what the server has in it from the start.
export function begin(fields: Field[]): Filled {
  return Object.fromEntries(fields.map((field) => [field.key, first(field)]));
}

function first(field: Field): string[] {
  if (field.type === "several") return field.value;
  if (field.value === null) return [];
  if (field.type === "text" && field.value === "") return [];
  if (field.type !== "text" || field.format !== "dateTime") return [String(field.value)];
  // The user has it in the time of the Mac.
  const at = new Date(field.value);
  if (Number.isNaN(at.getTime())) return [field.value];
  const [date, time] = [dateOf(at), timeOf(at)];
  return [`${date} ${time}`];
}

// The one yes or no that is all there is to say, which the buttons answer.
export function isYesNo(fields: Field[]): boolean {
  return fields.length === 1 && fields[0].type === "yesNo";
}

export function isEmpty(value: string[]): boolean {
  return value.length === 0;
}

export function isReady(fields: Field[], filled: Filled): boolean {
  return fields.every((field) => {
    const value = filled[field.key];
    if (!isEmpty(value)) return valueOf(field, value) !== null;
    // An empty list is an answer too, where no number is asked for.
    return !field.required || (field.type === "several" && !field.min);
  });
}

// What goes to the server. What is not filled in is left out: there is no empty number.
export function contentOf(fields: Field[], filled: Filled): Record<string, unknown> {
  const content: Record<string, unknown> = {};
  for (const field of fields) {
    const value = filled[field.key];
    if (!isEmpty(value)) content[field.key] = valueOf(field, value);
    else if (field.required) content[field.key] = [];
  }
  return content;
}

// What to do about what is written in it, or null when it is fine.
export function wrong(field: Field, value: string[]): string | null {
  if (isEmpty(value) || valueOf(field, value) !== null) return null;
  if (field.type === "number") return `${rangeOf(field)}を入力してください`;
  if (field.type !== "text") return null;
  if (formatted(field, value[0]) !== null) return `${lengthOf(field)}で入力してください`;
  switch (field.format) {
    case "email":
      return "メールアドレスを入力してください";
    case "uri":
      return "URL を入力してください";
    case "date":
      return "2026-12-31 の形式で入力してください";
    case "dateTime":
      return "2026-12-31 18:00 の形式で入力してください";
    case null:
      return null;
  }
}

// What a number has to be.
export function rangeOf({ whole, min, max }: Extract<Field, { type: "number" }>): string {
  const what = whole ? "整数" : "数値";
  if (min !== null && max !== null) return `${min}〜${max} の${what}`;
  if (min !== null) return `${min} 以上の${what}`;
  return max === null ? what : `${max} 以下の${what}`;
}

function lengthOf({ min, max }: Extract<Field, { type: "text" }>): string {
  if (min === null) return `${max}文字以内`;
  return max === null ? `${min}文字以上` : `${min}〜${max}文字`;
}

// How many can be chosen, where that is not up to the user.
export function countOf(field: Field): string | null {
  if (field.type !== "several") return null;
  const { min, max } = field;
  const least = min !== null && min > 1 ? min : null;
  if (least !== null && max !== null) return least === max ? `${max}つ` : `${least}〜${max}つ`;
  if (max !== null) return `${max}つまで`;
  return least === null ? null : `${least}つ以上`;
}

export function isFull(field: Field, value: string[]): boolean {
  return field.type === "several" && field.max !== null && value.length >= field.max;
}

// With this option chosen, or not any more. One that has to have an answer keeps it.
export function toggled(field: Field, value: string[], option: string): string[] {
  const isOn = value.includes(option);
  if (field.type !== "several") return isOn && !field.required ? [] : [option];
  const now = new Set(value);
  if (isOn) now.delete(option);
  else now.add(option);
  return field.options.map(({ value }) => value).filter((one) => now.has(one));
}

// As the server wants it, or null when it does not take that.
function valueOf(field: Field, value: string[]): unknown {
  const [text] = value;
  switch (field.type) {
    case "yesNo":
      return text === "true";
    case "one":
      return text;
    case "several": {
      const { min, max } = field;
      const isMany = value.length >= (min ?? 0) && value.length <= (max ?? Infinity);
      return isMany ? value : null;
    }
    case "number": {
      const number = numberOf(text);
      if (number === null || (field.whole && !Number.isSafeInteger(number))) return null;
      const isIn = number >= (field.min ?? -Infinity) && number <= (field.max ?? Infinity);
      return isIn ? number : null;
    }
    case "text": {
      const written = formatted(field, text);
      if (written === null) return null;
      // JSON Schema counts an emoji as one or more characters, and never as half of one.
      const length = [...written].length;
      const isIn = length >= (field.min ?? 0) && length <= (field.max ?? Infinity);
      return isIn ? written : null;
    }
  }
}

// What was written with a Japanese keyboard counts too.
function narrow(text: string): string {
  return text.normalize("NFKC").replace("\u2212", "-").trim();
}

// `Number` alone takes an empty text for 0, and also "0x10".
function numberOf(text: string): number | null {
  const written = narrow(text);
  if (!/^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(written)) return null;
  const number = Number(written);
  return Number.isFinite(number) ? number : null;
}

// In the format that the server wants, whatever its length.
function formatted({ format }: Extract<Field, { type: "text" }>, text: string): string | null {
  switch (format) {
    case "email": {
      const input = document.createElement("input");
      input.type = "email";
      input.value = narrow(text);
      return input.value !== "" && input.validity.valid ? input.value : null;
    }
    case "uri":
      return urlOf(text.trim());
    case "date":
      return dayOf(narrow(text));
    case "dateTime":
      return timeWithZone(narrow(text));
    case null:
      return text;
  }
}

// A browser takes Japanese letters and spaces in it, and a server need not.
function urlOf(text: string): string | null {
  if (!URL.canParse(text)) return null;
  return /^[!-~]+$/.test(text) ? text : new URL(text).href;
}

const two = (number: number) => String(number).padStart(2, "0");
const dateOf = (at: Date) =>
  `${String(at.getFullYear()).padStart(4, "0")}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
const timeOf = (at: Date) => `${two(at.getHours())}:${two(at.getMinutes())}`;

// None for a day that there is not.
function dayOf(text: string): string | null {
  const [, year, month, day] = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(text) ?? [];
  if (day === undefined) return null;
  const written = `${year}-${two(Number(month))}-${two(Number(day))}`;
  const at = new Date(Number(year), Number(month) - 1, Number(day));
  return dateOf(at) === written ? written : null;
}

// In the time zone of the Mac, which the server is told. None for a time that there is not,
// also as the clocks go forward.
function timeWithZone(text: string): string | null {
  const [, day, hour, minute] = /^(\S+)[ T]+(\d{1,2}):(\d{2})$/.exec(text) ?? [];
  const date = day === undefined ? null : dayOf(day);
  if (date === null) return null;
  const time = `${two(Number(hour))}:${minute}`;
  const at = new Date(`${date}T${time}:00`);
  if (Number.isNaN(at.getTime()) || dateOf(at) !== date || timeOf(at) !== time) return null;
  const ahead = -at.getTimezoneOffset();
  const zone = `${two(Math.floor(Math.abs(ahead) / 60))}:${two(Math.abs(ahead) % 60)}`;
  return `${date}T${time}:00${ahead < 0 ? "-" : "+"}${zone}`;
}
