/**
 * The Content-Security-Policy every Halite web app sends (plan section 2, C.11 as amended): public
 * pages use hashes alone, so their Partial Prerendering shell stays cacheable; signed-in pages,
 * rendered per request, add a nonce.
 *
 * Scripts run only from the app's own origin, when their SHA-256 is listed (the theme script from
 * @halite/chrome and the build's fixed scripts), or, on signed-in pages rendered per request, when
 * they carry this request's nonce. Never 'unsafe-inline' (the owner's option B, 2026-12-07).
 * Styles come only from the app's own files; Halite's code sets no inline styles (the lint rules
 * ban them), and the few fixed `style` attributes and `<style>` elements React Aria adds are
 * allowed by the hash of each exact text.
 */

import { createHash } from "node:crypto";

export type CspOptions = {
  /** `sha256-…` sources (without quotes) for the fixed inline scripts the pages carry. */
  scriptHashes: readonly string[];
  /**
   * Signed-in pages only (C.11 amended, option B): this request's nonce, which Next.js puts on the
   * scripts it renders per request (the holes' streamed data). Public pages pass none and rely on
   * hashes alone, so their shell stays cacheable. Base64, at least 128 bits.
   */
  nonce?: string;
  /**
   * Exact `style` attribute values the server-rendered HTML may carry, allowed by hash with
   * `style-src-attr 'unsafe-hashes'`. Halite's own code sets none (the lint rules ban them); React
   * Aria Components renders a few fixed ones (visually hidden inputs), listed in @halite/ui's
   * STYLE_ATTRIBUTES and checked by its tests.
   */
  styleAttributes?: readonly string[];
  /**
   * Exact text of `<style>` elements scripts may add, allowed by hash in `style-src`: React
   * Aria's, listed in @halite/ui's STYLE_ELEMENTS and checked by its tests.
   */
  styleElements?: readonly string[];
  /** Origins the browser may connect to besides its own (none by default). */
  connect?: readonly string[];
  /** Origins forms may post to besides the app's own (for example Halite ID's sign-in). */
  formAction?: readonly string[];
  /** Served over HTTPS: adds `upgrade-insecure-requests`. */
  https: boolean;
  /**
   * `next dev` only: React's development build needs `eval` for its stack traces. Never set in a
   * production build; `buildCsp` refuses it when NODE_ENV is "production".
   */
  development?: boolean;
};

const HASH = /^sha(256|384|512)-[A-Za-z0-9+/]+={0,2}$/;
const ORIGIN = /^https:\/\/[a-z0-9.-]+(:\d+)?$/;

export function buildCsp(options: CspOptions): string {
  for (const h of options.scriptHashes) {
    if (!HASH.test(h)) throw new Error(`not a CSP hash source: ${h}`);
  }
  for (const o of [...(options.connect ?? []), ...(options.formAction ?? [])]) {
    if (!ORIGIN.test(o)) throw new Error(`not an https origin: ${o}`);
  }
  if (options.nonce !== undefined && !/^[A-Za-z0-9+/]{22,}={0,2}$/.test(options.nonce)) {
    throw new Error("a nonce must be base64 with at least 128 bits");
  }
  if (options.development && process.env.NODE_ENV === "production") {
    throw new Error("the development CSP can't be used in a production build");
  }
  const hashes = [...new Set(options.scriptHashes)].map((h) => `'${h}'`);
  const styleHashes = [...new Set(options.styleAttributes ?? [])].map((v) => `'${sha256SourceSync(v)}'`);
  const styleElementHashes = [...new Set(options.styleElements ?? [])].map((v) => `'${sha256SourceSync(v)}'`);
  const directives: [string, string[]][] = [
    ["default-src", ["'self'"]],
    ["script-src", ["'self'", ...(options.nonce ? [`'nonce-${options.nonce}'`] : []), ...hashes, ...(options.development ? ["'unsafe-eval'"] : [])]],
    ["style-src", ["'self'", ...styleElementHashes]],
    ...(styleHashes.length ? ([["style-src-attr", ["'unsafe-hashes'", ...styleHashes]]] as [string, string[]][]) : []),
    ["img-src", ["'self'", "data:"]],
    ["font-src", ["'self'"]],
    ["connect-src", ["'self'", ...(options.connect ?? [])]],
    ["form-action", ["'self'", ...(options.formAction ?? [])]],
    ["frame-ancestors", ["'none'"]],
    ["base-uri", ["'none'"]],
    ["object-src", ["'none'"]],
    ["manifest-src", ["'self'"]],
    ["worker-src", ["'self'"]],
  ];
  const policy = directives.map(([name, values]) => `${name} ${values.join(" ")}`);
  if (options.https) policy.push("upgrade-insecure-requests");
  return policy.join("; ");
}

/** A fresh nonce for one request: 128 random bits, base64. */
export function newNonce(): string {
  return Buffer.from(crypto.getRandomValues(new Uint8Array(16))).toString("base64");
}

/** The `sha256-…` source for an exact text, computed on the server (Node). */
export function sha256SourceSync(text: string): string {
  return `sha256-${createHash("sha256").update(text, "utf8").digest("base64")}`;
}

/** The `sha256-…` source for an inline script's exact text. */
export async function sha256Source(text: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return `sha256-${Buffer.from(digest).toString("base64")}`;
}
