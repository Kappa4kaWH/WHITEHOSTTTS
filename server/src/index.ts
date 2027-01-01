import { sameSecret } from "./crypto";
import { Invites } from "./invites";
import { page } from "./page";
import { aboutPage, privacyPage } from "./public";

export { Invites };

const MIN_PASSWORD = 12;
const MAX_BODY = 2000;

interface Env {
  INVITES: DurableObjectNamespace<Invites>;
  /** Секрет, який власник задає в Cloudflare. */
  ADMIN_PASSWORD?: string;
  /** Ключі застосунку Google для YouTube. Програма отримує їх лише з дійсним доступом. */
  GOOGLE_CLIENT_ID?: string;
  GOOGLE_CLIENT_SECRET?: string;
}

class Refused extends Error {
  constructor(readonly status: number, readonly code: string) { super(code); }
}

const json = (body: unknown, status = 200) =>
  Response.json(body, { status, headers: { "Cache-Control": "no-store" } });

async function read(request: Request): Promise<Record<string, unknown>> {
  const text = await request.text();
  if (text.length > MAX_BODY) throw new Refused(413, "too_large");
  try {
    const body: unknown = JSON.parse(text);
    if (typeof body === "object" && body !== null) return body as Record<string, unknown>;
  } catch { /* нижче */ }
  throw new Refused(400, "bad_request");
}

function text(value: unknown, max: number): string {
  if (typeof value !== "string" || !value.trim() || value.length > max) throw new Refused(400, "bad_request");
  return value.trim();
}

/** Пароль надходить у base64, бо заголовок не вміщує кирилицю. */
function password(request: Request): string {
  const value = request.headers.get("Authorization")?.replace(/^Bearer /, "") ?? "";
  try {
    return new TextDecoder().decode(Uint8Array.from(atob(value), (c) => c.charCodeAt(0)));
  } catch {
    return "";
  }
}

async function requireOwner(request: Request, env: Env, invites: DurableObjectStub<Invites>) {
  const expected = env.ADMIN_PASSWORD ?? "";
  if (expected.length < MIN_PASSWORD) throw new Refused(503, "no_password");
  const client = request.headers.get("CF-Connecting-IP") ?? "local";
  if (await invites.isLimited(client)) throw new Refused(429, "too_many_attempts");
  if (await sameSecret(password(request), expected)) return;
  await invites.failed(client);
  throw new Refused(401, "wrong_password");
}

async function route(request: Request, env: Env): Promise<Response> {
  const { pathname } = new URL(request.url);
  const invites = env.INVITES.getByName("main");
  const call = `${request.method} ${pathname}`;
  switch (call) {
    case "GET /":
      return page();
    case "GET /about":
      return aboutPage();
    case "GET /privacy":
      return privacyPage();
    case "POST /v1/activate": {
      const result = await invites.activate(text((await read(request)).code, 40));
      return "token" in result ? json(result) : json({ error: result.denied }, 403);
    }
    case "POST /v1/check":
      return json({ active: await invites.check(text((await read(request)).token, 100)) });
    case "POST /v1/google": {
      if (!(await invites.check(text((await read(request)).token, 100)))) throw new Refused(403, "revoked");
      if (!env.GOOGLE_CLIENT_ID || !env.GOOGLE_CLIENT_SECRET) throw new Refused(503, "not_configured");
      return json({ id: env.GOOGLE_CLIENT_ID.trim(), secret: env.GOOGLE_CLIENT_SECRET.trim() });
    }
  }
  if (!pathname.startsWith("/admin/")) throw new Refused(404, "not_found");
  await requireOwner(request, env, invites);
  switch (call) {
    case "GET /admin/invites":
      return json(await invites.list());
    case "POST /admin/invites": {
      const body = await read(request);
      const { days } = body;
      if (days !== null && !(Number.isInteger(days) && Number(days) > 0 && Number(days) <= 365)) throw new Refused(400, "bad_request");
      return json({ code: await invites.create(text(body.label, 60), days as number | null) });
    }
    case "POST /admin/revoke": {
      const { id } = await read(request);
      if (!Number.isInteger(id)) throw new Refused(400, "bad_request");
      await invites.revoke(Number(id));
      return json({});
    }
    default:
      throw new Refused(404, "not_found");
  }
}

export default {
  async fetch(request, env) {
    try {
      return await route(request, env);
    } catch (error) {
      if (error instanceof Refused) return json({ error: error.code }, error.status);
      console.error(error);
      return json({ error: "internal" }, 500);
    }
  },
} satisfies ExportedHandler<Env>;
