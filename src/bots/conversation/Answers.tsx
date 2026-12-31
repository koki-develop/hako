import type { RefCallback } from "react";

type AnswersProps = {
  ref?: RefCallback<HTMLElement>;
  questions: string[];
  // What was chosen for each, which is nothing for some where the user went on without.
  answers: string[][];
};

export function Answers({ ref, questions, answers }: AnswersProps) {
  return (
    <dl ref={ref} className="answers">
      {questions.map((question, at) => (
        <div key={at}>
          <dt>{question}</dt>
          {answers[at]?.length > 0 && <dd>{answers[at].join("、")}</dd>}
        </div>
      ))}
    </dl>
  );
}
