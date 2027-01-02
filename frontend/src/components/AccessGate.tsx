import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import logo from "../assets/logo.svg";
import { access, errorText, type AccessStatus } from "../lib/api";
import { Button, ErrorNote, inputClass, useAction } from "./ui";

/** Показує програму лише після введення інвайт-коду. */
export function AccessGate({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<AccessStatus>();
  const [failure, setFailure] = useState<string>();
  const [code, setCode] = useState("");
  const { busy, error, run } = useAction();

  const refresh = useCallback(async () => {
    try {
      setStatus(await access.view());
    } catch (e) {
      setFailure(errorText(e));
    }
  }, []);

  useEffect(() => {
    const stop = listen("access-status", () => void refresh());
    stop.then(refresh, (e: unknown) => setFailure(errorText(e)));
    return () => void stop.then((f) => f(), () => {});
  }, [refresh]);

  if (status?.state === "open") return children;

  const problem = error ?? failure ?? (status && "error" in status ? status.error?.message : undefined);
  return (
    <main className="grid h-full place-items-center overflow-y-auto p-6">
      <div className="grid w-full max-w-sm gap-4">
        <h1><img src={logo} alt="WHITEHOST TTS" className="mx-auto size-72" /></h1>
        {problem && <ErrorNote>{problem}</ErrorNote>}
        {(!status || status.state === "checking") && !problem && <p className="text-muted">Перевіряємо доступ…</p>}
        {status?.state === "locked" && (
          <form
            className="grid gap-3"
            onSubmit={(e) => {
              e.preventDefault();
              void run(async () => { await access.activate(code.trim()); await refresh(); });
            }}
          >
            <label className="grid gap-2">
              Інвайт-код
              <input
                autoFocus required maxLength={40} autoComplete="off" spellCheck={false} placeholder="XXXX-XXXX-XXXX"
                className={`${inputClass} text-base tracking-wider uppercase`}
                value={code} onChange={(e) => setCode(e.target.value)}
              />
            </label>
            <p className="text-muted">Код діє один раз і лише на цьому комп'ютері. Його дає власник програми.</p>
            <Button type="submit" look="primary" disabled={busy}>{busy ? "Перевіряємо…" : "Активувати"}</Button>
          </form>
        )}
        {status?.state === "unverified" && (
          <Button look="primary" disabled={busy} onClick={() => void run(async () => { await access.retry(); await refresh(); })}>
            {busy ? "Перевіряємо…" : "Спробувати ще раз"}
          </Button>
        )}
      </div>
    </main>
  );
}
