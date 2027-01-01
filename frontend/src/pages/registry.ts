import {
  AudioLines, CalendarClock, LayoutDashboard, type LucideIcon,
  MessagesSquare, Plug, Settings, ShieldCheck, Users, Volume2,
} from "lucide-react";

export type PageId =
  | "dashboard" | "chat" | "viewers" | "tts" | "events" | "control"
  | "audio" | "integrations" | "settings";

export interface Page {
  id: PageId;
  title: string;
  icon: LucideIcon;
}

export const pages: Page[] = [
  { id: "dashboard", title: "Dashboard", icon: LayoutDashboard },
  { id: "chat", title: "Multi-Platform Chat", icon: MessagesSquare },
  { id: "viewers", title: "Учасники чату", icon: Users },
  { id: "tts", title: "Chat TTS", icon: AudioLines },
  { id: "events", title: "Stream Events", icon: CalendarClock },
  { id: "control", title: "Channel Control", icon: ShieldCheck },
  { id: "audio", title: "Audio Settings", icon: Volume2 },
  { id: "integrations", title: "Platform Integrations", icon: Plug },
  { id: "settings", title: "Settings", icon: Settings },
];
