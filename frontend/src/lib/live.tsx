import { listen } from "@tauri-apps/api/event";
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { errorText, twitch, youtube as youtubeApi, type Feed, type TwitchView, type YoutubeView } from "./api";
import { useFeed } from "./useFeed";

interface Live {
  feed: Feed;
  /** Стан Twitch. */
  view?: TwitchView;
  youtube?: YoutubeView;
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
  const { feed, error: feedError, apply } = useFeed();
  const [view, setView] = useState<TwitchView>();
  const [youtube, setYoutube] = useState<YoutubeView>();
  const [error, setError] = useState<string>();

  const refresh = useCallback(async () => {
    try {
      const [t, y] = await Promise.all([twitch.view(), youtubeApi.view()]);
      setView(t);
      setYoutube(y);
    } catch (e) {
      setError(errorText(e));
    }
  }, []);

  useEffect(() => {
    const stops = ["twitch-status", "youtube-status"].map((name) => listen(name, () => void refresh()));
    Promise.all(stops).then(refresh, (e: unknown) => setError(errorText(e)));
    return () => {
      for (const stop of stops) void stop.then((f) => f(), () => {});
    };
  }, [refresh]);

  const resolved = useCallback((id: string) => apply({ type: "held_resolved", data: id }), [apply]);
  const live = useMemo(
    () => ({ feed, view, youtube, error: error ?? feedError, refresh, resolved }),
    [feed, view, youtube, error, feedError, refresh, resolved],
  );
  return <LiveContext value={live}>{children}</LiveContext>;
}
