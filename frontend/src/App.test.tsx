import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { afterEach, beforeEach, expect, test } from "vitest";
import App from "./App";
import type { AccessStatus, TtsSettings, AppEvent, ChatMessage, Feed, Settings, StreamEvent, TwitchStatus } from "./lib/api";
import { MAX_MESSAGES, applyEvent, mergeFeed } from "./lib/feed";
import { describeEvent, duration, megabytes, percent } from "./lib/format";
import { pages } from "./pages/registry";

let stored: Settings;
let failSave: boolean;
let status: TwitchStatus;
let history: Feed;
let access: AccessStatus;
let calls: [string, unknown][];

const account = { id: "1", login: "kanal", name: "Kanal" };
const connected: TwitchStatus = { state: "connected", account, missing: [] };

const message = (id: string, name: string, text: string, isOwner = false): ChatMessage => ({
  platform: "twitch", id, text, replyTo: null, receivedAt: 0,
  author: { id: `u-${name}`, login: name.toLowerCase(), name, isOwner, isModerator: false, isSubscriber: false },
});

const streamEvent = (kind: StreamEvent["kind"], amount: number | null = null): StreamEvent => ({
  platform: "twitch", id: `e-${amount}`, kind, userName: "Оля", amount, currency: null, message: null, receivedAt: 0,
});

const speech: TtsSettings = {
  enabled: true, voice: "tetiana", speed: 1, volume: 0.8, device: null, audience: "everyone", commandOnly: false,
  readNames: true, readEvents: true, maxLength: 200, ignoredUsers: ["nightbot"], blockedWords: [],
};

const called = (cmd: string) => calls.filter(([c]) => c === cmd).map(([, args]) => args);

beforeEach(() => {
  stored = { autostart: false, closeToTray: true, startMinimized: false };
  failSave = false;
  status = connected;
  history = { messages: [message("m1", "Ігор", "Привіт"), message("m2", "Kanal", "Вітаю", true)], events: [], held: [] };
  access = { state: "open" };
  calls = [];
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  mockIPC((cmd, args) => {
    calls.push([cmd, args]);
    switch (cmd) {
      case "access_view": return access;
      case "access_retry": return null;
      case "access_activate":
        if ((args as { code: string }).code !== "ABCD-EFGH-JKMN") throw { code: "used", message: "Цей код уже використано." };
        access = { state: "open" };
        return null;
      case "app_info": return { version: "1.2.3", uptimeSeconds: 120 };
      case "get_metrics":
        return { cpuPercent: 1.25, memoryBytes: 150 * 1024 ** 2, coreMemoryBytes: 30 * 1024 ** 2, processCount: 6 };
      case "get_settings": return stored;
      case "save_settings":
        if (failSave) throw { code: "autostart", message: "Windows не дозволила змінити автозапуск." };
        return (stored = (args as { view: Settings }).view);
      case "get_feed": return history;
      case "twitch_view": return { status, enabled: true, clientId: "", builtIn: true };
      case "twitch_chat_settings":
      case "twitch_set_chat_mode":
        return {
          emoteMode: false, followerMode: false, followerModeDuration: null, slowMode: cmd === "twitch_set_chat_mode",
          slowModeWaitTime: null, subscriberMode: false, uniqueChatMode: false,
        };
      case "twitch_user_info":
        return {
          id: "u9", login: "ihor", name: "Ihor", createdAt: "2020-01-02T00:00:00Z", followsSince: null,
          isModerator: false, isVip: false, isBanned: false, bannedUntil: null,
        };
      case "twitch_pinned": return called("twitch_pin").length ? { id: "m1", author: "Ігор", text: "Правила чату", endsAt: null } : null;
      case "twitch_shield_mode": return false;
      case "twitch_blocked_terms": return [{ id: "t1", text: "спам" }];
      case "tts_view":
        return { settings: speech, status: { enabled: true, paused: false, current: null, queued: 0, error: null } };
      case "tts_devices": return [{ id: "wasapi:1", name: "Навушники" }];
      case "tts_save": case "tts_test": case "tts_skip": case "tts_set_paused": case "twitch_pin": case "twitch_unpin":
      case "twitch_warn": case "twitch_set_vip": case "twitch_resolve_held": case "twitch_announce": case "twitch_clear_chat":
        return null;
      case "twitch_ban": case "twitch_send": case "twitch_delete_message": case "twitch_sign_in":
      case "twitch_open_activation": case "twitch_cancel_sign_in":
        return null;
      default: throw new Error(`unexpected ${cmd}`);
    }
  }, { shouldMockEvents: true });
});

afterEach(async () => {
  cleanup();
  // Відписка від подій асинхронна, тож даємо їй завершитися до скидання IPC.
  await new Promise((resolve) => setTimeout(resolve));
  clearMocks();
});

async function start() {
  render(<App />);
  await screen.findByRole("navigation");
}

const open = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

test("показує всі 8 вкладок, і кожна відкривається", async () => {
  await start();
  expect(pages).toHaveLength(8);
  for (const page of pages) {
    open(page.title);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(page.title);
  }
});

test("Dashboard показує виміряні значення", async () => {
  await start();
  expect(await screen.findByText("150 МБ")).toBeTruthy();
  expect(screen.getByText("30 МБ")).toBeTruthy();
});

test("зміна налаштування зберігається", async () => {
  await start();
  open("Settings");
  const toggle = await screen.findByRole<HTMLInputElement>("switch", { name: /Згортати в трей/ });
  expect(toggle.checked).toBe(true);
  fireEvent.click(toggle);
  await expect.poll(() => stored.closeToTray).toBe(false);
  await expect.poll(() => toggle.checked).toBe(false);
});

test("помилка збереження видима, перемикач лишається старим", async () => {
  failSave = true;
  await start();
  open("Settings");
  const toggle = await screen.findByRole<HTMLInputElement>("switch", { name: /разом із Windows/ });
  fireEvent.click(toggle);
  expect((await screen.findByRole("alert")).textContent).toContain("не дозволила");
  expect(toggle.checked).toBe(false);
});

test("числа й тривалість форматуються українською", () => {
  expect(percent(1.25)).toMatch(/^1,3\s%$/);
  expect(megabytes(1024 ** 2)).toBe("1 МБ");
  expect([duration(5), duration(300), duration(3900)]).toEqual(["менше хвилини", "5 хв", "1 год 5 хв"]);
});

test("чат показує історію та нові повідомлення, видалені зникають", async () => {
  await start();
  open("Multi-Platform Chat");
  expect(await screen.findByText(/Привіт/)).toBeTruthy();
  await act(() => emit("app-event", { type: "chat", data: message("m3", "Оля", "Новина") } satisfies AppEvent));
  expect(screen.getByText(/Новина/)).toBeTruthy();
  await act(() => emit("app-event", {
    type: "removal", data: { platform: "twitch", removed: { scope: "user", id: "u-Ігор" } },
  } satisfies AppEvent));
  expect(screen.queryByText(/Привіт/)).toBeNull();
});

test("блокування потребує підтвердження, власника заблокувати не можна", async () => {
  await start();
  open("Multi-Platform Chat");
  await screen.findByText(/Привіт/);
  const buttons = screen.getAllByRole("button", { name: "Заблокувати" });
  expect(buttons).toHaveLength(1);
  fireEvent.click(buttons[0]!);
  const dialog = screen.getByRole("dialog");
  expect(dialog.textContent).toContain("Ігор");
  expect(called("twitch_ban")).toHaveLength(0);
  fireEvent.click(within(dialog).getByRole("button", { name: "Заблокувати" }));
  await expect.poll(() => called("twitch_ban")).toEqual([{ userId: "u-Ігор", seconds: undefined }]);
  await expect.poll(() => screen.queryByRole("dialog")).toBeNull();
});

test("відповідь надсилається разом із id повідомлення", async () => {
  await start();
  open("Multi-Platform Chat");
  await screen.findByText(/Привіт/);
  fireEvent.click(screen.getAllByRole("button", { name: "Відповісти" })[0]!);
  fireEvent.change(screen.getByLabelText("Повідомлення в чат"), { target: { value: "Вітаю!" } });
  open("Надіслати");
  await expect.poll(() => called("twitch_send")).toEqual([{ text: "Вітаю!", replyTo: "m1" }]);
});

test("без входу дії модерації сховані, а вхід показує код", async () => {
  status = { state: "signed_out", error: null };
  await start();
  open("Multi-Platform Chat");
  await screen.findByText(/Привіт/);
  expect(screen.queryByRole("button", { name: "Заблокувати" })).toBeNull();
  expect(screen.getByLabelText<HTMLInputElement>("Повідомлення в чат").disabled).toBe(true);
  open("До підключення");
  fireEvent.click(await screen.findByRole("button", { name: "Увійти через Twitch" }));
  await expect.poll(() => called("twitch_sign_in")).toHaveLength(1);
  status = { state: "awaiting_user", code: "ABCDEFGH", url: "https://www.twitch.tv/activate" };
  await act(() => emit("twitch-status", status));
  expect(await screen.findByText("ABCDEFGH")).toBeTruthy();
});

test("Channel Control вмикає режим і знаходить користувача", async () => {
  await start();
  open("Channel Control");
  fireEvent.click(await screen.findByRole("switch", { name: /Повільний режим/ }));
  await expect.poll(() => called("twitch_set_chat_mode")).toEqual([{ mode: "slow_mode", enabled: true, value: 30 }]);
  expect(screen.getByText("спам")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Логін користувача"), { target: { value: "ihor" } });
  open("Знайти");
  expect(await screen.findByText("Не стежить за каналом")).toBeTruthy();
});

test("стрічка не дублює повідомлення та має межу", () => {
  const first = message("0", "Оля", "раз");
  const chat = (data: ChatMessage): AppEvent => ({ type: "chat", data });
  expect(mergeFeed({ messages: [first], events: [], held: [] }, [chat(first)]).messages).toHaveLength(1);
  let feed: Feed = { messages: [], events: [], held: [] };
  for (let i = 0; i <= MAX_MESSAGES; i++) feed = applyEvent(feed, chat({ ...first, id: String(i) }));
  expect(feed.messages).toHaveLength(MAX_MESSAGES);
  expect(feed.messages[0]?.id).toBe("1");
});

test("події мають правильні відмінки", () => {
  expect(describeEvent(streamEvent("gift_subscription", 1)).what).toBe("дарує 1 підписку");
  expect(describeEvent(streamEvent("gift_subscription", 3)).what).toBe("дарує 3 підписки");
  expect(describeEvent(streamEvent("bits", 100)).what).toBe("надсилає 100 бітів");
  expect(describeEvent(streamEvent("raid", 21)).what).toContain("21 глядач");
});

test("повідомлення можна закріпити й відкріпити", async () => {
  await start();
  open("Multi-Platform Chat");
  await screen.findByText(/Привіт/);
  fireEvent.click(screen.getAllByRole("button", { name: "Закріпити" })[0]!);
  open("5 хвилин");
  expect(await screen.findByText(/Правила чату/)).toBeTruthy();
  expect(called("twitch_pin")).toEqual([{ id: "m1", seconds: 300 }]);
  open("Відкріпити");
  await expect.poll(() => called("twitch_unpin")).toEqual([{ id: "m1" }]);
});

test("картка користувача відкривається з чату, попередження потребує причини", async () => {
  await start();
  open("Multi-Platform Chat");
  fireEvent.click(await screen.findByRole("button", { name: "Ігор" }));
  const warn = await screen.findByRole<HTMLButtonElement>("button", { name: "Попередити" });
  expect(warn.disabled).toBe(true);
  fireEvent.change(screen.getByLabelText("Причина"), { target: { value: "Без спаму" } });
  fireEvent.click(warn);
  expect(await screen.findByText("Попередження надіслано")).toBeTruthy();
  expect(called("twitch_warn")).toEqual([{ userId: "u9", reason: "Без спаму" }]);
  open("1 год");
  await expect.poll(() => called("twitch_ban")).toEqual([{ userId: "u9", seconds: 3600, reason: "Без спаму" }]);
});

test("затримане повідомлення зникає після рішення", async () => {
  history.held = [{ platform: "twitch", id: "h1", userName: "Гість", text: "сумнівне", reason: "automod", receivedAt: 0 }];
  await start();
  open("Multi-Platform Chat");
  fireEvent.click(await screen.findByRole("button", { name: "Відхилити" }));
  await expect.poll(() => called("twitch_resolve_held")).toEqual([{ id: "h1", allow: false }]);
  await expect.poll(() => screen.queryByText(/сумнівне/)).toBeNull();
});

test("оголошення надсилається окремою командою", async () => {
  await start();
  open("Multi-Platform Chat");
  await screen.findByText(/Привіт/);
  open("Оголошення");
  fireEvent.change(screen.getByLabelText("Повідомлення в чат"), { target: { value: "Старт!" } });
  open("Надіслати");
  await expect.poll(() => called("twitch_announce")).toEqual([{ text: "Старт!", color: "primary" }]);
  expect(called("twitch_send")).toHaveLength(0);
});

test("налаштування озвучування зберігаються разом, пробна фраза звучить", async () => {
  await start();
  open("Chat TTS");
  fireEvent.click(await screen.findByLabelText("Микита"));
  fireEvent.click(screen.getByRole("switch", { name: /Називати автора/ }));
  open("Audio Settings");
  fireEvent.change(await screen.findByLabelText("Пристрій"), { target: { value: "wasapi:1" } });
  await expect.poll(() => called("tts_save")).toEqual([
    { settings: { ...speech, voice: "mykyta", readNames: false, device: "wasapi:1" } },
  ]);
  open("Прослухати");
  await expect.poll(() => called("tts_test")).toHaveLength(1);
});

test("помилка озвучування видима", async () => {
  await start();
  open("Chat TTS");
  await screen.findByText("Озвучування увімкнено");
  await act(() => emit("tts-status", {
    enabled: true, paused: false, current: null, queued: 2, error: { code: "no_device", message: "Пристрій недоступний" },
  }));
  expect(screen.getByRole("alert").textContent).toContain("Пристрій недоступний");
  expect(screen.getByText("У черзі: 2")).toBeTruthy();
});

test("без коду програма закрита, правильний код її відкриває", async () => {
  access = { state: "locked", error: null };
  render(<App />);
  const input = await screen.findByLabelText("Інвайт-код");
  expect(screen.queryByRole("navigation")).toBeNull();
  const submit = (code: string) => {
    fireEvent.change(input, { target: { value: code } });
    fireEvent.click(screen.getByRole("button", { name: "Активувати" }));
  };
  submit("XXXX");
  expect((await screen.findByRole("alert")).textContent).toContain("уже використано");
  submit("ABCD-EFGH-JKMN");
  expect(await screen.findByRole("navigation")).toBeTruthy();
});

test("скасований доступ закриває програму під час роботи", async () => {
  await start();
  access = { state: "locked", error: { code: "revoked", message: "Доступ скасовано." } };
  await act(() => emit("access-status", access));
  expect((await screen.findByRole("alert")).textContent).toContain("Доступ скасовано");
  expect(screen.queryByRole("navigation")).toBeNull();
});
