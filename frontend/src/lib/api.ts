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

export type Platform = "twitch" | "youtube" | "kick";

export interface ChatMessage {
  platform: Platform;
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

export interface HeldMessage {
  platform: ChatMessage["platform"];
  id: string;
  userName: string;
  text: string;
  reason: string;
  receivedAt: number;
}

export interface Feed {
  messages: ChatMessage[];
  events: StreamEvent[];
  held: HeldMessage[];
}

export interface Removal {
  platform: ChatMessage["platform"];
  removed: { scope: "message" | "user"; id: string } | { scope: "all" };
}

export type AppEvent =
  | { type: "chat"; data: ChatMessage }
  | { type: "stream"; data: StreamEvent }
  | { type: "removal"; data: Removal }
  | { type: "held"; data: HeldMessage }
  | { type: "held_resolved"; data: string };

export interface ApiError {
  code: string;
  message: string;
}

export type AccessStatus =
  | { state: "checking" }
  | { state: "open" }
  | { state: "locked"; error: ApiError | null }
  | { state: "unverified"; error: ApiError };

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

export interface YoutubeAccount {
  id: string;
  name: string;
}

export type YoutubeStatus =
  | { state: "signed_out"; error: ApiError | null }
  | { state: "awaiting_user"; url: string }
  | { state: "disabled" }
  | { state: "connecting" }
  | { state: "waiting"; account: YoutubeAccount }
  | { state: "connected"; account: YoutubeAccount; title: string }
  | { state: "reconnecting"; account: YoutubeAccount | null; error: ApiError };

export interface YoutubeView {
  status: YoutubeStatus;
  enabled: boolean;
}

export interface Viewer {
  platform: Platform;
  id: string;
  login: string;
  name: string;
  isOwner: boolean;
  isModerator: boolean;
  isSubscriber: boolean;
  messages: number;
  lastAt: number | null;
  /** Ім'я, яким глядача називає озвучування. */
  spoken: string | null;
}

export interface OverlaySettings {
  open: boolean;
  locked: boolean;
  clickThrough: boolean;
  /** Непрозорість фону, 0–100 %. */
  opacity: number;
  fontSize: number;
}

export interface UserInfo extends Account {
  createdAt: string;
  followsSince: string | null;
  isModerator: boolean;
  isVip: boolean;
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

export interface Pinned {
  id: string;
  author: string;
  text: string;
  endsAt: string | null;
}

export interface BlockedTerm {
  id: string;
  text: string;
}

export type AnnouncementColor = "primary" | "blue" | "green" | "orange" | "purple";
export type Suspicion = "active_monitoring" | "restricted";

export type Voice = "lada" | "mykyta" | "tetiana";
export type Audience = "everyone" | "subscribers" | "moderators";

export interface TtsSettings {
  enabled: boolean;
  voice: Voice;
  speed: number;
  volume: number;
  device: string | null;
  audience: Audience;
  commandOnly: boolean;
  readNames: boolean;
  readEvents: boolean;
  maxLength: number;
  ignoredUsers: string[];
  blockedWords: string[];
}

export interface TtsStatus {
  enabled: boolean;
  paused: boolean;
  current: string | null;
  queued: number;
  error: ApiError | null;
}

export interface Device {
  id: string;
  name: string;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (view: Settings) => invoke<Settings>("save_settings", { view }),
  getMetrics: () => invoke<Metrics>("get_metrics"),
  getFeed: () => invoke<Feed>("get_feed"),
};

export const access = {
  view: () => invoke<AccessStatus>("access_view"),
  activate: (code: string) => invoke<void>("access_activate", { code }),
  retry: () => invoke<void>("access_retry"),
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
  ban: (userId: string, seconds?: number, reason?: string) =>
    invoke<void>("twitch_ban", { userId, seconds, reason }),
  clearChat: () => invoke<void>("twitch_clear_chat"),
  warn: (userId: string, reason: string) => invoke<void>("twitch_warn", { userId, reason }),
  setSuspicion: (userId: string, status: Suspicion | null) =>
    invoke<void>("twitch_set_suspicion", { userId, status }),
  setVip: (userId: string, vip: boolean) => invoke<void>("twitch_set_vip", { userId, vip }),
  pinned: () => invoke<Pinned | null>("twitch_pinned"),
  pin: (id: string, seconds?: number) => invoke<void>("twitch_pin", { id, seconds }),
  unpin: (id: string) => invoke<void>("twitch_unpin", { id }),
  announce: (text: string, color: AnnouncementColor) => invoke<void>("twitch_announce", { text, color }),
  shoutout: (userId: string) => invoke<void>("twitch_shoutout", { userId }),
  resolveHeld: (id: string, allow: boolean) => invoke<void>("twitch_resolve_held", { id, allow }),
  shieldMode: () => invoke<boolean>("twitch_shield_mode"),
  setShieldMode: (active: boolean) => invoke<void>("twitch_set_shield_mode", { active }),
  blockedTerms: () => invoke<BlockedTerm[]>("twitch_blocked_terms"),
  addBlockedTerm: (text: string) => invoke<void>("twitch_add_blocked_term", { text }),
  removeBlockedTerm: (id: string) => invoke<void>("twitch_remove_blocked_term", { id }),
  unban: (userId: string) => invoke<void>("twitch_unban", { userId }),
  setModerator: (userId: string, moderator: boolean) =>
    invoke<void>("twitch_set_moderator", { userId, moderator }),
  userInfo: (login: string) => invoke<UserInfo>("twitch_user_info", { login }),
  chatSettings: () => invoke<ChatSettings>("twitch_chat_settings"),
  setChatMode: (mode: ChatMode, enabled: boolean, value?: number) =>
    invoke<ChatSettings>("twitch_set_chat_mode", { mode, enabled, value }),
};

export const youtube = {
  view: () => invoke<YoutubeView>("youtube_view"),
  setEnabled: (enabled: boolean) => invoke<void>("youtube_set_enabled", { enabled }),
  signIn: () => invoke<void>("youtube_sign_in"),
  openSignIn: () => invoke<void>("youtube_open_sign_in"),
  cancelSignIn: () => invoke<void>("youtube_cancel_sign_in"),
  signOut: () => invoke<void>("youtube_sign_out"),
  findStream: () => invoke<void>("youtube_find_stream"),
  send: (text: string) => invoke<void>("youtube_send", { text }),
  deleteMessage: (id: string) => invoke<void>("youtube_delete_message", { id }),
  ban: (userId: string, seconds?: number) => invoke<void>("youtube_ban", { userId, seconds }),
  unban: (userId: string) => invoke<void>("youtube_unban", { userId }),
  setModerator: (userId: string, moderator: boolean) =>
    invoke<void>("youtube_set_moderator", { userId, moderator }),
};

export const viewers = {
  list: () => invoke<Viewer[]>("viewers_list"),
  setName: ({ platform, id, login, name }: Viewer, spoken: string) =>
    invoke<void>("viewers_set_name", { name: { platform, id, login, name, spoken } }),
};

export const overlay = {
  view: () => invoke<OverlaySettings>("overlay_view"),
  save: (settings: OverlaySettings) => invoke<void>("overlay_save", { settings }),
};

export const tts = {
  view: () => invoke<{ settings: TtsSettings; status: TtsStatus }>("tts_view"),
  save: (settings: TtsSettings) => invoke<void>("tts_save", { settings }),
  devices: () => invoke<Device[]>("tts_devices"),
  test: (text: string) => invoke<void>("tts_test", { text }),
  skip: () => invoke<void>("tts_skip"),
  clear: () => invoke<void>("tts_clear"),
  setPaused: (paused: boolean) => invoke<void>("tts_set_paused", { paused }),
};

/** Команди повертають помилку як { code, message } з готовим текстом для користувача. */
export function errorText(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    return String(error.message);
  }
  return "Невідома помилка. Подробиці є в журналі програми.";
}
