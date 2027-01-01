import { listen } from "@tauri-apps/api/event";
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { api, errorText, twitch, type AppEvent, type Feed, type TwitchStatus, type TwitchView } from "./api";
import { applyEvent, mergeFeed } from "./feed";

interface Live {
  feed: Feed;
  view?: TwitchView;
  error?: string;
  refresh: () => Promise<void>;
  /** Прибирає затримане повідомлення одразу після рішення. */
  resolved: (id: string) => void;
}

const LiveContext = createContext<Live | null>(null);

export function useLive(): Live {
  const live = useContext(LiveContext);
  if (!live) throw new Error("LiveProvider is missing");
  return live;
}

export function LiveProvider({ children }: { children: ReactNode }) {
  const [feed, setFeed] = useState<Feed>({ messages: [], events: [], held: [] });
  const [view, setView] = useState<TwitchView>();
  const [error, setError] = useState<string>();

  const refresh = useCallback(async () => {
    try {
      setView(await twitch.view());
    } catch (e) {
      setError(errorText(e));
    }
  }, []);

  useEffect(() => {
    let active = true;
    let pending: AppEvent[] | null = [];
    const stops = [
      listen<AppEvent>("app-event", ({ payload }) => {
        if (pending) pending.push(payload);
        else if (active) setFeed((f) => applyEvent(f, payload));
      }),
      listen<TwitchStatus>("twitch-status", () => void refresh()),
    ];
    void (async () => {
      try {
        // Спершу підписка, потім історія: так між ними нічого не губиться.
        await Promise.all(stops);
        const history = await api.getFeed();
        if (active) setFeed(mergeFeed(history, pending ?? []));
      } catch (e) {
        if (active) setError(errorText(e));
      } finally {
        pending = null;
      }
      if (active) await refresh();
    })();
    return () => {
      active = false;
      for (const stop of stops) void stop.then((f) => f(), () => {});
    };
  }, [refresh]);

  const resolved = useCallback(
    (id: string) => setFeed((f) => applyEvent(f, { type: "held_resolved", data: id })), [],
  );
  const live = useMemo(
    () => ({ feed, view, error, refresh, resolved }), [feed, view, error, refresh, resolved],
  );
  return <LiveContext value={live}>{children}</LiveContext>;
}
