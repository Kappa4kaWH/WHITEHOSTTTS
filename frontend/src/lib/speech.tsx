import { listen } from "@tauri-apps/api/event";
import { createContext, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { errorText, tts, type TtsSettings, type TtsStatus } from "./api";

const SAVE_DELAY = 300;

interface Speech {
  settings?: TtsSettings;
  status?: TtsStatus;
  error?: string;
  update: (patch: Partial<TtsSettings>) => void;
}

const SpeechContext = createContext<Speech | null>(null);

export function useSpeech(): Speech {
  const speech = useContext(SpeechContext);
  if (!speech) throw new Error("SpeechProvider is missing");
  return speech;
}

export function SpeechProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<TtsSettings>();
  const [status, setStatus] = useState<TtsStatus>();
  const [error, setError] = useState<string>();
  const latest = useRef<TtsSettings>(undefined);
  const timer = useRef<number>(undefined);

  useEffect(() => {
    const failed = (e: unknown) => setError(errorText(e));
    const stop = listen<TtsStatus>("tts-status", ({ payload }) => setStatus(payload));
    stop.then(() => tts.view()).then((view) => {
      latest.current = view.settings;
      setSettings(view.settings);
      setStatus(view.status);
    }).catch(failed);
    return () => void stop.then((f) => f(), () => {});
  }, []);

  const speech = useMemo(() => ({
    settings, status, error,
    update(patch: Partial<TtsSettings>) {
      if (!latest.current) return;
      const next = { ...latest.current, ...patch };
      latest.current = next;
      setSettings(next);
      // Повзунок надсилає десятки змін за секунду, зберігаємо останню.
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => {
        tts.save(next).then(() => setError(undefined), (e: unknown) => setError(errorText(e)));
      }, SAVE_DELAY);
    },
  }), [settings, status, error]);
  return <SpeechContext value={speech}>{children}</SpeechContext>;
}
