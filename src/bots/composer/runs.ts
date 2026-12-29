// What the buttons for the model and the effort of a Bot say, and what there is to
// choose under them.

import type { Choice, Runs } from "../backend";

export type Row = { name: string; choice: Choice; chosen: boolean };

// `now` is what the Bot runs with, also when the user chose nothing.
export type Choices = { now: string; rows: Row[] };

// None of either until it is known, and no effort for a model that has none.
export function choicesOf({ chosen, now, models }: Runs): {
  model: Choices | null;
  effort: Choices | null;
} {
  if (now === null || models.length === 0) return { model: null, effort: null };
  // The row for the default stands for this one.
  const named = models.filter(({ value }) => value !== "default");
  // The user can have changed it in the conversation (`/model`), and more than one can
  // stand for the same.
  const same = named.filter(({ id }) => id === now.model);
  const model = same.find(({ value }) => value === chosen.model) ?? same[0];
  const efforts = (model ?? models.find(({ id }) => id === now.model))?.efforts ?? [];
  const row = (name: string, choice: Choice): Row => ({
    name,
    choice,
    chosen: choice.model === chosen.model && choice.effort === chosen.effort,
  });
  return {
    model: {
      now: model?.name ?? now.model,
      rows: [
        row("デフォルト", { ...chosen, model: null }),
        ...named.map(({ name, value }) => row(name, { ...chosen, model: value })),
      ],
    },
    effort:
      now.effort === null || efforts.length === 0
        ? null
        : {
            now: effortName(now.effort),
            rows: [
              row("デフォルト", { ...chosen, effort: null }),
              ...efforts.map((effort) => row(effortName(effort), { ...chosen, effort })),
            ],
          },
  };
}

function effortName(effort: string): string {
  if (effort === "xhigh") return "XHigh";
  return effort.charAt(0).toUpperCase() + effort.slice(1);
}
