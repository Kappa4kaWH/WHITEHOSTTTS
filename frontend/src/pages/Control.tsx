import { useEffect, useState } from "react";
import { X } from "lucide-react";
import { Modes } from "../components/Modes";
import { NeedTwitch } from "../components/NeedTwitch";
import { Button, ErrorNote, Panel, inputClass, useAction } from "../components/ui";
import { UserCard } from "../components/UserCard";
import { twitch, type BlockedTerm } from "../lib/api";
import { useLive } from "../lib/live";

function Users({ ownId }: { ownId: string }) {
  const [login, setLogin] = useState("");
  const [search, setSearch] = useState<{ login: string; attempt: number }>();
  return (
    <Panel title="Користувач">
      <form
        className="flex gap-2 p-4"
        onSubmit={(e) => { e.preventDefault(); setSearch((s) => ({ login, attempt: (s?.attempt ?? 0) + 1 })); }}
      >
        <input
          aria-label="Логін користувача" placeholder="Логін у Twitch" value={login}
          onChange={(e) => setLogin(e.target.value)} className={`${inputClass} flex-1`}
        />
        <Button type="submit" disabled={!login.trim()}>Знайти</Button>
      </form>
      {search && (
        <div className="border-t border-line p-4">
          <UserCard key={search.attempt} login={search.login} ownId={ownId} />
        </div>
      )}
    </Panel>
  );
}

function BlockedTerms() {
  const [terms, setTerms] = useState<BlockedTerm[]>();
  const [text, setText] = useState("");
  const { busy, error, run } = useAction();
  const load = async () => setTerms(await twitch.blockedTerms());
  useEffect(() => {
    void run(load);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- лише під час відкриття
  }, []);
  return (
    <Panel title="Заборонені слова Twitch">
      <form
        className="flex gap-2 p-4"
        onSubmit={(e) => {
          e.preventDefault();
          void run(async () => { await twitch.addBlockedTerm(text); setText(""); await load(); });
        }}
      >
        <input
          aria-label="Нове заборонене слово" placeholder="Слово або фраза, від 2 символів" value={text}
          maxLength={500} onChange={(e) => setText(e.target.value)} className={`${inputClass} flex-1`}
        />
        <Button type="submit" disabled={busy || text.trim().length < 2}>Додати</Button>
      </form>
      {error && <div className="px-4 pb-4"><ErrorNote>{error}</ErrorNote></div>}
      {terms && (
        <ul className="flex flex-wrap gap-2 px-4 pb-4">
          {terms.length === 0 && <li className="text-muted">Список порожній</li>}
          {terms.map((term) => (
            <li key={term.id} className="flex items-center gap-1 rounded-md border border-line bg-raised py-1 pr-1 pl-3">
              <span className="wrap-anywhere">{term.text}</span>
              <button
                type="button" aria-label={`Прибрати «${term.text}»`} disabled={busy}
                className="rounded p-1 text-muted hover:bg-line hover:text-ink"
                onClick={() => void run(async () => { await twitch.removeBlockedTerm(term.id); await load(); })}
              >
                <X className="size-4" aria-hidden />
              </button>
            </li>
          ))}
        </ul>
      )}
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
      <Panel title="Режими чату"><Modes /></Panel>
      <BlockedTerms />
    </div>
  );
}
