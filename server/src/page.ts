import { randomToken } from "./crypto";

const style = `
:root { color-scheme: dark; font: 15px/1.5 Inter, "Segoe UI", system-ui, sans-serif; background: #0e1116; color: #e8ebf0; }
body { margin: 0 auto; max-width: 860px; padding: 40px 20px; }
h1 { font-size: 20px; margin: 0 0 24px; }
form, #created { display: flex; flex-wrap: wrap; gap: 10px; align-items: end; padding: 16px; margin-bottom: 20px; background: #151a21; border: 1px solid #27303b; border-radius: 8px; }
label { display: grid; gap: 6px; flex: 1 1 180px; }
input, select, button { font: inherit; color: inherit; padding: 8px 12px; border-radius: 6px; border: 1px solid #27303b; background: #0e1116; }
button { cursor: pointer; background: #1d242e; }
button.main { background: #f2b33d; color: #0e1116; font-weight: 600; border-color: #f2b33d; }
button:disabled { opacity: .5; }
:focus-visible { outline: 2px solid #f2b33d; outline-offset: 2px; }
#created { align-items: center; border-color: #f2b33d; }
#code { font-size: 22px; font-weight: 600; letter-spacing: .08em; user-select: all; }
#error { color: #ff8a75; }
.wide { overflow-x: auto; }
table { width: 100%; border-collapse: collapse; }
th, td { text-align: left; padding: 10px 12px; border-bottom: 1px solid #27303b; white-space: nowrap; }
th, .muted { color: #9aa5b3; font-weight: 400; }
[hidden] { display: none !important; }`;

const script = `
const $ = (id) => document.getElementById(id);
const errors = {
  wrong_password: "Неправильний пароль.", too_many_attempts: "Забагато спроб. Зачекайте 15 хвилин.",
  no_password: "У Cloudflare не задано секрет ADMIN_PASSWORD або він коротший за 12 символів.",
};
let password = sessionStorage.getItem("password") ?? "";
const date = (ms) => ms ? new Date(ms).toLocaleString("uk-UA", { dateStyle: "short", timeStyle: "short" }) : "";

async function call(method, path, body) {
  const key = btoa(String.fromCharCode(...new TextEncoder().encode(password)));
  const response = await fetch(path, { method, headers: { Authorization: "Bearer " + key }, body: body && JSON.stringify(body) });
  const answer = await response.json();
  if (!response.ok) {
    if (response.status === 401) signOut();
    throw new Error(errors[answer.error] ?? "Сервер відхилив запит. Спробуйте ще раз.");
  }
  return answer;
}

function signOut() {
  password = "";
  sessionStorage.removeItem("password");
  $("login").hidden = false;
  $("panel").hidden = true;
}

function state(i) {
  if (i.revokedAt) return "Скасовано " + date(i.revokedAt);
  if (i.usedAt) return "Активовано " + date(i.usedAt);
  if (i.expiresAt && i.expiresAt < Date.now()) return "Строк минув";
  return i.expiresAt ? "Чекає до " + date(i.expiresAt) : "Чекає на активацію";
}

async function load() {
  const invites = await call("GET", "/admin/invites");
  $("login").hidden = true;
  $("panel").hidden = false;
  $("rows").replaceChildren(...invites.map((i) => {
    const row = document.createElement("tr");
    for (const text of [i.label, "…" + i.hint, state(i), date(i.seenAt)]) row.insertCell().textContent = text;
    const cell = row.insertCell();
    if (!i.revokedAt) {
      const button = document.createElement("button");
      button.textContent = "Скасувати";
      button.addEventListener("click", () => {
        if (confirm("Скасувати доступ для «" + i.label + "»? Програма в цієї людини перестане працювати.")) {
          void run(async () => { await call("POST", "/admin/revoke", { id: i.id }); await load(); });
        }
      });
      cell.append(button);
    }
    return row;
  }));
  $("empty").hidden = invites.length > 0;
}

async function run(action) {
  $("error").textContent = "";
  try { await action(); } catch (e) { $("error").textContent = e instanceof Error ? e.message : String(e); }
}

$("login").addEventListener("submit", (e) => {
  e.preventDefault();
  password = $("password").value;
  void run(async () => { await load(); sessionStorage.setItem("password", password); $("password").value = ""; });
});
$("create").addEventListener("submit", (e) => {
  e.preventDefault();
  void run(async () => {
    const { code } = await call("POST", "/admin/invites", { label: $("label").value, days: Number($("days").value) || null });
    $("code").textContent = code;
    $("created").hidden = false;
    $("label").value = "";
    await load();
  });
});
$("copy").addEventListener("click", () => void run(async () => {
  await navigator.clipboard.writeText($("code").textContent);
  $("copy").textContent = "Скопійовано";
  setTimeout(() => { $("copy").textContent = "Копіювати"; }, 2000);
}));
if (password) void run(load);`;

const html = (nonce: string) => `<!doctype html>
<html lang="uk">
<head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width"><meta name="robots" content="noindex">
<title>WHITEHOST TTS: інвайт-коди</title>
<style nonce="${nonce}">${style}</style>
</head>
<body>
<h1>Інвайт-коди WHITEHOST TTS</h1>
<form id="login">
  <label>Пароль власника <input id="password" type="password" autocomplete="current-password" required></label>
  <button class="main">Увійти</button>
</form>
<p id="error" role="alert"></p>
<main id="panel" hidden>
  <form id="create">
    <label>Для кого <input id="label" maxlength="60" required placeholder="Ім'я друга"></label>
    <label>Код діє <select id="days"><option value="7">7 днів</option><option value="30">30 днів</option><option value="">Без строку</option></select></label>
    <button class="main">Створити код</button>
  </form>
  <div id="created" hidden>
    <span id="code"></span><button id="copy">Копіювати</button>
    <span class="muted">Скопіюйте зараз: пізніше код не показується.</span>
  </div>
  <div class="wide"><table>
    <thead><tr><th>Для кого</th><th>Код</th><th>Стан</th><th>Остання перевірка</th><th></th></tr></thead>
    <tbody id="rows"></tbody>
  </table></div>
  <p id="empty" class="muted">Кодів ще немає.</p>
</main>
<script type="module" nonce="${nonce}">${script}</script>
</body>
</html>`;

export function page(): Response {
  const nonce = randomToken();
  return new Response(html(nonce), {
    headers: {
      "Content-Type": "text/html; charset=utf-8",
      "Cache-Control": "no-store",
      "Referrer-Policy": "no-referrer",
      "X-Content-Type-Options": "nosniff",
      "Content-Security-Policy":
        `default-src 'none'; connect-src 'self'; style-src 'nonce-${nonce}'; script-src 'nonce-${nonce}'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'`,
    },
  });
}
