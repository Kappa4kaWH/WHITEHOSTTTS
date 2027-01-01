import { useEffect, useState } from "react";
import { ErrorNote, Panel } from "../components/ui";
import { api, errorText, type AppInfo, type Metrics } from "../lib/api";
import { duration, megabytes, percent } from "../lib/format";

const REFRESH_MS = 2000;

const platforms = [
  { name: "Twitch", color: "#a970ff", stage: 4 },
  { name: "YouTube Live", color: "#ff4e45", stage: 5 },
  { name: "Kick", color: "#53fc18", stage: 6 },
];

/** Вимірюємо лише тоді, коли Dashboard видно на екрані. */
function useMetrics() {
  const [metrics, setMetrics] = useState<Metrics>();
  const [info, setInfo] = useState<AppInfo>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    let active = true;
    const update = async () => {
      if (document.hidden) return;
      try {
        const [m, i] = await Promise.all([api.getMetrics(), api.appInfo()]);
        if (!active) return;
        setMetrics(m);
        setInfo(i);
        setError(undefined);
      } catch (e) {
        if (active) setError(errorText(e));
      }
    };
    void update();
    const timer = setInterval(() => void update(), REFRESH_MS);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, []);

  return { metrics, info, error };
}

function Reading({ label, value, note }: { label: string; value?: string; note: string }) {
  return (
    <div className="px-4 py-4">
      <dt className="text-muted">{label}</dt>
      <dd className="mt-1 text-2xl font-semibold tabular-nums">{value ?? "…"}</dd>
      <dd className="mt-1 text-muted">{note}</dd>
    </div>
  );
}

export function Dashboard() {
  const { metrics, info, error } = useMetrics();
  return (
    <div className="grid gap-6">
      <section>
        <h2 className="mb-3 font-semibold">Платформи</h2>
        <ul className="grid gap-3 sm:grid-cols-3">
          {platforms.map((p) => (
            <li key={p.name} className="rounded-lg border border-line bg-panel p-4">
              <p className="flex items-center gap-2 text-base font-semibold">
                <span aria-hidden className="size-2.5 rounded-full" style={{ background: p.color }} />
                {p.name}
              </p>
              <p className="mt-3 text-muted">Підключення з'явиться на Етапі {p.stage}</p>
            </li>
          ))}
        </ul>
      </section>

      <Panel title="Навантаження на комп'ютер">
        {error ? (
          <div className="p-4"><ErrorNote>{error}</ErrorNote></div>
        ) : (
          <dl className="grid divide-line max-sm:divide-y sm:grid-cols-3 sm:divide-x">
            <Reading label="Процесор" value={metrics && percent(metrics.cpuPercent)} note="Частка всього CPU" />
            <Reading
              label="Пам'ять" value={metrics && megabytes(metrics.memoryBytes)}
              note={metrics ? `Разом із вікном, процесів: ${metrics.processCount}` : "Разом із вікном"}
            />
            <Reading
              label="Ядро без вікна" value={metrics && megabytes(metrics.coreMemoryBytes)}
              note="Пам'ять основного процесу"
            />
          </dl>
        )}
      </Panel>

      {info && (
        <p className="text-muted">
          Версія {info.version}. Працює {duration(info.uptimeSeconds)}.
        </p>
      )}
    </div>
  );
}
