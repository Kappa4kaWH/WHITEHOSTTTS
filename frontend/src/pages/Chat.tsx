import {
  Ban, Clock, CornerUpLeft, Megaphone, Pin, Trash2, UserCog, X, type LucideIcon,
} from "lucide-react";
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { HeldMessages } from "../components/HeldMessages";
import { Modes } from "../components/Modes";
import { NeedTwitch } from "../components/NeedTwitch";
import { SpeechBar } from "../components/SpeechBar";
import { Button, ConfirmDialog, Dialog, ErrorNote, inputClass, useAction, type Confirmation } from "../components/ui";
import { UserCard } from "../components/UserCard";
import { twitch, type AnnouncementColor, type ChatMessage, type Pinned } from "../lib/api";
import { time } from "../lib/format";
import { useLive } from "../lib/live";

const TIMEOUT_SECONDS = 600;
const MAX_LENGTH = 500;
const PIN_REFRESH = 30_000;

const pinTimes = [
  { label: "До кінця стріму", seconds: undefined },
  { label: "5 хвилин", seconds: 300 },
  { label: "30 хвилин", seconds: 1800 },
];
const colors: { id: AnnouncementColor; name: string }[] = [
  { id: "primary", name: "Колір каналу" }, { id: "blue", name: "Синій" }, { id: "green", name: "Зелений" },
  { id: "orange", name: "Помаранчевий" }, { id: "purple", name: "Фіолетовий" },
];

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
  onPin: (m: ChatMessage) => void;
  onUser: (login: string) => void;
  onConfirm: (c: Confirmation) => void;
}

const Row = memo(function Row({ message: m, canAct, onReply, onDelete, onPin, onUser, onConfirm }: RowProps) {
  const { author } = m;
  const role = author.isOwner ? "Власник" : author.isModerator ? "Модератор" : undefined;
  return (
    <li className={`flex gap-3 border-l-2 px-4 py-1.5 [contain-intrinsic-size:auto_32px] [content-visibility:auto] hover:bg-raised ${role ? "border-accent" : "border-transparent"}`}>
      <time className="w-10 shrink-0 text-muted tabular-nums">{time(m.receivedAt)}</time>
      <p className="min-w-0 flex-1 wrap-anywhere select-text">
        {m.replyTo && <span className="block text-muted">Відповідь для {m.replyTo}</span>}
        {canAct ? (
          <button
            type="button" title="Дані та модерація" onClick={() => onUser(author.login)}
            className={`font-bold hover:underline ${role ? "text-accent" : ""}`}
          >
            {author.name}
          </button>
        ) : <b className={role ? "text-accent" : ""}>{author.name}</b>}
        {role && <span className="text-muted"> · {role}</span>}
        {author.isSubscriber && !role && <span className="text-muted"> · Підписник</span>}
        {": "}{m.text}
      </p>
      {canAct && (
        <span className="-my-1 flex shrink-0 self-start">
          <IconButton label="Відповісти" icon={CornerUpLeft} onClick={() => onReply(m)} />
          <IconButton label="Закріпити" icon={Pin} onClick={() => onPin(m)} />
          {!author.isOwner && (
            <>
              {/* Twitch не дозволяє видаляти повідомлення модераторів. */}
              {!author.isModerator && <IconButton label="Видалити повідомлення" icon={Trash2} onClick={() => onDelete(m)} />}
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
              <IconButton label="Усі дії з користувачем" icon={UserCog} onClick={() => onUser(author.login)} />
            </>
          )}
        </span>
      )}
    </li>
  );
});

export function Chat() {
  const { feed, view } = useLive();
  const account = view?.status.state === "connected" ? view.status.account : undefined;
  const connected = account !== undefined;
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [text, setText] = useState("");
  const [reply, setReply] = useState<ChatMessage>();
  const [confirmation, setConfirmation] = useState<Confirmation>();
  const [pinned, setPinned] = useState<Pinned | null>(null);
  const [pinning, setPinning] = useState<ChatMessage>();
  const [user, setUser] = useState<string>();
  const [modes, setModes] = useState(false);
  const [color, setColor] = useState<AnnouncementColor>();
  const { busy, error, run } = useAction();
  const list = useRef<HTMLUListElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [following, setFollowing] = useState(true);

  // Закріпити може й інший модератор, а сповіщень про це Twitch не надсилає.
  const loadPinned = useCallback(async () => setPinned(await twitch.pinned()), []);
  useEffect(() => {
    if (!connected) return setPinned(null);
    const refresh = () => loadPinned().catch(() => {});
    void refresh();
    const timer = window.setInterval(refresh, PIN_REFRESH);
    return () => window.clearInterval(timer);
  }, [connected, loadPinned]);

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
    onReply: (m: ChatMessage) => { setReply(m); setColor(undefined); input.current?.focus(); },
    onDelete: (m: ChatMessage) => void run(() => twitch.deleteMessage(m.id)),
    onPin: setPinning,
    onUser: setUser,
    onConfirm: setConfirmation,
  // eslint-disable-next-line react-hooks/exhaustive-deps -- run лише змінює стан
  }), []);

  async function send() {
    if (await run(() => color ? twitch.announce(text, color) : twitch.send(text, reply?.id))) {
      setText("");
      setReply(undefined);
      setColor(undefined);
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      {view && !connected && <NeedTwitch />}
      <SpeechBar />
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
        {connected && (
          <div className="ml-auto flex gap-2">
            <Button onClick={() => setModes(true)}>Режими чату</Button>
            <Button
              look="danger"
              onClick={() => setConfirmation({
                title: "Очистити весь чат?", text: "Повідомлення зникнуть для всіх глядачів. Повернути їх не можна.",
                action: "Очистити", run: twitch.clearChat,
              })}
            >
              Очистити чат
            </Button>
          </div>
        )}
      </div>
      {pinned && (
        <div className="flex items-center gap-3 rounded-lg border border-accent/50 bg-panel px-4 py-2">
          <Pin className="size-4 shrink-0 text-accent" aria-hidden />
          <p className="min-w-0 flex-1 wrap-anywhere"><b>{pinned.author}</b>: {pinned.text}</p>
          {pinned.endsAt && <span className="text-muted">до {time(Date.parse(pinned.endsAt))}</span>}
          <Button disabled={busy} onClick={() => void run(async () => { await twitch.unpin(pinned.id); await loadPinned(); })}>
            Відкріпити
          </Button>
        </div>
      )}
      {connected && <HeldMessages />}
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
        {color && (
          <label className="flex items-center gap-2 text-muted">
            Колір оголошення
            <select value={color} className={inputClass} onChange={(e) => setColor(e.target.value as AnnouncementColor)}>
              {colors.map(({ id, name }) => <option key={id} value={id}>{name}</option>)}
            </select>
          </label>
        )}
        <div className="flex gap-2">
          <Button
            aria-pressed={color !== undefined} disabled={!connected} title="Виділити повідомлення як оголошення"
            className="flex items-center gap-2 aria-pressed:border-accent aria-pressed:text-accent"
            onClick={() => { setColor(color ? undefined : "primary"); setReply(undefined); }}
          >
            <Megaphone className="size-4" aria-hidden />Оголошення
          </Button>
          <input
            ref={input} aria-label="Повідомлення в чат" placeholder={color ? "Текст оголошення" : "Написати в чат"} value={text}
            maxLength={MAX_LENGTH} disabled={!connected}
            onChange={(e) => setText(e.target.value)} className={`${inputClass} flex-1`}
          />
          <Button type="submit" look="primary" disabled={!connected || busy || !text.trim()}>Надіслати</Button>
        </div>
      </form>
      {pinning && (
        <Dialog title="Закріпити повідомлення" onClose={() => setPinning(undefined)}>
          <p className="mt-2 mb-4 wrap-anywhere text-muted">{pinning.author.name}: {pinning.text}</p>
          {error && <div className="mb-4"><ErrorNote>{error}</ErrorNote></div>}
          <div className="flex flex-wrap gap-2">
            {pinTimes.map(({ label, seconds }) => (
              <Button
                key={label} disabled={busy}
                onClick={async () => {
                  if (await run(() => twitch.pin(pinning.id, seconds))) {
                    setPinning(undefined);
                    void run(loadPinned);
                  }
                }}
              >
                {label}
              </Button>
            ))}
          </div>
        </Dialog>
      )}
      {user && account && (
        <Dialog wide title="Модерація користувача" onClose={() => setUser(undefined)}>
          <div className="mt-4"><UserCard login={user} ownId={account.id} /></div>
          <div className="mt-5 flex justify-end"><Button onClick={() => setUser(undefined)}>Закрити</Button></div>
        </Dialog>
      )}
      {modes && (
        <Dialog wide title="Режими чату" onClose={() => setModes(false)}>
          <div className="-mx-4 mt-2"><Modes /></div>
          <div className="mt-3 flex justify-end"><Button onClick={() => setModes(false)}>Закрити</Button></div>
        </Dialog>
      )}
      {confirmation && <ConfirmDialog request={confirmation} onClose={() => setConfirmation(undefined)} />}
    </div>
  );
}
