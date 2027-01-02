import { PushButton } from "../shared/ui/buttons";
import { Menu } from "../shared/ui/Menu";
import { useMenuButton } from "../shared/ui/useMenuButton";
import { type Language, translateInto } from "./backend";

const LANGUAGES: Record<Language, string> = {
  japanese: "日本語",
  english: "英語",
  korean: "韓国語",
  chineseSimplified: "中国語（簡体字）",
  chineseTraditional: "中国語（繁体字）",
  spanish: "スペイン語",
  french: "フランス語",
  german: "ドイツ語",
};
const all = Object.keys(LANGUAGES) as Language[];

type TargetProps = {
  language: Language;
  // Gives the keyboard to where the user writes.
  onLeave: () => void;
};

// What the text is translated into, as the heading of its translation, and the menu to choose it.
export function Target({ language, onLeave }: TargetProps) {
  const { open, close, button } = useMenuButton(onLeave);
  return (
    <div className="target">
      <PushButton {...button} aria-label={`翻訳先: ${LANGUAGES[language]}`}>
        {LANGUAGES[language]}
        <svg viewBox="0 0 10 6" aria-hidden="true">
          <path d="M1.5 1l3.5 3.5L8.5 1" />
        </svg>
      </PushButton>
      {open && (
        <Menu
          label="翻訳先"
          byKey={open.byKey}
          rows={all.map((one) => ({ name: LANGUAGES[one], chosen: one === language }))}
          onClose={close}
          onChoose={(at) => {
            close();
            if (all[at] !== language) void translateInto(all[at]);
          }}
        />
      )}
    </div>
  );
}
