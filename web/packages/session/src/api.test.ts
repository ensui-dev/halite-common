import { afterEach, describe, expect, it, vi } from "vitest";
import { API_TIMEOUT_MS, apiRequest, checkSettings, FRONTEND_SECRET_HEADER, type ApiSettings } from "./api";

const settings: ApiSettings = { baseUrl: "http://127.0.0.1:8080", secret: "s".repeat(32), cookieName: "__Host-halite" };

function fakeFetch(respond: (url: string, init: RequestInit) => Response) {
  const calls: { url: string; init: RequestInit }[] = [];
  const f = (async (url: string, init: RequestInit) => {
    calls.push({ url, init });
    return respond(url, init);
  }) as unknown as typeof fetch;
  return { f, calls };
}

const json = (status: number, body: unknown, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", ...headers } });

describe("checkSettings", () => {
  it("accepts only this machine, a long secret and a plain cookie name", () => {
    expect(checkSettings(settings)).toBe(settings);
    expect(() => checkSettings({ ...settings, baseUrl: "https://deploy.halite.sh" })).toThrow();
    expect(() => checkSettings({ ...settings, baseUrl: "http://10.0.0.2:8080" })).toThrow();
    expect(() => checkSettings({ ...settings, baseUrl: "http://localhost:8080" })).toThrow();
    expect(checkSettings({ ...settings, baseUrl: "http://[::1]:8080" }).baseUrl).toBe("http://[::1]:8080");
    expect(() => checkSettings({ ...settings, secret: "short" })).toThrow();
    expect(() => checkSettings({ ...settings, cookieName: "a=b; x" })).toThrow();
  });
});

describe("apiRequest", () => {
  it("forwards only the session cookie and the secret", async () => {
    const { f, calls } = fakeFetch(() => json(200, { servers: [] }, { etag: '"v1"' }));
    const r = await apiRequest(settings, "abc", "GET", "/api/v1/servers", { fetch: f });
    expect(r).toEqual({ ok: true, status: 200, data: { servers: [] }, etag: '"v1"' });
    const h = calls[0]!.init.headers as Record<string, string>;
    expect(calls[0]!.url).toBe("http://127.0.0.1:8080/api/v1/servers");
    expect(h.Cookie).toBe("__Host-halite=abc");
    expect(h[FRONTEND_SECRET_HEADER]).toBe(settings.secret);
    expect(calls[0]!.init.redirect).toBe("manual");
    expect(calls[0]!.init.cache).toBe("no-store");
  });

  it("sends no cookie when signed out", async () => {
    const { f, calls } = fakeFetch(() => json(401, { code: "invalid_token" }));
    const r = await apiRequest(settings, undefined, "GET", "/api/v1/servers", { fetch: f });
    expect((calls[0]!.init.headers as Record<string, string>).Cookie).toBeUndefined();
    expect(r).toEqual({ ok: false, problem: { kind: "signed-out", status: 401, code: "invalid_token" } });
  });

  it("refuses paths outside the app's API", async () => {
    const { f } = fakeFetch(() => json(200, {}));
    for (const bad of ["https://evil.example/api/v1/x", "//evil.example/api/v1", "/api/v1/../admin", "/healthz", "/api/v1/./x", "/api/v1/x\nHost: y",
      "/api/v1/%2e%2e/admin", "/api/v1/%2E%2e/%2e%2e/healthz", "/api/v1/.%2e/x", "/api/v1/%2fadmin", "/api/v1/%5c..%5cadmin"]) {
      await expect(apiRequest(settings, "abc", "GET", bad, { fetch: f }), bad).rejects.toThrow();
    }
  });

  it("sorts problems by whose they are (pattern 4)", async () => {
    const cases: [Response, object][] = [
      [json(422, { code: "validation", detail: "Fix the name.", errors: [{ field: "name", message: "Required." }, { bad: 1 }] }),
        { kind: "refused", status: 422, code: "validation", detail: "Fix the name.", errors: [{ field: "name", message: "Required." }] }],
      [json(429, { code: "rate_limited", detail: "Too many tries." }, { "retry-after": "30" }),
        { kind: "refused", status: 429, code: "rate_limited", detail: "Too many tries.", retryAfter: 30 }],
      [json(500, { detail: "Database unavailable." }), { kind: "server", status: 500, detail: "Database unavailable." }],
      [new Response("oops", { status: 502 }), { kind: "server", status: 502 }],
    ];
    for (const [res, problem] of cases) {
      const { f } = fakeFetch(() => res);
      expect(await apiRequest(settings, "abc", "POST", "/api/v1/x", { body: {}, fetch: f })).toEqual({ ok: false, problem });
    }
  });

  it("reports an app that doesn't answer as unreachable", async () => {
    const f = (async () => {
      throw new TypeError("fetch failed");
    }) as unknown as typeof fetch;
    expect(await apiRequest(settings, "abc", "GET", "/api/v1/servers", { fetch: f })).toEqual({
      ok: false,
      problem: { kind: "unreachable", status: 0 },
    });
  });

  it("passes ETags and idempotency keys through", async () => {
    const { f, calls } = fakeFetch(() => new Response(null, { status: 304 }));
    const r = await apiRequest(settings, "abc", "POST", "/api/v1/deploys", { ifNoneMatch: '"v1"', idempotencyKey: "k1", body: { a: 1 }, fetch: f });
    const h = calls[0]!.init.headers as Record<string, string>;
    expect(h["If-None-Match"]).toBe('"v1"');
    expect(h["Idempotency-Key"]).toBe("k1");
    expect(calls[0]!.init.body).toBe('{"a":1}');
    expect(r).toEqual({ ok: true, status: 304, data: undefined, etag: '"v1"' });
  });

  describe("time limit", () => {
    afterEach(() => {
      vi.restoreAllMocks();
    });

    // Answers after `ms`, unless the request's signal gives up first (as a real fetch does).
    const slowFetch = (ms: number, respond: () => Response = () => json(200, { id: "me" })) =>
      ((_url: string, init: RequestInit) =>
        new Promise<Response>((resolve, reject) => {
          const timer = setTimeout(() => resolve(respond()), ms);
          init.signal?.addEventListener("abort", () => {
            clearTimeout(timer);
            reject(init.signal!.reason);
          });
        })) as unknown as typeof fetch;

    it("reports an answer slower than the call's own limit as unreachable", async () => {
      const started = Date.now();
      const r = await apiRequest(settings, "abc", "GET", "/api/v1/me", { timeoutMs: 50, fetch: slowFetch(2_000) });
      expect(r).toEqual({ ok: false, problem: { kind: "unreachable", status: 0 } });
      expect(Date.now() - started).toBeLessThan(1_500);
    });

    it("counts a body that stops arriving against the limit too", async () => {
      // Headers arrive, then half the body, then nothing; a real fetch errors the body on abort.
      const f = ((_url: string, init: RequestInit) => {
        const body = new ReadableStream<Uint8Array>({
          start(c) {
            c.enqueue(new TextEncoder().encode('{"id":'));
            init.signal?.addEventListener("abort", () => c.error(init.signal!.reason));
          },
        });
        return Promise.resolve(new Response(body, { status: 200 }));
      }) as unknown as typeof fetch;
      expect(await apiRequest(settings, "abc", "GET", "/api/v1/me", { timeoutMs: 50, fetch: f })).toEqual({
        ok: false,
        problem: { kind: "unreachable", status: 0 },
      });
    });

    it("lets an answer inside the limit through", async () => {
      const r = await apiRequest(settings, "abc", "GET", "/api/v1/me", { timeoutMs: 1_000, fetch: slowFetch(10) });
      expect(r).toEqual({ ok: true, status: 200, data: { id: "me" } });
    });

    it("waits 20 s by default, and the option changes only its own call", async () => {
      expect(API_TIMEOUT_MS).toBe(20_000);
      const timeout = vi.spyOn(AbortSignal, "timeout");
      const { f } = fakeFetch(() => json(200, {}));
      await apiRequest(settings, "abc", "GET", "/api/v1/servers", { fetch: f });
      await apiRequest(settings, "abc", "GET", "/api/v1/me", { timeoutMs: 2_000, fetch: f });
      await apiRequest(settings, "abc", "GET", "/api/v1/servers", { fetch: f });
      expect(timeout.mock.calls).toEqual([[20_000], [2_000], [20_000]]);
    });

    it("refuses a limit that isn't a positive whole number of milliseconds", async () => {
      const { f, calls } = fakeFetch(() => json(200, {}));
      for (const bad of [0, -1, 1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
        await expect(apiRequest(settings, "abc", "GET", "/api/v1/me", { timeoutMs: bad, fetch: f }), String(bad)).rejects.toThrow(RangeError);
      }
      expect(calls).toHaveLength(0);
    });
  });
});
