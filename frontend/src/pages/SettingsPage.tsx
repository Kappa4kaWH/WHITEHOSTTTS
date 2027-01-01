import { useEffect, useState } from "react";
import { ErrorNote, Panel, Toggle } from "../components/ui";
import { api, errorText, type Settings } from "../lib/api";

const options: { key: keyof Settings; label: string; hint: string }[] = [
  { key: "autostart", label: "Запускати разом із Windows", hint: "Програма стартує в треї, без вікна" },
  { key: "closeToTray", label: "Згортати в трей хрестиком", hint: "Вийти повністю можна з меню в треї" },
  { key: "startMinimized", label: "Запускати без вікна", hint: "Відкрити вікно можна з трею" },
];

export function SettingsPage() {
  const [settings, setSettings] = useState<Settings>();
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string>();

  useEffect(() => {
    api.getSettings().then(setSettings, (e: unknown) => setError(errorText(e)));
  }, []);

  async function change(next: Settings) {
    setSaving(true);
    setError(undefined);
    try {
      setSettings(await api.saveSettings(next));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="grid max-w-2xl gap-4">
      {error && <ErrorNote>{error}</ErrorNote>}
      {settings && (
        <Panel title="Запуск і вікно">
          <div className="divide-y divide-line">
            {options.map((o) => (
              <Toggle
                key={o.key} label={o.label} hint={o.hint}
                checked={settings[o.key]} disabled={saving}
                onChange={(value) => void change({ ...settings, [o.key]: value })}
              />
            ))}
          </div>
        </Panel>
      )}
      <p className="text-muted">Зміни зберігаються одразу.</p>
    </div>
  );
}
