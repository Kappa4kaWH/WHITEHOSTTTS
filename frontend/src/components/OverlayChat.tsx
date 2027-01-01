import { Lock, X } from "lucide-react";
import { useLayoutEffect, useRef } from "react";
import { useFeed } from "../lib/useFeed";
import { useOverlay } from "../lib/useOverlay";
import { PlatformIcon } from "./PlatformIcon";

const VISIBLE = 100;
/** Обведення тексту, щоб він читався і на повністю прозорому фоні. */
const outline = "0 0 2px #000, 0 1px 3px #000, 0 0 5px rgb(0 0 0 / .7)";

/** Вміст віконця чату поверх інших вікон. */
export function OverlayChat() {
  const { feed, error } = useFeed();
  const { settings, error: failed, update } = useOverlay();
  const list = useRef<HTMLUListElement>(null);
  const following = useRef(true);
  const messages = feed.messages.slice(-VISIBLE);

  useLayoutEffect(() => {
    if (following.current && list.current) list.current.scrollTop = list.current.scrollHeight;
  }, [messages.at(-1)?.id, settings?.fontSize, settings?.locked]);

  if (!settings) return failed ? <p className="p-3 text-danger">{failed}</p> : null;
  const { locked, opacity, fontSize } = settings;
  const problem = error ?? failed;

  return (
    <div
      className={`flex h-full flex-col overflow-hidden rounded-lg border ${locked ? "border-transparent" : "border-accent/70"}`}
      style={{ backgroundColor: `rgb(14 17 22 / ${opacity / 100})`, fontSize, textShadow: outline }}
    >
      {!locked && (
        <div data-tauri-drag-region className="flex shrink-0 cursor-move items-center gap-1 bg-panel px-3 py-1 text-sm">
          <span data-tauri-drag-region className="flex-1 truncate text-muted">Перетягніть, щоб пересунути</span>
          <button
            type="button" title="Зафіксувати" aria-label="Зафіксувати" onClick={() => update({ locked: true })}
            className="rounded p-1.5 text-muted hover:bg-line hover:text-ink"
          >
            <Lock className="size-4" aria-hidden />
          </button>
          <button
            type="button" title="Сховати" aria-label="Сховати" onClick={() => update({ open: false })}
            className="rounded p-1.5 text-muted hover:bg-line hover:text-ink"
          >
            <X className="size-4" aria-hidden />
          </button>
        </div>
      )}
      {problem && <p role="alert" className="px-3 py-1 text-danger">{problem}</p>}
      <ul
        ref={list} aria-label="Повідомлення"
        className="min-h-0 flex-1 overflow-y-auto px-3 py-2 leading-snug [scrollbar-width:none]"
        onScroll={({ currentTarget: l }) => { following.current = l.scrollHeight - l.scrollTop - l.clientHeight < 40; }}
      >
        {messages.map((m) => (
          <li key={m.id} className="py-0.5 wrap-anywhere">
            <PlatformIcon platform={m.platform} />{" "}
            <b className={m.author.isOwner || m.author.isModerator ? "text-accent" : ""}>{m.author.name}</b>: {m.text}
          </li>
        ))}
        {messages.length === 0 && !locked && <li className="text-muted">Тут з'являтимуться повідомлення чату</li>}
      </ul>
    </div>
  );
}
