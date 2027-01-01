import { useEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { errorText } from "../lib/api";
import type { Tone } from "../lib/format";

export function Panel({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="rounded-lg border border-line bg-panel">
      <h2 className="border-b border-line px-4 py-3 font-semibold">{title}</h2>
      {children}
    </section>
  );
}

export function ErrorNote({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="rounded-lg border border-danger/40 bg-danger/10 px-4 py-3 text-danger">
      {children}
    </p>
  );
}

const looks = {
  primary: "bg-accent text-ground font-semibold hover:bg-accent/85",
  plain: "border border-line bg-raised hover:bg-line",
  danger: "border border-danger/50 text-danger hover:bg-danger/15",
};

export function Button(
  { look = "plain", className = "", ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { look?: keyof typeof looks },
) {
  return (
    <button
      type="button" {...rest}
      className={`rounded-md px-3.5 py-2 disabled:opacity-50 ${looks[look]} ${className}`}
    />
  );
}

export const inputClass =
  "min-w-0 rounded-md border border-line bg-ground px-3 py-2 select-text placeholder:text-muted disabled:opacity-50";

const tones: Record<Tone, string> = {
  good: "bg-good", wait: "bg-accent", bad: "bg-danger", off: "bg-muted",
};

export function StatusText({ text, tone }: { text: string; tone: Tone }) {
  return (
    <span className="inline-flex items-center gap-2">
      <span aria-hidden className={`size-2 shrink-0 rounded-full ${tones[tone]}`} />
      {text}
    </span>
  );
}

/** Виконує команду, блокує повторне натискання та показує помилку. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  async function run(action: () => Promise<void>): Promise<boolean> {
    setBusy(true);
    setError(undefined);
    try {
      await action();
      return true;
    } catch (e) {
      setError(errorText(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  return { busy, error, run };
}

export interface Confirmation {
  title: string;
  text: string;
  action: string;
  run: () => Promise<void>;
}

export function ConfirmDialog({ request, onClose }: { request: Confirmation; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const { busy, error, run } = useAction();
  useEffect(() => ref.current?.showModal(), []);
  return (
    <dialog
      ref={ref} onClose={onClose} aria-labelledby="confirm-title"
      className="m-auto w-96 max-w-[90vw] rounded-lg border border-line bg-panel p-5 text-ink backdrop:bg-black/60"
    >
      <h2 id="confirm-title" className="text-base font-semibold">{request.title}</h2>
      <p className="mt-2 mb-5 text-muted">{request.text}</p>
      {error && <div className="mb-4"><ErrorNote>{error}</ErrorNote></div>}
      <div className="flex justify-end gap-2">
        <Button autoFocus onClick={onClose}>Скасувати</Button>
        <Button
          look="danger" disabled={busy}
          onClick={async () => { if (await run(request.run)) onClose(); }}
        >
          {request.action}
        </Button>
      </div>
    </dialog>
  );
}

interface ToggleProps {
  label: string;
  hint: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (value: boolean) => void;
}

export function Toggle({ label, hint, checked, disabled, onChange }: ToggleProps) {
  return (
    <label className="flex items-center justify-between gap-6 px-4 py-3">
      <span>
        <span className="block">{label}</span>
        <span className="mt-0.5 block text-muted">{hint}</span>
      </span>
      <input
        type="checkbox" role="switch" className="peer sr-only"
        checked={checked} disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span
        aria-hidden
        className="relative h-6 w-11 shrink-0 rounded-full bg-line transition-colors after:absolute after:top-1 after:left-1 after:size-4 after:rounded-full after:bg-ink after:transition-transform peer-checked:bg-accent peer-checked:after:translate-x-5 peer-checked:after:bg-ground peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-accent peer-disabled:opacity-50"
      />
    </label>
  );
}
