import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test } from "vitest";
import App from "./App";
import type { Settings } from "./lib/api";
import { duration, megabytes, percent } from "./lib/format";
import { pages } from "./pages/registry";

let stored: Settings;
let failSave: boolean;

beforeEach(() => {
  stored = { autostart: false, closeToTray: true, startMinimized: false };
  failSave = false;
  mockIPC((cmd, args) => {
    switch (cmd) {
      case "app_info": return { version: "1.2.3", uptimeSeconds: 120 };
      case "get_metrics":
        return { cpuPercent: 1.25, memoryBytes: 150 * 1024 ** 2, coreMemoryBytes: 30 * 1024 ** 2, processCount: 6 };
      case "get_settings": return stored;
      case "save_settings":
        if (failSave) throw { code: "autostart", message: "Windows не дозволила змінити автозапуск." };
        return (stored = (args as { view: Settings }).view);
      default: throw new Error(`unexpected ${cmd}`);
    }
  });
});

afterEach(() => {
  cleanup();
  clearMocks();
});

const open = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

test("показує всі 9 вкладок, і кожна відкривається", () => {
  render(<App />);
  expect(pages).toHaveLength(9);
  for (const page of pages) {
    open(page.title);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(page.title);
  }
});

test("Dashboard показує виміряні значення", async () => {
  render(<App />);
  expect(await screen.findByText("150 МБ")).toBeTruthy();
  expect(screen.getByText("30 МБ")).toBeTruthy();
});

test("зміна налаштування зберігається", async () => {
  render(<App />);
  open("Settings");
  const toggle = await screen.findByRole<HTMLInputElement>("switch", { name: /Згортати в трей/ });
  expect(toggle.checked).toBe(true);
  fireEvent.click(toggle);
  await expect.poll(() => stored.closeToTray).toBe(false);
  await expect.poll(() => toggle.checked).toBe(false);
});

test("помилка збереження видима, перемикач лишається старим", async () => {
  failSave = true;
  render(<App />);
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
