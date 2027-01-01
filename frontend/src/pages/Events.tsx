import { NeedPlatform } from "../components/NeedPlatform";
import { PlatformIcon } from "../components/PlatformIcon";
import { describeEvent, time } from "../lib/format";
import { useLive } from "../lib/live";

export function Events() {
  const { feed } = useLive();
  return (
    <div className="grid max-w-3xl gap-3">
      <NeedPlatform />
      {feed.events.length === 0 ? (
        <p className="rounded-lg border border-line bg-panel p-4 text-muted">
          Тут з'являться фоловери, підписки, подарунки, Bits, рейди, а з YouTube Super Chat і спонсори.
        </p>
      ) : (
        <ul className="divide-y divide-line rounded-lg border border-line bg-panel">
          {[...feed.events].reverse().map((e) => {
            const { who, what } = describeEvent(e);
            return (
              <li key={e.id} className="flex gap-4 px-4 py-3">
                <time className="w-10 shrink-0 text-muted tabular-nums">{time(e.receivedAt)}</time>
                <div className="min-w-0 wrap-anywhere select-text">
                  <p><PlatformIcon platform={e.platform} /> <b className="text-accent">{who}</b> {what}</p>
                  {e.message && <p className="mt-0.5 text-muted">{e.message}</p>}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
