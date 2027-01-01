import { useCallback, useEffect, useState } from "react";
import { twitch, type UserInfo } from "../lib/api";
import { date } from "../lib/format";
import { Button, ConfirmDialog, ErrorNote, inputClass, useAction, type Confirmation } from "./ui";

const TIMEOUTS = [
  { label: "1 хв", seconds: 60 },
  { label: "10 хв", seconds: 600 },
  { label: "1 год", seconds: 3600 },
  { label: "1 день", seconds: 86_400 },
  { label: "7 днів", seconds: 604_800 },
];
const MAX_REASON = 500;

/** Дані користувача й усі дії модерації над ним. */
export function UserCard({ login, ownId }: { login: string; ownId: string }) {
  const [user, setUser] = useState<UserInfo>();
  const [reason, setReason] = useState("");
  const [done, setDone] = useState<string>();
  const [confirmation, setConfirmation] = useState<Confirmation>();
  const { busy, error, run } = useAction();

  const load = useCallback(async () => setUser(await twitch.userInfo(login)), [login]);
  useEffect(() => {
    void run(load);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- run лише змінює стан
  }, [load]);

  if (!user) return error ? <ErrorNote>{error}</ErrorNote> : <p className="text-muted">Завантаження…</p>;

  const { id, name } = user;
  const finish = async (command: Promise<void>, message: string) => {
    setDone(undefined);
    await command;
    setDone(message);
    await load();
  };
  const act = (command: () => Promise<void>, message: string) => () => void run(() => finish(command(), message));
  const ask = (title: string, text: string, action: string, command: () => Promise<void>, message: string) => () =>
    setConfirmation({ title, text, action, run: () => finish(command(), message) });
  const why = reason.trim() || undefined;

  return (
    <div className="grid gap-4">
      <div>
        <p className="text-base font-semibold select-text">{name}</p>
        <ul className="mt-1 grid gap-1 text-muted">
          <li>Акаунт створено {date(user.createdAt)}</li>
          {id !== ownId && <li>{user.followsSince ? `Стежить за каналом з ${date(user.followsSince)}` : "Не стежить за каналом"}</li>}
          {user.isModerator && <li>Модератор каналу</li>}
          {user.isVip && <li>VIP</li>}
          {user.isBanned && (
            <li className="text-danger">
              {user.bannedUntil ? `Тайм-аут до ${new Date(user.bannedUntil).toLocaleString("uk-UA")}` : "Заблоковано назавжди"}
            </li>
          )}
        </ul>
      </div>
      {error && <ErrorNote>{error}</ErrorNote>}
      {done && <p role="status" className="text-good">{done}</p>}
      {id === ownId ? <p className="text-muted">Це ваш акаунт.</p> : (
        <>
          <label className="grid gap-2">
            <span>Причина</span>
            <input
              value={reason} maxLength={MAX_REASON} placeholder="Потрібна для попередження"
              onChange={(e) => setReason(e.target.value)} className={inputClass}
            />
          </label>
          <div className="grid gap-2">
            <h3>Тайм-аут</h3>
            <div className="flex flex-wrap gap-2">
              {TIMEOUTS.map(({ label, seconds }) => (
                <Button
                  key={seconds} look="danger" disabled={busy}
                  onClick={act(() => twitch.ban(id, seconds, why), `Тайм-аут на ${label} діє`)}
                >
                  {label}
                </Button>
              ))}
            </div>
          </div>
          <div className="flex flex-wrap gap-2 border-t border-line pt-4">
            {user.isBanned && (
              <Button disabled={busy} onClick={act(() => twitch.unban(id), "Обмеження знято")}>
                {user.bannedUntil ? "Зняти тайм-аут" : "Розблокувати"}
              </Button>
            )}
            {(!user.isBanned || user.bannedUntil) && (
              <Button look="danger" disabled={busy} onClick={ask(`Заблокувати ${name}?`, "Користувач не зможе писати в чат, доки ви його не розблокуєте.", "Заблокувати", () => twitch.ban(id, undefined, why), "Користувача заблоковано")}>
                Заблокувати
              </Button>
            )}
            <Button disabled={busy || !why} title={why ? undefined : "Спершу вкажіть причину"} onClick={act(() => twitch.warn(id, reason), "Попередження надіслано")}>
              Попередити
            </Button>
            <Button disabled={busy} onClick={act(() => twitch.setSuspicion(id, "active_monitoring"), "Повідомлення позначено для модераторів")}>
              Стежити
            </Button>
            <Button disabled={busy} onClick={act(() => twitch.setSuspicion(id, "restricted"), "Повідомлення бачать лише модератори")}>
              Обмежити
            </Button>
            <Button disabled={busy} onClick={act(() => twitch.setSuspicion(id, null), "Позначку знято")}>
              Зняти позначку
            </Button>
          </div>
          <div className="flex flex-wrap gap-2 border-t border-line pt-4">
            {user.isModerator ? (
              <Button disabled={busy} onClick={ask(`Зняти ${name} з модераторів?`, "Права модератора зникнуть одразу.", "Зняти", () => twitch.setModerator(id, false), "Права модератора знято")}>
                Зняти модератора
              </Button>
            ) : (
              <>
                <Button disabled={busy} onClick={ask(`Призначити ${name} модератором?`, "Модератор зможе видаляти повідомлення та блокувати глядачів.", "Призначити", () => twitch.setModerator(id, true), "Модератора призначено")}>
                  Зробити модератором
                </Button>
                <Button disabled={busy} onClick={act(() => twitch.setVip(id, !user.isVip), user.isVip ? "VIP знято" : "VIP надано")}>
                  {user.isVip ? "Зняти VIP" : "Надати VIP"}
                </Button>
              </>
            )}
            <Button disabled={busy} onClick={act(() => twitch.shoutout(id), "Канал порекомендовано в чаті")}>
              Порекомендувати канал
            </Button>
          </div>
        </>
      )}
      {confirmation && <ConfirmDialog request={confirmation} onClose={() => setConfirmation(undefined)} />}
    </div>
  );
}
