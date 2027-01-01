import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { errorText, overlay, type OverlaySettings } from "./api";

const SAVE_DELAY = 50;

/** Налаштування віконця чату. Змінювати їх можуть обидва вікна й меню в треї. */
export function useOverlay() {
  const [settings, setSettings] = useState<OverlaySettings>();
  const [error, setError] = useState<string>();
  const latest = useRef<OverlaySettings>(undefined);
  const timer = useRef<number>(undefined);

  useEffect(() => {
    const show = (s: OverlaySettings) => {
      // Поки повзунок рухають, відповідь на попередню зміну не повинна його смикати.
      if (timer.current !== undefined) return;
      latest.current = s;
      setSettings(s);
    };
    const failed = (e: unknown) => setError(errorText(e));
    const stop = listen<OverlaySettings>("overlay-settings", ({ payload }) => show(payload));
    stop.then(() => overlay.view()).then(show).catch(failed);
    return () => void stop.then((f) => f(), () => {});
  }, []);

  function update(patch: Partial<OverlaySettings>) {
    if (!latest.current) return;
    latest.current = { ...latest.current, ...patch };
    setSettings(latest.current);
    setError(undefined);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      timer.current = undefined;
      if (latest.current) overlay.save(latest.current).catch((e: unknown) => setError(errorText(e)));
    }, SAVE_DELAY);
  }

  return { settings, error, update };
}
