import { useEffect, useState } from "react";
import { twitch, type ChatMode, type ChatSettings } from "../lib/api";
import { ErrorNote, Toggle, useAction } from "./ui";

const SLOW_SECONDS = 30;
const FOLLOWER_MINUTES = 10;

export function Modes() {
  const [settings, setSettings] = useState<ChatSettings>();
  const { busy, error, run } = useAction();

  const [shield, setShield] = useState<boolean>();

  useEffect(() => {
    void run(async () => {
      const [chat, active] = await Promise.all([twitch.chatSettings(), twitch.shieldMode()]);
      setSettings(chat);
      setShield(active);
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- лише під час відкриття
  }, []);

  const modes: { mode: ChatMode; on: boolean; label: string; hint: string; value?: number }[] = settings ? [
    { mode: "slow_mode", on: settings.slowMode, label: "Повільний режим", value: SLOW_SECONDS,
      hint: `Одне повідомлення на ${settings.slowModeWaitTime ?? SLOW_SECONDS} секунд` },
    { mode: "follower_mode", on: settings.followerMode, label: "Лише для фоловерів", value: FOLLOWER_MINUTES,
      hint: `Стежать за каналом щонайменше ${settings.followerModeDuration ?? FOLLOWER_MINUTES} хвилин` },
    { mode: "subscriber_mode", on: settings.subscriberMode, label: "Лише для підписників", hint: "Решта читає чат, але не пише" },
    { mode: "emote_mode", on: settings.emoteMode, label: "Лише емоції", hint: "Текст у чаті заборонено" },
    { mode: "unique_chat_mode", on: settings.uniqueChatMode, label: "Без повторів", hint: "Однакові повідомлення заборонено" },
  ] : [];

  return (
    <div>
      {error && <div className="p-4"><ErrorNote>{error}</ErrorNote></div>}
      <div className="divide-y divide-line">
        {shield !== undefined && (
          <Toggle
            label="Режим захисту" hint="Суворі обмеження з налаштувань Twitch на випадок атаки" checked={shield} disabled={busy}
            onChange={(on) => void run(async () => {
              await twitch.setShieldMode(on);
              setShield(on);
              setSettings(await twitch.chatSettings());
            })}
          />
        )}
        {modes.map((m) => (
          <Toggle
            key={m.mode} label={m.label} hint={m.hint} checked={m.on} disabled={busy}
            onChange={(on) => void run(async () => setSettings(await twitch.setChatMode(m.mode, on, m.value)))}
          />
        ))}
      </div>
    </div>
  );
}
