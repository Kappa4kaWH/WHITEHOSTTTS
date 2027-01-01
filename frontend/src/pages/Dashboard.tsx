import { useEffect, useState } from "react";
import { Button, ErrorNote, Panel, StatusText, useAction } from "../components/ui";
import { api, errorText, twitch, type AppInfo, type Metrics } from "../lib/api";
import { describeEvent, describeStatus, duration, megabytes, percent, time } from "../lib/format";
import { useLive } from "../lib/live";
import { useNavigate } from "../lib/navigation";
import { useSpeech } from "../lib/speech";

const REFRESH_MS = 2000;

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

function TwitchCard() {
  const { view, feed, refresh, error } = useLive();
  const { busy, error: failed, run } = useAction();
  const navigate = useNavigate();
  const { status: speech } = useSpeech();
  const status = view?.status;
  const account = status && "account" in status ? status.account : undefined;
  const last = feed.events.at(-1);
  const event = last && describeEvent(last);
  const signedOut = status?.state === "signed_out" || status?.state === "awaiting_user";
  return (
    <Panel title="Twitch">
      <dl className="grid grid-cols-[8rem_1fr] gap-x-4 gap-y-2 p-4 [&>dt]:text-muted">
        <dt>З'єднання</dt><dd><StatusText {...describeStatus(status)} /></dd>
        {account && <><dt>Канал</dt><dd>{account.name}</dd></>}
        <dt>Озвучування</dt><dd>{!speech ? "…" : speech.paused ? "На паузі" : speech.enabled ? "Увімкнено" : "Вимкнено"}</dd>
        <dt>Остання подія</dt>
        <dd>{last && event ? `${time(last.receivedAt)} ${event.who} ${event.what}` : "Ще не було"}</dd>
      </dl>
      {(failed ?? error) && <div className="px-4 pb-4"><ErrorNote>{failed ?? error}</ErrorNote></div>}
      <div className="border-t border-line p-4">
        {signedOut ? (
          <Button look="primary" onClick={() => navigate("integrations")}>Увійти через Twitch</Button>
        ) : view && (
          <Button
            disabled={busy}
            onClick={() => void run(async () => { await twitch.setEnabled(!view.enabled); await refresh(); })}
          >
            {view.enabled ? "Вимкнути Twitch" : "Увімкнути Twitch"}
          </Button>
        )}
      </div>
    </Panel>
  );
}

function YoutubeCard() {
  const { youtube } = useLive();
  const navigate = useNavigate();
  const status = youtube?.status;
  const account = status && "account" in status ? status.account : undefined;
  return (
    <Panel title="YouTube">
      <dl className="grid grid-cols-[8rem_1fr] gap-x-4 gap-y-2 p-4 [&>dt]:text-muted">
        <dt>З'єднання</dt><dd><StatusText {...describeStatus(status)} /></dd>
        {account && <><dt>Канал</dt><dd>{account.name}</dd></>}
        {status?.state === "connected" && <><dt>Трансляція</dt><dd>{status.title}</dd></>}
      </dl>
      <div className="border-t border-line p-4">
        <Button onClick={() => navigate("integrations")}>Налаштувати YouTube</Button>
      </div>
    </Panel>
  );
}

export function Dashboard() {
  const { metrics, info, error } = useMetrics();
  return (
    <div className="grid gap-6">
      <TwitchCard />
      <YoutubeCard />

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
