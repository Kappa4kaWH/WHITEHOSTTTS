import {
  AudioLines, CalendarClock, KeyRound, LayoutDashboard, type LucideIcon,
  MessagesSquare, Plug, Settings, ShieldCheck, Volume2,
} from "lucide-react";

export type PageId =
  | "dashboard" | "chat" | "tts" | "events" | "control"
  | "audio" | "integrations" | "license" | "settings";

export interface Page {
  id: PageId;
  title: string;
  icon: LucideIcon;
  /** Для вкладок, які ще не реалізовано: етап плану та що там буде. */
  planned?: { stage: string; about: string };
}

export const pages: Page[] = [
  { id: "dashboard", title: "Dashboard", icon: LayoutDashboard },
  {
    id: "chat", title: "Multi-Platform Chat", icon: MessagesSquare,
    planned: { stage: "Етап 7", about: "Спільний чат Twitch, YouTube і Kick з пошуком, фільтрами та історією." },
  },
  {
    id: "tts", title: "Chat TTS", icon: AudioLines,
    planned: { stage: "Етапи 8 і 9", about: "Озвучування чату українською: локальні та хмарні голоси, черга, фільтри." },
  },
  {
    id: "events", title: "Stream Events", icon: CalendarClock,
    planned: { stage: "Етап 10", about: "Журнал подій усіх платформ і шаблони озвучування." },
  },
  {
    id: "control", title: "Channel Control", icon: ShieldCheck,
    planned: { stage: "Етап 11", about: "Модерація чатів. Дії залежатимуть від можливостей платформи та ваших дозволів." },
  },
  {
    id: "audio", title: "Audio Settings", icon: Volume2,
    planned: { stage: "Етап 8", about: "Пристрій відтворення та загальна гучність." },
  },
  {
    id: "integrations", title: "Platform Integrations", icon: Plug,
    planned: { stage: "Етапи 3–6", about: "Вхід до Twitch, YouTube і Kick та стан з'єднань." },
  },
  {
    id: "license", title: "License", icon: KeyRound,
    planned: { stage: "Етап 12", about: "Активація ключа та стан ліцензії." },
  },
  { id: "settings", title: "Settings", icon: Settings },
];
