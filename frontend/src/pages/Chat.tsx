import { Ban, Clock, CornerUpLeft, Trash2, X, type LucideIcon } from "lucide-react";
import { memo, useLayoutEffect, useMemo, useRef, useState } from "react";
import { NeedTwitch } from "../components/NeedTwitch";
import { Button, ConfirmDialog, ErrorNote, inputClass, useAction, type Confirmation } from "../components/ui";
import { twitch, type ChatMessage } from "../lib/api";
import { time } from "../lib/format";
import { useLive } from "../lib/live";

const TIMEOUT_SECONDS = 600;
const MAX_LENGTH = 500;

type Filter = "all" | "team" | "subscribers";
const filters: { id: Filter; label: string; match: (a: ChatMessage["author"]) => boolean }[] = [
  { id: "all", label: "Усі", match: () => true },
  { id: "team", label: "Власник і модератори", match: (a) => a.isOwner || a.isModerator },
  { id: "subscribers", label: "Підписники", match: (a) => a.isSubscriber },
];

function IconButton({ label, icon: Icon, onClick }: { label: string; icon: LucideIcon; onClick: () => void }) {
  return (
    <button
      type="button" title={label} aria-label={label} onClick={onClick}
      className="rounded p-1.5 text-muted hover:bg-line hover:text-ink"
    >
      <Icon className="size-4" aria-hidden />
    </button>
  );
}

interface RowProps {
  message: ChatMessage;
  canAct: boolean;
  onReply: (m: ChatMessage) => void;
  onDelete: (m: ChatMessage) => void;
  onConfirm: (c: Confirmation) => void;
}

const Row = memo(function Row({ message: m, canAct, onReply, onDelete, onConfirm }: RowProps) {
  const { author } = m;
  const role = author.isOwner ? "Власник" : author.isModerator ? "Модератор" : undefined;
  return (
    <li className={`group flex gap-3 border-l-2 px-4 py-1.5 [contain-intrinsic-size:auto_32px] [content-visibility:auto] hover:bg-raised ${role ? "border-accent" : "border-transparent"}`}>
      <time className="w-10 shrink-0 text-muted tabular-nums">{time(m.receivedAt)}</time>
      <p className="min-w-0 flex-1 wrap-anywhere select-text">
        {m.replyTo && <span className="block text-muted">Відповідь для {m.replyTo}</span>}
        <b className={role ? "text-accent" : ""}>{author.name}</b>
        {role && <span className="text-muted"> · {role}</span>}
        {author.isSubscriber && !role && <span className="text-muted"> · Підписник</span>}
        {": "}{m.text}
      </p>
      {canAct && (
        <span className="-my-1 flex shrink-0 self-start opacity-0 group-focus-within:opacity-100 group-hover:opacity-100">
          <IconButton label="Відповісти" icon={CornerUpLeft} onClick={() => onReply(m)} />
          {!author.isOwner && (
            <>
              <IconButton label="Видалити повідомлення" icon={Trash2} onClick={() => onDelete(m)} />
              <IconButton
                label="Тайм-аут на 10 хвилин" icon={Clock}
                onClick={() => onConfirm({
                  title: `Тайм-аут для ${author.name}?`, text: "10 хвилин без права писати в чат.",
                  action: "Дати тайм-аут", run: () => twitch.ban(author.id, TIMEOUT_SECONDS),
                })}
              />
              <IconButton
                label="Заблокувати" icon={Ban}
                onClick={() => onConfirm({
                  title: `Заблокувати ${author.name}?`, text: "Користувач не зможе писати в чат, доки ви його не розблокуєте.",
                  action: "Заблокувати", run: () => twitch.ban(author.id),
                })}
              />
            </>
          )}
        </span>
      )}
    </li>
  );
});

export function Chat() {
  const { feed, view } = useLive();
  const connected = view?.status.state === "connected";
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [text, setText] = useState("");
  const [reply, setReply] = useState<ChatMessage>();
  const [confirmation, setConfirmation] = useState<Confirmation>();
  const { busy, error, run } = useAction();
  const list = useRef<HTMLUListElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [following, setFollowing] = useState(true);

  const messages = useMemo(() => {
    const needle = search.trim().toLocaleLowerCase("uk");
    const match = filters.find((f) => f.id === filter)?.match ?? (() => true);
    return feed.messages.filter((m) =>
      match(m.author) && (!needle || `${m.author.name} ${m.author.login} ${m.text}`.toLocaleLowerCase("uk").includes(needle)));
  }, [feed.messages, search, filter]);

  useLayoutEffect(() => {
    if (following && list.current) list.current.scrollTop = list.current.scrollHeight;
  }, [messages, following]);

  const actions = useMemo(() => ({
    onReply: (m: ChatMessage) => { setReply(m); input.current?.focus(); },
    onDelete: (m: ChatMessage) => void run(() => twitch.deleteMessage(m.id)),
    onConfirm: setConfirmation,
  // eslint-disable-next-line react-hooks/exhaustive-deps -- run лише змінює стан
  }), []);

  async function send() {
    if (await run(() => twitch.send(text, reply?.id))) {
      setText("");
      setReply(undefined);
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      {view && !connected && <NeedTwitch />}
      <div className="flex flex-wrap gap-2">
        <input
          type="search" aria-label="Пошук у чаті" placeholder="Пошук" value={search}
          onChange={(e) => setSearch(e.target.value)} className={`${inputClass} w-56`}
        />
        <select
          aria-label="Фільтр" value={filter} className={inputClass}
          onChange={(e) => setFilter(e.target.value as Filter)}
        >
          {filters.map((f) => <option key={f.id} value={f.id}>{f.label}</option>)}
        </select>
      </div>
      <div className="relative min-h-0 flex-1 rounded-lg border border-line bg-panel">
        <ul
          ref={list} aria-label="Повідомлення" className="h-full overflow-y-auto py-2"
          onScroll={({ currentTarget: l }) => setFollowing(l.scrollHeight - l.scrollTop - l.clientHeight < 40)}
        >
          {messages.map((m) => <Row key={m.id} message={m} canAct={connected} {...actions} />)}
        </ul>
        {messages.length === 0 && (
          <p className="pointer-events-none absolute inset-0 grid place-content-center text-muted">
            {feed.messages.length ? "Нічого не знайдено" : "Повідомлень ще немає"}
          </p>
        )}
        {!following && (
          <Button look="primary" className="absolute bottom-3 left-1/2 -translate-x-1/2" onClick={() => setFollowing(true)}>
            До нових повідомлень
          </Button>
        )}
      </div>
      {error && <ErrorNote>{error}</ErrorNote>}
      <form className="grid gap-2" onSubmit={(e) => { e.preventDefault(); void send(); }}>
        {reply && (
          <p className="flex items-center gap-2 text-muted">
            <span className="truncate">Відповідь для {reply.author.name}: {reply.text}</span>
            <IconButton label="Скасувати відповідь" icon={X} onClick={() => setReply(undefined)} />
          </p>
        )}
        <div className="flex gap-2">
          <input
            ref={input} aria-label="Повідомлення в чат" placeholder="Написати в чат" value={text}
            maxLength={MAX_LENGTH} disabled={!connected}
            onChange={(e) => setText(e.target.value)} className={`${inputClass} flex-1`}
          />
          <Button type="submit" look="primary" disabled={!connected || busy || !text.trim()}>Надіслати</Button>
        </div>
      </form>
      {confirmation && <ConfirmDialog request={confirmation} onClose={() => setConfirmation(undefined)} />}
    </div>
  );
}
