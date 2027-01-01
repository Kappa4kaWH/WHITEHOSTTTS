import { Volume2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { PlatformIcon } from "../components/PlatformIcon";
import { Button, ErrorNote, inputClass, useAction } from "../components/ui";
import { errorText, tts, viewers, type Viewer } from "../lib/api";
import { count, time } from "../lib/format";

const REFRESH_MS = 3000;
const MAX_SPOKEN = 50;

function Row({ viewer: v, onSaved }: { viewer: Viewer; onSaved: () => Promise<void> }) {
  const saved = v.spoken ?? "";
  const [draft, setDraft] = useState<string>();
  const { busy, error, run } = useAction();
  const text = draft ?? saved;
  const changed = text.trim() !== saved;
  const role = v.isOwner ? "Власник" : v.isModerator ? "Модератор" : v.isSubscriber ? "Підписник" : undefined;

  const save = (spoken: string) => void run(async () => {
    await viewers.setName(v, spoken);
    await onSaved();
    setDraft(undefined);
  });

  return (
    <li className="grid gap-2 px-4 py-3">
      <form
        className="flex flex-wrap items-center gap-3"
        onSubmit={(e) => { e.preventDefault(); save(text); }}
      >
        <div className="min-w-40 flex-1">
          <p className="wrap-anywhere select-text">
            <PlatformIcon platform={v.platform} /> <b>{v.name}</b>
            {role && <span className="text-muted"> · {role}</span>}
          </p>
          <p className="text-muted">
            {v.lastAt === null ? "Ще без повідомлень у цьому сеансі"
              : `${count(v.messages, "повідомлення", "повідомлення", "повідомлень")}, останнє о ${time(v.lastAt)}`}
          </p>
        </div>
        <input
          aria-label={`Ім'я для озвучування: ${v.name}`} placeholder={v.name} value={text} maxLength={MAX_SPOKEN}
          onChange={(e) => setDraft(e.target.value)} className={`${inputClass} w-52`}
        />
        <Button
          title="Прослухати ім'я" aria-label={`Прослухати ім'я: ${v.name}`} disabled={busy}
          onClick={() => void run(() => tts.test(text.trim() || v.name))}
        >
          <Volume2 className="size-5" aria-hidden />
        </Button>
        {changed
          ? <Button type="submit" look="primary" disabled={busy}>Зберегти</Button>
          : <Button disabled={busy || !saved} onClick={() => save("")}>Скинути</Button>}
      </form>
      {error && <ErrorNote>{error}</ErrorNote>}
    </li>
  );
}

export function Viewers() {
  const [list, setList] = useState<Viewer[]>();
  const [error, setError] = useState<string>();
  const [search, setSearch] = useState("");

  const load = useCallback(async () => {
    try {
      setList(await viewers.list());
      setError(undefined);
    } catch (e) {
      setError(errorText(e));
    }
  }, []);
  useEffect(() => {
    void load();
    const timer = window.setInterval(() => { if (!document.hidden) void load(); }, REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [load]);

  const shown = useMemo(() => {
    const needle = search.trim().toLocaleLowerCase("uk");
    return list?.filter((v) => `${v.name} ${v.login} ${v.spoken ?? ""}`.toLocaleLowerCase("uk").includes(needle));
  }, [list, search]);

  return (
    <div className="grid max-w-3xl gap-3">
      <p className="text-muted">
        Тут усі, хто писав у чат після запуску програми. Впишіть ім'я, і озвучування називатиме людину саме так.
      </p>
      <input
        type="search" aria-label="Пошук учасників" placeholder="Пошук" value={search}
        onChange={(e) => setSearch(e.target.value)} className={`${inputClass} w-56`}
      />
      {error && <ErrorNote>{error}</ErrorNote>}
      {shown && (shown.length === 0 ? (
        <p className="rounded-lg border border-line bg-panel p-4 text-muted">
          {list?.length ? "Нікого не знайдено" : "У чат ще ніхто не писав"}
        </p>
      ) : (
        <ul className="divide-y divide-line rounded-lg border border-line bg-panel">
          {shown.map((v) => <Row key={`${v.platform}:${v.id}`} viewer={v} onSaved={load} />)}
        </ul>
      ))}
    </div>
  );
}
