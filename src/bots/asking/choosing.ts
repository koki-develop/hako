// What the user chose so far of what a Bot asks. Nothing here draws or asks anything.

import type { ChoiceQuestion } from "../backend";

export type Chosen = {
  // The numbers of the options.
  options: number[];
  written: string;
  // Whether what is written is the answer. It stays where it is when it is not.
  writes: boolean;
};

export type Choosing = {
  // The number of the question that shows.
  page: number;
  chosen: Chosen[];
};

// What the user chose and what from, by which the line of what was not answered goes.
export type Asked = { questions: ChoiceQuestion[]; choosing: Choosing };

export function begin(questions: ChoiceQuestion[]): Choosing {
  const chosen = questions.map(() => ({ options: [], written: "", writes: false }));
  return { page: 0, chosen };
}

export function isAnswered({ options, writes }: Chosen): boolean {
  return options.length > 0 || writes;
}

export function isDone({ chosen }: Choosing): boolean {
  return chosen.every(isAnswered);
}

function withChosen(choosing: Choosing, now: Chosen): Choosing {
  const chosen = choosing.chosen.map((one, at) => (at === choosing.page ? now : one));
  return { ...choosing, chosen };
}

// One that is the only answer leads to the next question. Of several, there may be more.
export function choose(choosing: Choosing, { several }: ChoiceQuestion, option: number): Choosing {
  const now = choosing.chosen[choosing.page];
  if (!several) return next(withChosen(choosing, { ...now, options: [option], writes: false }));
  const options = now.options.includes(option)
    ? now.options.filter((one) => one !== option)
    : [...now.options, option].sort((a, b) => a - b);
  return withChosen(choosing, { ...now, options });
}

export function write(choosing: Choosing, { several }: ChoiceQuestion, written: string): Choosing {
  const now = choosing.chosen[choosing.page];
  const writes = written.trim() !== "";
  const options = several || !writes ? now.options : [];
  return withChosen(choosing, { options, written, writes });
}

// Goes on to the next question without an answer, and stays when there is none.
export function next(choosing: Choosing): Choosing {
  const { page, chosen } = choosing;
  for (let on = 1; on < chosen.length; on++) {
    const at = (page + on) % chosen.length;
    if (!isAnswered(chosen[at])) return { ...choosing, page: at };
  }
  return choosing;
}

export function answersOf(questions: ChoiceQuestion[], { chosen }: Choosing): string[][] {
  return chosen.map(({ options, written, writes }, at) => [
    ...options.map((option) => questions[at].options[option].label),
    ...(writes ? [written.trim()] : []),
  ]);
}
