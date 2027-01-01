import { invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  version: string;
  uptimeSeconds: number;
}

export interface Settings {
  closeToTray: boolean;
  startMinimized: boolean;
  autostart: boolean;
}

export interface Metrics {
  cpuPercent: number;
  memoryBytes: number;
  coreMemoryBytes: number;
  processCount: number;
}

export interface ChatMessage {
  platform: "twitch" | "youtube" | "kick";
  id: string;
  author: {
    id: string; login: string; name: string;
    isOwner: boolean; isModerator: boolean; isSubscriber: boolean;
  };
  text: string;
  replyTo: string | null;
  receivedAt: number;
}

export type EventKind =
  | "follow" | "subscription" | "resubscription" | "gift_subscription" | "super_chat"
  | "super_sticker" | "bits" | "kicks" | "raid" | "membership" | { other: string };

export interface StreamEvent {
  platform: ChatMessage["platform"];
  id: string;
  kind: EventKind;
  userName: string | null;
  amount: number | null;
  currency: string | null;
  message: string | null;
  receivedAt: number;
}

export interface Feed {
  messages: ChatMessage[];
  events: StreamEvent[];
}

export interface Removal {
  platform: ChatMessage["platform"];
  removed: { scope: "message" | "user"; id: string } | { scope: "all" };
}

export type AppEvent =
  | { type: "chat"; data: ChatMessage }
  | { type: "stream"; data: StreamEvent }
  | { type: "removal"; data: Removal };

export interface ApiError {
  code: string;
  message: string;
}

export interface Account {
  id: string;
  login: string;
  name: string;
}

export type TwitchStatus =
  | { state: "signed_out"; error: ApiError | null }
  | { state: "awaiting_user"; code: string; url: string }
  | { state: "disabled" }
  | { state: "connecting" }
  | { state: "connected"; account: Account; missing: string[] }
  | { state: "reconnecting"; account: Account | null; error: ApiError };

export interface TwitchView {
  status: TwitchStatus;
  enabled: boolean;
  clientId: string;
  builtIn: boolean;
}

export interface UserInfo extends Account {
  createdAt: string;
  followsSince: string | null;
  isModerator: boolean;
  isBanned: boolean;
  bannedUntil: string | null;
}

export interface ChatSettings {
  emoteMode: boolean;
  followerMode: boolean;
  followerModeDuration: number | null;
  slowMode: boolean;
  slowModeWaitTime: number | null;
  subscriberMode: boolean;
  uniqueChatMode: boolean;
}

export type ChatMode = "emote_mode" | "follower_mode" | "slow_mode" | "subscriber_mode" | "unique_chat_mode";

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (view: Settings) => invoke<Settings>("save_settings", { view }),
  getMetrics: () => invoke<Metrics>("get_metrics"),
  getFeed: () => invoke<Feed>("get_feed"),
};

export const twitch = {
  view: () => invoke<TwitchView>("twitch_view"),
  setClientId: (id: string) => invoke<void>("twitch_set_client_id", { id }),
  setEnabled: (enabled: boolean) => invoke<void>("twitch_set_enabled", { enabled }),
  signIn: () => invoke<void>("twitch_sign_in"),
  openActivation: () => invoke<void>("twitch_open_activation"),
  cancelSignIn: () => invoke<void>("twitch_cancel_sign_in"),
  signOut: () => invoke<void>("twitch_sign_out"),
  send: (text: string, replyTo?: string) => invoke<void>("twitch_send", { text, replyTo }),
  deleteMessage: (id: string) => invoke<void>("twitch_delete_message", { id }),
  ban: (userId: string, seconds?: number) => invoke<void>("twitch_ban", { userId, seconds }),
  unban: (userId: string) => invoke<void>("twitch_unban", { userId }),
  setModerator: (userId: string, moderator: boolean) =>
    invoke<void>("twitch_set_moderator", { userId, moderator }),
  userInfo: (login: string) => invoke<UserInfo>("twitch_user_info", { login }),
  chatSettings: () => invoke<ChatSettings>("twitch_chat_settings"),
  setChatMode: (mode: ChatMode, enabled: boolean, value?: number) =>
    invoke<ChatSettings>("twitch_set_chat_mode", { mode, enabled, value }),
};

/** Команди повертають помилку як { code, message } з готовим текстом для користувача. */
export function errorText(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    return String(error.message);
  }
  return "Невідома помилка. Подробиці є в журналі програми.";
}
