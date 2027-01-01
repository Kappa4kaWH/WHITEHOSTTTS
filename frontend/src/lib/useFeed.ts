import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { api, errorText, type AppEvent, type Feed } from "./api";
import { applyEvent, mergeFeed } from "./feed";

/** Історія з ядра та все, що надходить після неї. */
export function useFeed() {
  const [feed, setFeed] = useState<Feed>({ messages: [], events: [], held: [] });
  const [error, setError] = useState<string>();

  useEffect(() => {
    let active = true;
    let pending: AppEvent[] | null = [];
    const stop = listen<AppEvent>("app-event", ({ payload }) => {
      if (pending) pending.push(payload);
      else if (active) setFeed((f) => applyEvent(f, payload));
    });
    void (async () => {
      try {
        // Спершу підписка, потім історія: так між ними нічого не губиться.
        await stop;
        const history = await api.getFeed();
        if (active) setFeed(mergeFeed(history, pending ?? []));
      } catch (e) {
        if (active) setError(errorText(e));
      } finally {
        pending = null;
      }
    })();
    return () => {
      active = false;
      void stop.then((f) => f(), () => {});
    };
  }, []);

  const apply = useCallback((event: AppEvent) => setFeed((f) => applyEvent(f, event)), []);
  return { feed, error, apply };
}
