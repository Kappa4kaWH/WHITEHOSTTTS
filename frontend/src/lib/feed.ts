import type { AppEvent, Feed } from "./api";

export const MAX_MESSAGES = 500;
const MAX_EVENTS = 500;
const MAX_HELD = 100;

const add = <T extends { id: string }>(list: T[], item: T, max: number) =>
  list.some((x) => x.id === item.id) ? list : [...list, item].slice(-max);

export function applyEvent(feed: Feed, event: AppEvent): Feed {
  switch (event.type) {
    case "chat":
      return { ...feed, messages: add(feed.messages, event.data, MAX_MESSAGES) };
    case "stream":
      return { ...feed, events: add(feed.events, event.data, MAX_EVENTS) };
    case "held":
      return { ...feed, held: add(feed.held, event.data, MAX_HELD) };
    case "held_resolved":
      return { ...feed, held: feed.held.filter((m) => m.id !== event.data) };
    case "removal": {
      const { platform, removed } = event.data;
      const hit = (m: Feed["messages"][number]) =>
        m.platform === platform &&
        (removed.scope === "all" || removed.id === (removed.scope === "user" ? m.author.id : m.id));
      return { ...feed, messages: feed.messages.filter((m) => !hit(m)) };
    }
  }
}

/** Історія з ядра плюс те, що надійшло, доки вона завантажувалася. */
export const mergeFeed = (history: Feed, pending: AppEvent[]): Feed =>
  pending.reduce(applyEvent, {
    messages: history.messages.slice(-MAX_MESSAGES),
    events: history.events.slice(-MAX_EVENTS),
    held: history.held,
  });
