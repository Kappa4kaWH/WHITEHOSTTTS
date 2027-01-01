import { useState } from "react";
import { Button, ErrorNote, Panel, StatusText, Toggle, inputClass, useAction } from "../components/ui";
import { twitch, youtube, type TwitchView, type YoutubeView } from "../lib/api";
import { describeStatus } from "../lib/format";
import { useLive } from "../lib/live";

function ClientId({ view, refresh }: { view: TwitchView; refresh: () => Promise<void> }) {
  const [id, setId] = useState(view.clientId);
  const { busy, error, run } = useAction();
  return (
    <form
      className="grid gap-3 border-t border-line p-4"
      onSubmit={(e) => {
        e.preventDefault();
        void run(async () => { await twitch.setClientId(id); await refresh(); });
      }}
    >
      <label htmlFor="client-id">Client ID застосунку Twitch</label>
      <div className="flex gap-2">
        <input id="client-id" className={`${inputClass} flex-1`} value={id} onChange={(e) => setId(e.target.value)} />
        <Button type="submit" disabled={busy || !id.trim() || id.trim() === view.clientId}>Зберегти</Button>
      </div>
      {error && <ErrorNote>{error}</ErrorNote>}
    </form>
  );
}

function TwitchPanel({ view, refresh }: { view: TwitchView; refresh: () => Promise<void> }) {
  const { busy, error, run } = useAction();
  const { status } = view;
  const ready = view.builtIn || view.clientId !== "";
  const problem = status.state === "signed_out" || status.state === "reconnecting" ? status.error?.message : undefined;
  const signedIn = ["connected", "reconnecting", "disabled", "connecting"].includes(status.state);

  return (
    <Panel title="Twitch">
      <div className="grid gap-4 p-4">
        <StatusText {...describeStatus(status)} />
        {status.state === "connected" && <p>Канал: <b>{status.account.name}</b></p>}
        {status.state === "connected" && status.missing.length > 0 && (
          <ErrorNote>Частина подій недоступна: {status.missing.join(", ")}</ErrorNote>
        )}
        {(error ?? problem) && <ErrorNote>{error ?? problem}</ErrorNote>}

        {status.state === "signed_out" && (
          <div>
            <p className="mb-3 text-muted">
              Програма попросить доступ до чату, фоловерів і модерації вашого каналу. Пароль вводите лише на сайті Twitch.
            </p>
            <Button look="primary" disabled={busy || !ready} onClick={() => void run(twitch.signIn)}>
              Увійти через Twitch
            </Button>
          </div>
        )}
        {status.state === "awaiting_user" && (
          <div>
            <p>Код на сторінці Twitch має збігатися:</p>
            <p className="my-3 text-2xl font-semibold tracking-widest select-text">{status.code}</p>
            <div className="flex gap-2">
              <Button look="primary" onClick={() => void run(twitch.openActivation)}>Відкрити сторінку Twitch</Button>
              <Button onClick={() => void run(twitch.cancelSignIn)}>Скасувати</Button>
            </div>
          </div>
        )}
        {signedIn && (
          <div><Button disabled={busy} onClick={() => void run(twitch.signOut)}>Вийти з акаунта</Button></div>
        )}
      </div>
      {signedIn && (
        <div className="border-t border-line">
          <Toggle
            label="Підключати Twitch" hint="Вимкнення не скасовує вхід"
            checked={view.enabled} disabled={busy}
            onChange={(on) => void run(async () => { await twitch.setEnabled(on); await refresh(); })}
          />
        </div>
      )}
      {!view.builtIn && <ClientId view={view} refresh={refresh} />}
    </Panel>
  );
}

function YoutubePanel({ view, refresh }: { view: YoutubeView; refresh: () => Promise<void> }) {
  const { busy, error, run } = useAction();
  const { status } = view;
  const problem = status.state === "signed_out" || status.state === "reconnecting" ? status.error?.message : undefined;
  const signedIn = status.state !== "signed_out" && status.state !== "awaiting_user";
  const account = "account" in status ? status.account : undefined;

  return (
    <Panel title="YouTube">
      <div className="grid gap-4 p-4">
        <StatusText {...describeStatus(status)} />
        {account && <p>Канал: <b>{account.name}</b></p>}
        {status.state === "connected" && <p>Трансляція: {status.title}</p>}
        {status.state === "waiting" && (
          <p className="text-muted">Чат з'явиться сам протягом двох хвилин після початку трансляції.</p>
        )}
        {(error ?? problem) && <ErrorNote>{error ?? problem}</ErrorNote>}
        {status.state === "signed_out" && (
          <div>
            <p className="mb-3 text-muted">
              Сторінка Google відкриється в браузері. Google попередить, що програму не перевірено: натисніть
              «Додаткові налаштування» та перейдіть до WHITEHOST TTS. Пароль вводите лише на сайті Google.
            </p>
            <Button look="primary" disabled={busy} onClick={() => void run(youtube.signIn)}>Увійти через Google</Button>
          </div>
        )}
        {status.state === "awaiting_user" && (
          <div className="flex gap-2">
            <Button look="primary" onClick={() => void run(youtube.openSignIn)}>Відкрити сторінку Google ще раз</Button>
            <Button onClick={() => void run(youtube.cancelSignIn)}>Скасувати</Button>
          </div>
        )}
        {signedIn && (
          <div className="flex gap-2">
            {(status.state === "waiting" || status.state === "reconnecting") && (
              <Button disabled={busy} onClick={() => void run(youtube.findStream)}>Перевірити зараз</Button>
            )}
            <Button disabled={busy} onClick={() => void run(youtube.signOut)}>Вийти з акаунта</Button>
          </div>
        )}
      </div>
      {signedIn && (
        <div className="border-t border-line">
          <Toggle
            label="Підключати YouTube" hint="Вимкнення не скасовує вхід"
            checked={view.enabled} disabled={busy}
            onChange={(on) => void run(async () => { await youtube.setEnabled(on); await refresh(); })}
          />
        </div>
      )}
    </Panel>
  );
}

export function Integrations() {
  const { view, youtube: channel, error, refresh } = useLive();
  return (
    <div className="grid max-w-2xl gap-4">
      {error && <ErrorNote>{error}</ErrorNote>}
      {view && <TwitchPanel view={view} refresh={refresh} />}
      {channel && <YoutubePanel view={channel} refresh={refresh} />}
      <p className="text-muted">Kick додамо пізніше.</p>
    </div>
  );
}
