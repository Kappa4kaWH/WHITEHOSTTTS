import type { StreamEvent, TwitchStatus, YoutubeStatus } from "./api";

const number = (digits: number) =>
  new Intl.NumberFormat("uk-UA", { minimumFractionDigits: digits, maximumFractionDigits: digits });
const one = number(1);
const whole = number(0);
const clock = new Intl.DateTimeFormat("uk-UA", { hour: "2-digit", minute: "2-digit" });
const day = new Intl.DateTimeFormat("uk-UA", { dateStyle: "long" });
const rules = new Intl.PluralRules("uk-UA");

export const percent = (value: number) => `${one.format(value)} %`;
export const megabytes = (bytes: number) => `${whole.format(bytes / 1024 / 1024)} МБ`;
export const time = (ms: number) => clock.format(ms);
export const date = (iso: string) => day.format(new Date(iso));

export function count(n: number, one: string, few: string, many: string): string {
  const form = { one, few }[rules.select(n) as "one" | "few"] ?? many;
  return `${whole.format(n)} ${form}`;
}

export function duration(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  if (minutes < 1) return "менше хвилини";
  const hours = Math.floor(minutes / 60);
  return hours ? `${hours} год ${minutes % 60} хв` : `${minutes} хв`;
}

/** Сума надходить у сотих частках валюти. */
function money(hundredths: number, currency: string): string {
  try {
    return new Intl.NumberFormat("uk-UA", { style: "currency", currency, minimumFractionDigits: 0 }).format(hundredths / 100);
  } catch {
    return `${hundredths / 100} ${currency}`;
  }
}

/** Ім'я окремо, щоб інтерфейс міг його виділити. Дієслова без роду. */
export function describeEvent({ kind, userName, amount, currency }: StreamEvent): { who: string; what: string } {
  const who = userName ?? "Анонім";
  const n = amount ?? 0;
  const sum = amount !== null && currency ? ` на ${money(amount, currency)}` : "";
  const what = (() => {
    switch (kind) {
      case "follow": return "тепер стежить за каналом";
      case "subscription": return "оформлює підписку";
      case "resubscription": return `продовжує підписку, разом ${count(n, "місяць", "місяці", "місяців")}`;
      case "gift_subscription": return `дарує ${count(n, "підписку", "підписки", "підписок")}`;
      case "bits": return `надсилає ${count(n, "біт", "біти", "бітів")}`;
      case "raid": return `приходить із рейдом, ${count(n, "глядач", "глядачі", "глядачів")}`;
      case "super_chat": return `надсилає Super Chat${sum}`;
      case "super_sticker": return `надсилає Super Sticker${sum}`;
      case "membership": return n > 1
        ? `продовжує спонсорство, разом ${count(n, "місяць", "місяці", "місяців")}` : "стає спонсором каналу";
      default: return "підтримує канал";
    }
  })();
  return { who, what };
}

export type Tone = "good" | "wait" | "bad" | "off";

export function describeStatus(status?: TwitchStatus | YoutubeStatus): { text: string; tone: Tone } {
  switch (status?.state) {
    case "connected": return { text: "Підключено", tone: "good" };
    case "waiting": return { text: "Очікує на трансляцію", tone: "wait" };
    case "connecting": return { text: "Підключення…", tone: "wait" };
    case "awaiting_user": return { text: "Очікує підтвердження в браузері", tone: "wait" };
    case "reconnecting": return { text: "Відновлює з'єднання", tone: "bad" };
    case "disabled": return { text: "Вимкнено", tone: "off" };
    case "signed_out": return { text: "Вхід не виконано", tone: "off" };
    default: return { text: "…", tone: "off" };
  }
}
