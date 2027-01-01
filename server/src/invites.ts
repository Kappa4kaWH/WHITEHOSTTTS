import { DurableObject } from "cloudflare:workers";
import { normalizeCode, randomCode, randomToken, sha256 } from "./crypto";

const DAY = 86_400_000;
const MAX_FAILURES = 10;
const FAILURE_WINDOW = 15 * 60_000;

export type Denied = "unknown" | "used" | "expired" | "revoked";

export interface Invite {
  id: number;
  label: string;
  hint: string;
  createdAt: number;
  expiresAt: number | null;
  usedAt: number | null;
  seenAt: number | null;
  revokedAt: number | null;
}

type Row = Record<string, SqlStorageValue>;

const toInvite = (row: Row): Invite => ({
  id: Number(row.id), label: String(row.label), hint: String(row.hint), createdAt: Number(row.created_at),
  expiresAt: row.expires_at as number | null, usedAt: row.used_at as number | null,
  seenAt: row.seen_at as number | null, revokedAt: row.revoked_at as number | null,
});

/** Єдине сховище кодів. Запити SQL тут синхронні, тому один код не активують двічі. */
export class Invites extends DurableObject {
  private readonly sql = this.ctx.storage.sql;
  private readonly failures = new Map<string, number[]>();

  constructor(ctx: DurableObjectState, env: Cloudflare.Env) {
    super(ctx, env);
    // Коди й токени зберігаємо лише як хеш.
    this.sql.exec(`CREATE TABLE IF NOT EXISTS invites (
      id INTEGER PRIMARY KEY, label TEXT NOT NULL, hint TEXT NOT NULL,
      code_hash TEXT NOT NULL UNIQUE, token_hash TEXT UNIQUE,
      created_at INTEGER NOT NULL, expires_at INTEGER, used_at INTEGER, seen_at INTEGER, revoked_at INTEGER)`);
  }

  async create(label: string, days: number | null): Promise<string> {
    const code = randomCode();
    const hash = await sha256(normalizeCode(code));
    const now = Date.now();
    this.sql.exec(
      "INSERT INTO invites (label, hint, code_hash, created_at, expires_at) VALUES (?, ?, ?, ?, ?)",
      label, code.slice(-4), hash, now, days && now + days * DAY,
    );
    return code;
  }

  async activate(code: string): Promise<{ token: string } | { denied: Denied }> {
    const hash = await sha256(normalizeCode(code));
    const token = randomToken();
    const tokenHash = await sha256(token);
    const now = Date.now();
    const row = this.sql.exec("SELECT * FROM invites WHERE code_hash = ?", hash).toArray()[0];
    if (!row) return { denied: "unknown" };
    const invite = toInvite(row);
    if (invite.revokedAt) return { denied: "revoked" };
    if (invite.usedAt) return { denied: "used" };
    if (invite.expiresAt && invite.expiresAt < now) return { denied: "expired" };
    this.sql.exec("UPDATE invites SET used_at = ?, seen_at = ?, token_hash = ? WHERE id = ?", now, now, tokenHash, invite.id);
    return { token };
  }

  async check(token: string): Promise<boolean> {
    const hash = await sha256(token);
    const found = this.sql.exec(
      "UPDATE invites SET seen_at = ? WHERE token_hash = ? AND revoked_at IS NULL RETURNING id", Date.now(), hash,
    );
    return found.toArray().length === 1;
  }

  list(): Invite[] {
    return this.sql.exec("SELECT * FROM invites ORDER BY id DESC").toArray().map(toInvite);
  }

  revoke(id: number): void {
    this.sql.exec("UPDATE invites SET revoked_at = ? WHERE id = ? AND revoked_at IS NULL", Date.now(), id);
  }

  /** Захист сторінки власника від підбору пароля. */
  isLimited(client: string): boolean {
    return this.recent(client).length >= MAX_FAILURES;
  }

  failed(client: string): void {
    if (this.failures.size > 1000) this.failures.clear();
    this.failures.set(client, [...this.recent(client), Date.now()]);
  }

  private recent(client: string): number[] {
    return (this.failures.get(client) ?? []).filter((at) => at > Date.now() - FAILURE_WINDOW);
  }
}
