import { type KeyboardEvent, useId, useState } from "react";

import { isComposing } from "../../shared/keys/keys";
import { RowButton } from "../../shared/ui/buttons";
import type { Field } from "../backend";
import { FoldMark } from "../marks/marks";
import { Mark } from "./Choices";
import {
  countOf,
  type Filled,
  isEmpty,
  isFull,
  isYesNo,
  optionsOf,
  rangeOf,
  toggled,
  wrong,
} from "./filling";

// More of them than this side by side take several lines, and are a menu.
const SIDE_BY_SIDE = 6;

type FormProps = {
  // What the server asks, which can have the name of its only field in it.
  asks: string;
  fields: Field[];
  filled: Filled;
  onFill: (filled: Filled) => void;
};

// The fields that an MCP server wants filled in. One alone has all of the width.
export function Form({ asks, fields, filled, onFill }: FormProps) {
  const propsOf = (field: Field) => ({
    field,
    value: filled[field.key],
    onValue: (value: string[]) => onFill({ ...filled, [field.key]: value }),
  });
  if (fields.length === 0) return null;
  if (fields.length > 1) {
    return (
      <div className="fields">
        {fields.map((field) => (
          <OneOfMany key={field.key} {...propsOf(field)} />
        ))}
      </div>
    );
  }
  const [field] = fields;
  const label = field.label && !asks.includes(field.label) ? field.label : null;
  return <Sole label={label} isAsked={!isYesNo(fields)} {...propsOf(field)} />;
}

type FieldProps = { field: Field; value: string[]; onValue: (value: string[]) => void };

type SoleProps = FieldProps & {
  // Without what the question says already.
  label: string | null;
  // Else the buttons answer it.
  isAsked: boolean;
};

function Sole({ label, isAsked, ...props }: SoleProps) {
  const id = useId();
  const { field } = props;
  const more = moreOf(field);
  const names = { id, "aria-label": field.label ?? field.key, "aria-describedby": `${id}-more` };
  return (
    <div className="sole">
      {(label || more) && (
        <p className="named">
          {label && <span>{label}</span>}
          {more && <small id={`${id}-more`}>{more}</small>}
        </p>
      )}
      {isAsked &&
        (optionsOf(field) ? <Options {...props} {...names} /> : <Write {...props} {...names} />)}
    </div>
  );
}

function OneOfMany(props: FieldProps) {
  const id = useId();
  const { field } = props;
  const options = optionsOf(field);
  const more = moreOf(field);
  const label = field.label ?? field.key;
  const names = { id, "aria-label": label, "aria-describedby": `${id}-more` };
  return (
    <>
      <label htmlFor={id}>
        {label}
        {!field.required && <small>任意</small>}
      </label>
      <div className="control">
        {options === null && <Write {...props} {...names} />}
        {options !== null && field.type !== "several" && options.length > SIDE_BY_SIDE && (
          <Select {...props} {...names} />
        )}
        {options !== null && (field.type === "several" || options.length <= SIDE_BY_SIDE) && (
          <Options side {...props} {...names} />
        )}
        {more && <small id={`${id}-more`}>{more}</small>}
      </div>
    </>
  );
}

function moreOf(field: Field): string {
  return [field.description, countOf(field)].filter(Boolean).join("・");
}

// What VoiceOver says of a field.
type Names = { id: string; "aria-label": string; "aria-describedby": string };

// `side` is whether they are side by side.
function Options({ field, value, onValue, side, ...names }: FieldProps & Names & { side?: true }) {
  const role = field.type === "several" ? "checkbox" : "radio";
  const options = optionsOf(field)!;
  // The keys go to a line of them as a whole, and there to what is chosen.
  const chosen = new Set(value);
  const first = options.findIndex((option) => chosen.has(option.value));
  // Only a group of radios can say that it is required.
  const isOptional = role === "checkbox" && !field.required;
  return (
    <div
      {...names}
      aria-label={isOptional ? `${names["aria-label"]} 任意` : names["aria-label"]}
      className={side ? "picks" : "options"}
      role={role === "radio" ? "radiogroup" : "group"}
      aria-required={role === "radio" ? field.required : undefined}
      data-line={side && ""}
    >
      {options.map((option, at) => {
        const isOn = chosen.has(option.value);
        return (
          <RowButton
            key={option.value}
            className={side ? "option pick" : "option"}
            role={role}
            aria-checked={isOn}
            data-row={!side || at === Math.max(first, 0) ? "" : undefined}
            disabled={!isOn && isFull(field, value)}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => onValue(toggled(field, value, option.value))}
          >
            <Mark role={role} />
            <strong>{option.label}</strong>
          </RowButton>
        );
      })}
    </div>
  );
}

function Select({ field, value, onValue, ...names }: FieldProps & Names) {
  const options = optionsOf(field)!;
  return (
    <span className="select">
      <select
        {...names}
        // By its place, as the value of one can be empty.
        value={options.findIndex((option) => option.value === value[0])}
        aria-required={field.required}
        data-row
        onChange={({ currentTarget }) => {
          const chosen = options[Number(currentTarget.value)];
          onValue(chosen ? [chosen.value] : []);
        }}
      >
        {(!field.required || isEmpty(value)) && <option value={-1}>選択なし</option>}
        {options.map(({ value, label }, at) => (
          <option key={value} value={at}>
            {label}
          </option>
        ))}
      </select>
      <FoldMark />
    </span>
  );
}

const LOOKS = {
  date: "年-月-日",
  dateTime: "年-月-日 時:分",
  email: "name@example.com",
  uri: "https://",
};

function Write({ field, value, onValue, ...names }: FieldProps & Names) {
  // What is there from the start can be wrong too. Else nothing is, before the user is done.
  const [isLeft, setIsLeft] = useState(!isEmpty(value));
  const says = isLeft ? wrong(field, value) : null;
  const format = field.type === "text" ? field.format : null;
  const { id } = names;
  const isWrong = says !== null;
  const note = says ?? (field.type === "number" ? rangeOf(field) : null);
  return (
    <div className="write" data-takes={field.type === "number" ? "number" : format}>
      <input
        {...names}
        aria-describedby={`${names["aria-describedby"]} ${id}-note`}
        type="text"
        value={value[0] ?? ""}
        placeholder={format === null ? undefined : LOOKS[format]}
        aria-required={field.required}
        aria-invalid={isWrong}
        autoComplete="off"
        spellCheck={false}
        data-row
        onChange={({ target }) => onValue(target.value === "" ? [] : [target.value])}
        onBlur={() => setIsLeft(true)}
        onKeyDown={(event: KeyboardEvent) => {
          if (event.key === "Enter" && !isComposing(event.nativeEvent)) setIsLeft(true);
        }}
      />
      {note !== null && (
        <span
          id={`${id}-note`}
          className={isWrong ? "wrong" : "note"}
          role={isWrong ? "alert" : undefined}
        >
          {note}
        </span>
      )}
    </div>
  );
}
