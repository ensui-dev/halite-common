/**
 * The backend-for-frontend glue (plan section 5, Option A, chosen by the owner): the Rust app keeps
 * the session. The Next.js server forwards only the person's session cookie to its own Rust app on
 * 127.0.0.1, with a shared secret header proving the call came from the local frontend, and
 * renders with the answer. Next.js holds no tokens and no session store; the Rust API decides every
 * authorisation.
 *
 * This file has no Next.js dependency, so it's tested on its own; `./next` reads the cookie and the
 * settings from the request and the environment.
 */

/** The header carrying the frontend's shared secret. The Rust app refuses session-cookie API calls without it. */
export const FRONTEND_SECRET_HEADER = "Halite-Frontend-Secret";

/** How long to wait for the Rust app by default (pattern 4's "didn't answer in 20 s"). Override per call with `timeoutMs`. */
export const API_TIMEOUT_MS = 20_000;

/** The options every call takes, in `apiRequest` and `@halite/session/next`'s `api()`. */
export type ApiCallOptions = {
  /** A JSON body; sent with `Content-Type: application/json`. */
  body?: unknown;
  /** An ETag from an earlier answer: a 304 comes back as `ok` with no data. */
  ifNoneMatch?: string;
  idempotencyKey?: string;
  /**
   * How long to wait for this call, in milliseconds, before it counts as `unreachable`. Defaults to
   * `API_TIMEOUT_MS` (20 s). A shorter limit suits a call the page's frame waits on: `/me` is local
   * and answers in milliseconds, so the layout gives it 2 s and draws without it after that.
   * Covers the whole answer, headers and body.
   */
  timeoutMs?: number;
};

export type ApiSettings = {
  /** The Rust app's own address, `http://127.0.0.1:<port>` (never another host). */
  baseUrl: string;
  /** The shared secret, from the environment; at least 32 characters. */
  secret: string;
  /** The session cookie's name (`__Host-halite` for Halite Deploy over HTTPS). */
  cookieName: string;
};

/** A field error from `errors: [{field, message}]` (pattern 13). */
export type FieldError = { field: string; message: string };

/**
 * Why a call didn't succeed, in pattern 4's terms: whose problem it is decides the copy.
 * - `unreachable`: the Rust app didn't answer (not running, timed out);
 * - `server`: it answered 5xx, or a problem without a code;
 * - `refused`: it answered 4xx with a code (`validation`, `conflict`, `rate_limited`,
 *   `reauthentication_required`, `insufficient_role`, `not_found`…), handled where it happened;
 * - `signed-out`: 401, so the page sends the person to sign in.
 */
export type ApiProblem = {
  kind: "unreachable" | "server" | "refused" | "signed-out";
  status: number;
  code?: string;
  /** The server's sentence, written for people. Never raw system text. */
  detail?: string;
  errors?: FieldError[];
  /** Seconds, from `Retry-After` on `rate_limited`. */
  retryAfter?: number;
};

export type ApiResult<T> = { ok: true; status: number; data: T; etag?: string } | { ok: false; problem: ApiProblem };

// Literal loopback addresses only: `localhost` goes through name resolution (/etc/hosts, resolvers),
// so a misconfiguration could send the cookie and the secret off this machine.
const LOCAL = /^http:\/\/(127\.0\.0\.1|\[::1\]):\d{1,5}$/;
const PATH = /^\/api\/v1\/[A-Za-z0-9._~!$&'()*+,;=:@%/-]*(\?[A-Za-z0-9._~!$&'()*+,;=:@%/?-]*)?$/;

/** Checks the settings once, at start-up, so a mistake fails loudly instead of leaking a cookie. */
export function checkSettings(s: ApiSettings): ApiSettings {
  if (!LOCAL.test(s.baseUrl)) throw new Error(`the API address must be this machine (http://127.0.0.1:<port>), not ${s.baseUrl}`);
  if (s.secret.length < 32) throw new Error("the frontend secret must be at least 32 characters");
  if (!/^[A-Za-z0-9_-]+$/.test(s.cookieName)) throw new Error(`not a cookie name: ${s.cookieName}`);
  return s;
}

/**
 * The URL for an API path, refusing anything that would leave the app's own /api/v1 (no SSRF and
 * no leaking the cookie and secret to another route). Checked on the URL as fetch will parse it,
 * because the URL parser turns `%2e%2e` into `..`; encoded dots and slashes are refused outright.
 */
function apiUrl(baseUrl: string, path: string): string {
  const bad = () => new Error(`not an API path: ${path}`);
  if (!PATH.test(path) || /%2e|%2f|%5c/i.test(path)) throw bad();
  const segments = (path.split("?")[0] ?? "").split("/");
  if (segments.some((seg) => seg === ".." || seg === ".")) throw bad();
  const base = new URL(baseUrl);
  const url = new URL(path, base);
  if (url.origin !== base.origin || !url.pathname.startsWith("/api/v1/") || url.pathname.includes("/../")) throw bad();
  return url.href;
}

async function problemFrom(res: Response): Promise<ApiProblem> {
  let body: { code?: unknown; detail?: unknown; errors?: unknown } = {};
  try {
    body = (await res.json()) as typeof body;
  } catch {
    // No problem document: the status alone decides.
  }
  const code = typeof body.code === "string" ? body.code : undefined;
  const detail = typeof body.detail === "string" ? body.detail : undefined;
  const errors = Array.isArray(body.errors)
    ? body.errors.filter((e): e is FieldError => typeof e?.field === "string" && typeof e?.message === "string")
    : undefined;
  const retry = Number(res.headers.get("retry-after"));
  const kind: ApiProblem["kind"] = res.status === 401 ? "signed-out" : res.status >= 500 || !code ? "server" : "refused";
  return {
    kind,
    status: res.status,
    ...(code ? { code } : {}),
    ...(detail ? { detail } : {}),
    ...(errors?.length ? { errors } : {}),
    ...(Number.isFinite(retry) && retry > 0 ? { retryAfter: retry } : {}),
  };
}

const unreachable = (): { ok: false; problem: ApiProblem } => ({ ok: false, problem: { kind: "unreachable", status: 0 } });

/**
 * One call to the app's API on behalf of the person whose session cookie it carries. Only that
 * cookie is forwarded, never the browser's other cookies or headers.
 */
export async function apiRequest<T>(
  settings: ApiSettings,
  sessionCookie: string | undefined,
  method: "GET" | "POST" | "PUT" | "PATCH" | "DELETE",
  path: string,
  options: ApiCallOptions & { fetch?: typeof fetch } = {},
): Promise<ApiResult<T>> {
  const url = apiUrl(settings.baseUrl, path);
  const timeoutMs = options.timeoutMs ?? API_TIMEOUT_MS;
  if (!Number.isSafeInteger(timeoutMs) || timeoutMs <= 0) throw new RangeError(`not a time limit in milliseconds: ${timeoutMs}`);
  const signal = AbortSignal.timeout(timeoutMs);
  const headers: Record<string, string> = {
    Accept: "application/json",
    [FRONTEND_SECRET_HEADER]: settings.secret,
  };
  if (sessionCookie) headers.Cookie = `${settings.cookieName}=${sessionCookie}`;
  if (options.body !== undefined) headers["Content-Type"] = "application/json";
  if (options.ifNoneMatch) headers["If-None-Match"] = options.ifNoneMatch;
  if (options.idempotencyKey) headers["Idempotency-Key"] = options.idempotencyKey;
  let res: Response;
  try {
    res = await (options.fetch ?? fetch)(url, {
      method,
      headers,
      ...(options.body !== undefined ? { body: JSON.stringify(options.body) } : {}),
      cache: "no-store",
      redirect: "manual",
      signal,
    });
  } catch {
    return unreachable();
  }
  if (res.status === 304) return { ok: true, status: 304, data: undefined as T, ...(options.ifNoneMatch ? { etag: options.ifNoneMatch } : {}) };
  if (!res.ok) return { ok: false, problem: await problemFrom(res) };
  const etag = res.headers.get("etag") ?? undefined;
  let data: T;
  try {
    data = (res.status === 204 ? undefined : await res.json()) as T;
  } catch (e) {
    // A body that stops arriving past the limit is the same as no answer; a malformed one is a bug.
    if (signal.aborted) return unreachable();
    throw e;
  }
  return { ok: true, status: res.status, data, ...(etag ? { etag } : {}) };
}
