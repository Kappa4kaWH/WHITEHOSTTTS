import { useEffect, useState } from "react";
import { SpeechBar } from "../components/SpeechBar";
import { Button, ErrorNote, Panel, Slider, inputClass, useAction } from "../components/ui";
import { tts, type Device } from "../lib/api";
import { useSpeech } from "../lib/speech";
import { TestPhrase } from "./Speech";

export function Audio() {
  const { settings: s, update } = useSpeech();
  const [devices, setDevices] = useState<Device[]>();
  const { busy, error, run } = useAction();
  const load = () => void run(async () => setDevices(await tts.devices()));
  // eslint-disable-next-line react-hooks/exhaustive-deps -- лише під час відкриття
  useEffect(load, []);
  const missing = s?.device && devices && !devices.some((d) => d.id === s.device);

  return (
    <div className="grid max-w-2xl gap-4">
      <SpeechBar />
      {error && <ErrorNote>{error}</ErrorNote>}
      {s && (
        <Panel title="Відтворення озвучування">
          <div className="divide-y divide-line">
            <div className="grid gap-2 px-4 py-3">
              <label htmlFor="device">Пристрій</label>
              <div className="flex gap-2">
                <select
                  id="device" value={s.device ?? ""} className={`${inputClass} flex-1`}
                  onChange={(e) => update({ device: e.target.value || null })}
                >
                  <option value="">Типовий пристрій Windows</option>
                  {missing && <option value={s.device ?? ""}>Вибраний раніше, зараз недоступний</option>}
                  {devices?.map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}
                </select>
                <Button disabled={busy} onClick={load}>Оновити</Button>
              </div>
            </div>
            <Slider
              label="Гучність" text={`${Math.round(s.volume * 100)} %`} min={0} max={1} step={0.01}
              value={s.volume} onChange={(e) => update({ volume: e.target.valueAsNumber })}
            />
            <TestPhrase />
          </div>
        </Panel>
      )}
    </div>
  );
}
