import { useEffect, useState } from "react";
import { NeedTwitch } from "../components/NeedTwitch";
import { Button, ConfirmDialog, ErrorNote, Panel, Toggle, inputClass, useAction, type Confirmation } from "../components/ui";
import { twitch, type ChatMode, type ChatSettings, type UserInfo } from "../lib/api";
import { date } from "../lib/format";
import { useLive } from "../lib/live";

const SLOW_SECONDS = 30;
const FOLLOWER_MINUTES = 10;

function Modes() {
  const [settings, setSettings] = useState<ChatSettings>();
  const { busy, error, run } = useAction();

  useEffect(() => {
    void run(async () => setSettings(await twitch.chatSettings()));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- лише під час відкриття
  }, []);

  const modes: { mode: ChatMode; on: boolean; label: string; hint: string; value?: number }[] = settings ? [
    { mode: "slow_mode", on: settings.slowMode, label: "Повільний режим", value: SLOW_SECONDS,
      hint: `Одне повідомлення на ${settings.slowModeWaitTime ?? SLOW_SECONDS} секунд` },
    { mode: "follower_mode", on: settings.followerMode, label: "Лише для фоловерів", value: FOLLOWER_MINUTES,
      hint: `Стежать за каналом щонайменше ${settings.followerModeDuration ?? FOLLOWER_MINUTES} хвилин` },
    { mode: "subscriber_mode", on: settings.subscriberMode, label: "Лише для підписників", hint: "Решта читає чат, але не пише" },
    { mode: "emote_mode", on: settings.emoteMode, label: "Лише емоції", hint: "Текст у чаті заборонено" },
    { mode: "unique_chat_mode", on: settings.uniqueChatMode, label: "Без повторів", hint: "Однакові повідомлення заборонено" },
  ] : [];

  return (
    <Panel title="Режими чату">
      {error && <div className="p-4"><ErrorNote>{error}</ErrorNote></div>}
      <div className="divide-y divide-line">
        {modes.map((m) => (
          <Toggle
            key={m.mode} label={m.label} hint={m.hint} checked={m.on} disabled={busy}
            onChange={(on) => void run(async () => setSettings(await twitch.setChatMode(m.mode, on, m.value)))}
          />
        ))}
      </div>
    </Panel>
  );
}

function UserCard({ user, isSelf, reload }: { user: UserInfo; isSelf: boolean; reload: () => Promise<void> }) {
  const [confirmation, setConfirmation] = useState<Confirmation>();
  const ask = (title: string, text: string, action: string, command: () => Promise<void>) => () =>
    setConfirmation({ title, text, action, run: async () => { await command(); await reload(); } });
  const { id, name } = user;

  return (
    <div className="border-t border-line p-4">
      <p className="text-base font-semibold select-text">{name}</p>
      <ul className="mt-2 grid gap-1 text-muted">
        <li>Акаунт створено {date(user.createdAt)}</li>
        {!isSelf && <li>{user.followsSince ? `Стежить за каналом з ${date(user.followsSince)}` : "Не стежить за каналом"}</li>}
        {user.isModerator && <li>Модератор каналу</li>}
        {user.isBanned && (
          <li className="text-danger">
            {user.bannedUntil ? `Тайм-аут до ${new Date(user.bannedUntil).toLocaleString("uk-UA")}` : "Заблоковано назавжди"}
          </li>
        )}
      </ul>
      {!isSelf && (
        <div className="mt-4 flex flex-wrap gap-2">
          {user.isBanned ? (
            <Button onClick={ask(`Розблокувати ${name}?`, "Користувач знову зможе писати в чат.", "Розблокувати", () => twitch.unban(id))}>
              Розблокувати
            </Button>
          ) : (
            <>
              <Button look="danger" onClick={ask(`Тайм-аут для ${name}?`, "10 хвилин без права писати в чат.", "Дати тайм-аут", () => twitch.ban(id, 600))}>
                Тайм-аут на 10 хвилин
              </Button>
              <Button look="danger" onClick={ask(`Заблокувати ${name}?`, "Користувач не зможе писати в чат, доки ви його не розблокуєте.", "Заблокувати", () => twitch.ban(id))}>
                Заблокувати
              </Button>
              {user.isModerator ? (
                <Button onClick={ask(`Зняти ${name} з модераторів?`, "Права модератора зникнуть одразу.", "Зняти", () => twitch.setModerator(id, false))}>
                  Зняти модератора
                </Button>
              ) : (
                <Button onClick={ask(`Призначити ${name} модератором?`, "Модератор зможе видаляти повідомлення та блокувати глядачів.", "Призначити", () => twitch.setModerator(id, true))}>
                  Зробити модератором
                </Button>
              )}
            </>
          )}
        </div>
      )}
      {confirmation && <ConfirmDialog request={confirmation} onClose={() => setConfirmation(undefined)} />}
    </div>
  );
}

function Users({ ownId }: { ownId: string }) {
  const [login, setLogin] = useState("");
  const [user, setUser] = useState<UserInfo>();
  const { busy, error, run } = useAction();
  const find = (name: string) => run(async () => {
    setUser(undefined);
    setUser(await twitch.userInfo(name));
  });
  return (
    <Panel title="Користувач">
      <form className="flex gap-2 p-4" onSubmit={(e) => { e.preventDefault(); void find(login); }}>
        <input
          aria-label="Логін користувача" placeholder="Логін у Twitch" value={login}
          onChange={(e) => setLogin(e.target.value)} className={`${inputClass} flex-1`}
        />
        <Button type="submit" disabled={busy || !login.trim()}>Знайти</Button>
      </form>
      {error && <div className="px-4 pb-4"><ErrorNote>{error}</ErrorNote></div>}
      {user && <UserCard key={user.id} user={user} isSelf={user.id === ownId} reload={async () => setUser(await twitch.userInfo(user.login))} />}
    </Panel>
  );
}

export function Control() {
  const { view } = useLive();
  if (!view) return null;
  if (view.status.state !== "connected") return <NeedTwitch />;
  return (
    <div className="grid max-w-2xl gap-4">
      <Users ownId={view.status.account.id} />
      <Modes />
    </div>
  );
}
