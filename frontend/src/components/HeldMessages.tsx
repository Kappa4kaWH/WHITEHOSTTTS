import { twitch } from "../lib/api";
import { useLive } from "../lib/live";
import { Button, ErrorNote, useAction } from "./ui";

const reasons: Record<string, string> = {
  automod: "AutoMod вважає текст образливим",
  blocked_term: "Є заборонене слово",
  blocked_link: "Є заборонене посилання",
};

/** Повідомлення, які AutoMod затримав до рішення модератора. */
export function HeldMessages() {
  const { feed, resolved } = useLive();
  const { busy, error, run } = useAction();
  if (!feed.held.length) return error ? <ErrorNote>{error}</ErrorNote> : null;
  const decide = (id: string, allow: boolean) => void run(async () => {
    await twitch.resolveHeld(id, allow);
    resolved(id);
  });
  return (
    <section aria-label="Затримані повідомлення" className="max-h-48 shrink-0 overflow-y-auto rounded-lg border border-line bg-panel">
      {error && <div className="p-3"><ErrorNote>{error}</ErrorNote></div>}
      <ul className="divide-y divide-line">
        {feed.held.map((m) => (
          <li key={m.id} className="flex items-center gap-3 px-4 py-2">
            <div className="min-w-0 flex-1 wrap-anywhere">
              <p><b>{m.userName}</b>: {m.text}</p>
              <p className="text-muted">{reasons[m.reason] ?? "Twitch затримав повідомлення"}</p>
            </div>
            <Button disabled={busy} onClick={() => decide(m.id, true)}>Дозволити</Button>
            <Button look="danger" disabled={busy} onClick={() => decide(m.id, false)}>Відхилити</Button>
          </li>
        ))}
      </ul>
    </section>
  );
}
