import { useState } from "react";
import { youtube, type ChatMessage } from "../lib/api";
import { Button, ConfirmDialog, ErrorNote, useAction, type Confirmation } from "./ui";

const TIMEOUTS = [
  { label: "1 хв", seconds: 60 },
  { label: "5 хв", seconds: 300 },
  { label: "10 хв", seconds: 600 },
  { label: "1 год", seconds: 3600 },
  { label: "24 год", seconds: 86_400 },
];

/** Дії модерації, які дозволяє API YouTube. */
export function YoutubeUser({ author }: { author: ChatMessage["author"] }) {
  const { id, name } = author;
  const [done, setDone] = useState<string>();
  const [confirmation, setConfirmation] = useState<Confirmation>();
  const { busy, error, run } = useAction();
  const finish = async (command: Promise<void>, message: string) => {
    setDone(undefined);
    await command;
    setDone(message);
  };
  const ask = (title: string, text: string, action: string, command: () => Promise<void>, message: string) => () =>
    setConfirmation({ title, text, action, run: () => finish(command(), message) });

  return (
    <div className="grid gap-4">
      <p className="text-base font-semibold select-text">{name}</p>
      {error && <ErrorNote>{error}</ErrorNote>}
      {done && <p role="status" className="text-good">{done}</p>}
      {author.isOwner ? <p className="text-muted">Це власник каналу.</p> : (
        <>
          <div className="grid gap-2">
            <h3>Тайм-аут</h3>
            <div className="flex flex-wrap gap-2">
              {TIMEOUTS.map(({ label, seconds }) => (
                <Button
                  key={seconds} look="danger" disabled={busy}
                  onClick={() => void run(() => finish(youtube.ban(id, seconds), `Тайм-аут на ${label} діє`))}
                >
                  {label}
                </Button>
              ))}
            </div>
          </div>
          <div className="flex flex-wrap gap-2 border-t border-line pt-4">
            <Button look="danger" disabled={busy} onClick={ask(`Заблокувати ${name}?`, "Користувач не зможе писати в чат каналу.", "Заблокувати", () => youtube.ban(id), "Користувача заблоковано")}>
              Заблокувати
            </Button>
            <Button disabled={busy} onClick={() => void run(() => finish(youtube.unban(id), "Обмеження знято"))}>
              Розблокувати
            </Button>
            {author.isModerator ? (
              <Button disabled={busy} onClick={ask(`Зняти ${name} з модераторів?`, "Права модератора зникнуть одразу.", "Зняти", () => youtube.setModerator(id, false), "Права модератора знято")}>
                Зняти модератора
              </Button>
            ) : (
              <Button disabled={busy} onClick={ask(`Призначити ${name} модератором?`, "Модератор зможе видаляти повідомлення та блокувати глядачів.", "Призначити", () => youtube.setModerator(id, true), "Модератора призначено")}>
                Зробити модератором
              </Button>
            )}
          </div>
          <p className="text-muted">Розблокувати тут можна лише тих, кого заблоковано в цій програмі після її запуску.</p>
        </>
      )}
      {confirmation && <ConfirmDialog request={confirmation} onClose={() => setConfirmation(undefined)} />}
    </div>
  );
}
