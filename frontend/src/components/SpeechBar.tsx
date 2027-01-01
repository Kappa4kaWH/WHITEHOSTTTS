import { Pause, Play, SkipForward, Trash2 } from "lucide-react";
import { tts } from "../lib/api";
import { useSpeech } from "../lib/speech";
import { Button, ErrorNote, StatusText, useAction } from "./ui";

/** Стан озвучування та керування чергою. */
export function SpeechBar() {
  const { status, error: settingsError } = useSpeech();
  const { error, run } = useAction();
  if (!status) return settingsError ? <ErrorNote>{settingsError}</ErrorNote> : null;
  const { enabled, paused, current, queued } = status;
  const problem = error ?? settingsError ?? status.error?.message;
  const text = paused ? "Озвучування на паузі" : current ? `Звучить: ${current}` : enabled ? "Озвучування увімкнено" : "Озвучування вимкнено";
  return (
    <div className="grid gap-2">
      <div className="flex flex-wrap items-center gap-2 rounded-lg border border-line bg-panel px-4 py-2">
        <div className="min-w-0 flex-1 truncate">
          <StatusText text={text} tone={paused ? "wait" : enabled ? "good" : "off"} />
        </div>
        {queued > 0 && <span className="text-muted">У черзі: {queued}</span>}
        {(enabled || current) && (
          <>
            <Button className="flex items-center gap-2" onClick={() => void run(() => tts.setPaused(!paused))}>
              {paused ? <Play className="size-4" aria-hidden /> : <Pause className="size-4" aria-hidden />}
              {paused ? "Продовжити" : "Пауза"}
            </Button>
            <Button className="flex items-center gap-2" disabled={!current} onClick={() => void run(tts.skip)}>
              <SkipForward className="size-4" aria-hidden />Пропустити
            </Button>
            <Button className="flex items-center gap-2" disabled={!current && !queued} onClick={() => void run(tts.clear)}>
              <Trash2 className="size-4" aria-hidden />Очистити чергу
            </Button>
          </>
        )}
      </div>
      {problem && <ErrorNote>{problem}</ErrorNote>}
    </div>
  );
}
