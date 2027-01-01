import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { unstable_dev } from "wrangler";

const PASSWORD = "довгий пароль власника";
let worker;

before(async () => {
  worker = await unstable_dev("src/index.ts", {
    config: "wrangler.jsonc", persist: false, logLevel: "error",
    vars: { ADMIN_PASSWORD: PASSWORD, GOOGLE_CLIENT_ID: "google-id", GOOGLE_CLIENT_SECRET: "google-secret" }, experimental: { disableExperimentalWarning: true },
  });
});
after(() => worker?.stop());

async function call(method, path, body, password) {
  const headers = password ? { Authorization: `Bearer ${Buffer.from(password).toString("base64")}` } : {};
  const response = await worker.fetch(path, { method, headers, body: body && JSON.stringify(body) });
  return { status: response.status, body: await response.json() };
}
const admin = (method, path, body) => call(method, path, body, PASSWORD);
const create = async (label) => (await admin("POST", "/admin/invites", { label, days: 7 })).body.code;

test("код діє один раз, скасування забирає доступ", async () => {
  const code = await create("Олена");
  assert.match(code, /^[2-9A-Z]{4}-[2-9A-Z]{4}-[2-9A-Z]{4}$/);
  const first = await call("POST", "/v1/activate", { code: code.toLowerCase().replaceAll("-", " ") });
  assert.equal(first.status, 200);
  const { token } = first.body;
  assert.deepEqual((await call("POST", "/v1/check", { token })).body, { active: true });
  assert.deepEqual(await call("POST", "/v1/activate", { code }), { status: 403, body: { error: "used" } });

  assert.deepEqual((await call("POST", "/v1/google", { token })).body, { id: "google-id", secret: "google-secret" });

  const [invite] = (await admin("GET", "/admin/invites")).body;
  assert.equal(invite.label, "Олена");
  assert.ok(invite.usedAt && !JSON.stringify(invite).includes(token));
  await admin("POST", "/admin/revoke", { id: invite.id });
  assert.deepEqual((await call("POST", "/v1/check", { token })).body, { active: false });
  for (const dead of [token, "вигаданий"]) {
    assert.deepEqual(await call("POST", "/v1/google", { token: dead }), { status: 403, body: { error: "revoked" } });
  }
});

test("одночасні активації: виграє одна", async () => {
  const code = await create("Ігор");
  const results = await Promise.all(Array.from({ length: 8 }, () => call("POST", "/v1/activate", { code })));
  assert.equal(results.filter((r) => r.status === 200).length, 1);
});

test("невідомі й скасовані коди та зіпсовані запити відхиляються", async () => {
  assert.equal((await call("POST", "/v1/activate", { code: "AAAA-BBBB-CCCC" })).body.error, "unknown");
  const code = await create("Скасований");
  const [{ id }] = (await admin("GET", "/admin/invites")).body;
  await admin("POST", "/admin/revoke", { id });
  assert.equal((await call("POST", "/v1/activate", { code })).body.error, "revoked");
  assert.equal((await call("POST", "/v1/activate", { code: 5 })).status, 400);
  assert.equal((await call("POST", "/v1/check", [])).status, 400);
  assert.equal((await admin("POST", "/admin/invites", { label: "x", days: -1 })).status, 400);
  assert.equal((await call("GET", "/щось")).status, 404);
});

test("сторінка відкривається, а дані без пароля ні", async () => {
  const page = await worker.fetch("/");
  assert.match(page.headers.get("Content-Security-Policy"), /default-src 'none'/);
  assert.match(await page.text(), /Інвайт-коди/);
  assert.equal((await call("GET", "/admin/invites")).status, 401);
  for (let i = 0; i < 9; i++) await call("GET", "/admin/invites", undefined, "не той");
  assert.equal((await call("GET", "/admin/invites", undefined, PASSWORD)).status, 429);
});

test("публічні сторінки відкриваються без пароля", async () => {
  for (const [path, heading] of [["/about", "WHITEHOST TTS"], ["/privacy", "Політика приватності"]]) {
    const response = await worker.fetch(path);
    assert.equal(response.status, 200);
    assert.ok((await response.text()).includes(`<h1>${heading}`));
  }
});
