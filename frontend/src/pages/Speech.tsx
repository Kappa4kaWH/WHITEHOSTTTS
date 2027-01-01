import { useState } from "react";
import { SpeechBar } from "../components/SpeechBar";
import { Button, ErrorNote, Panel, Slider, Toggle, inputClass, useAction } from "../components/ui";
import { tts, type Audience, type Voice } from "../lib/api";
import { useSpeech } from "../lib/speech";

const voices: { id: Voice; name: string }[] = [
  { id: "tetiana", name: "Тетяна" }, { id: "lada", name: "Лада" }, { id: "mykyta", name: "Микита" },
];
const audiences: { id: Audience; name: string }[] = [
  { id: "everyone", name: "Усіх" },
  { id: "subscribers", name: "Підписників, модераторів і вас" },
  { id: "moderators", name: "Модераторів і вас" },
];

export function TestPhrase() {
  const [text, setText] = useState("Привіт! Так звучить озвучування вашого стріму.");
  const { busy, error, run } = useAction();
  return (
    <form className="grid gap-3 p-4" onSubmit={(e) => { e.preventDefault(); void run(() => tts.test(text)); }}>
      <div className="flex gap-2">
        <input
          aria-label="Пробна фраза" value={text} maxLength={300}
          onChange={(e) => setText(e.target.value)} className={`${inputClass} flex-1`}
        />
        <Button type="submit" look="primary" disabled={busy || !text.trim()}>Прослухати</Button>
      </div>
      {error && <ErrorNote>{error}</ErrorNote>}
    </form>
  );
}

function WordList({ label, hint, value, onSave }: {
  label: string; hint: string; value: string[]; onSave: (list: string[]) => void;
}) {
  const [text, setText] = useState(value.join(", "));
  return (
    <label className="grid gap-2 px-4 py-3">
      <span>{label}</span>
      <textarea
        rows={2} value={text} placeholder="Через кому" className={`${inputClass} resize-y`}
        onChange={(e) => {
          setText(e.target.value);
          onSave(e.target.value.split(/[,\n]/).map((w) => w.trim()).filter(Boolean));
        }}
      />
      <span className="text-muted">{hint}</span>
    </label>
  );
}

export function Speech() {
  const { settings: s, update } = useSpeech();
  return (
    <div className="grid max-w-2xl gap-4">
      <SpeechBar />
      {s && (
        <>
          <Panel title="Голос">
            <div className="divide-y divide-line">
              <Toggle
                label="Озвучувати чат" hint="Працює і тоді, коли вікно згорнуто в трей"
                checked={s.enabled} onChange={(enabled) => update({ enabled })}
              />
              <fieldset className="flex flex-wrap gap-2 px-4 py-3">
                <legend className="sr-only">Голос</legend>
                {voices.map(({ id, name }) => (
                  <label key={id} className="rounded-md border border-line bg-raised px-3.5 py-2 hover:bg-line has-checked:border-accent has-checked:text-accent has-focus-visible:outline-2 has-focus-visible:outline-accent">
                    <input type="radio" name="voice" className="sr-only" checked={s.voice === id} onChange={() => update({ voice: id })} />
                    {name}
                  </label>
                ))}
              </fieldset>
              <Slider
                label="Швидкість" text={`${Math.round(s.speed * 100)} %`} min={0.6} max={1.8} step={0.05}
                value={s.speed} onChange={(e) => update({ speed: e.target.valueAsNumber })}
              />
              <TestPhrase />
            </div>
          </Panel>
          <Panel title="Що читати">
            <div className="divide-y divide-line">
              <label className="flex items-center justify-between gap-6 px-4 py-3">
                <span>Повідомлення від</span>
                <select
                  value={s.audience} className={inputClass}
                  onChange={(e) => update({ audience: e.target.value as Audience })}
                >
                  {audiences.map(({ id, name }) => <option key={id} value={id}>{name}</option>)}
                </select>
              </label>
              <Toggle
                label="Лише команда !tts" hint="Наприклад: !tts Привіт усім" checked={s.commandOnly}
                onChange={(commandOnly) => update({ commandOnly })}
              />
              <Toggle
                label="Називати автора" hint="«Олена каже: привіт»" checked={s.readNames}
                onChange={(readNames) => update({ readNames })}
              />
              <Toggle
                label="Озвучувати події" hint="Фоловери, підписки, подарунки, біти, рейди" checked={s.readEvents}
                onChange={(readEvents) => update({ readEvents })}
              />
              <Slider
                label="Найбільша довжина" text={`${s.maxLength} символів`} min={20} max={500} step={10}
                value={s.maxLength} onChange={(e) => update({ maxLength: e.target.valueAsNumber })}
              />
            </div>
          </Panel>
          <Panel title="Фільтри">
            <div className="divide-y divide-line">
              <WordList
                label="Не читати користувачів" hint="Логіни ботів і глядачів"
                value={s.ignoredUsers} onSave={(ignoredUsers) => update({ ignoredUsers })}
              />
              <WordList
                label="Не читати повідомлення зі словами" hint="Досить частини слова"
                value={s.blockedWords} onSave={(blockedWords) => update({ blockedWords })}
              />
            </div>
          </Panel>
          <p className="text-muted">Посилання, емоції та команди ботів програма пропускає. Видалені повідомлення зникають із черги.</p>
        </>
      )}
    </div>
  );
}
