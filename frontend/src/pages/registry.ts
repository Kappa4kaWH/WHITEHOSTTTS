import {
  AudioLines, CalendarClock, LayoutDashboard, type LucideIcon,
  MessagesSquare, Plug, Settings, ShieldCheck, Volume2,
} from "lucide-react";

export type PageId =
  | "dashboard" | "chat" | "tts" | "events" | "control"
  | "audio" | "integrations" | "settings";

export interface Page {
  id: PageId;
  title: string;
  icon: LucideIcon;
  /** Для вкладок, які ще не реалізовано: етап плану та що там буде. */
  planned?: { stage: string; about: string };
}

export const pages: Page[] = [
  { id: "dashboard", title: "Dashboard", icon: LayoutDashboard },
  { id: "chat", title: "Multi-Platform Chat", icon: MessagesSquare },
  {
    id: "tts", title: "Chat TTS", icon: AudioLines,
    planned: { stage: "Наступний крок", about: "Озвучування чату українською: локальні та хмарні голоси, черга, фільтри." },
  },
  { id: "events", title: "Stream Events", icon: CalendarClock },
  { id: "control", title: "Channel Control", icon: ShieldCheck },
  {
    id: "audio", title: "Audio Settings", icon: Volume2,
    planned: { stage: "Разом із Chat TTS", about: "Пристрій відтворення та загальна гучність." },
  },
  { id: "integrations", title: "Platform Integrations", icon: Plug },
  { id: "settings", title: "Settings", icon: Settings },
];
