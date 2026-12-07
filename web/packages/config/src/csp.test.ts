import { describe, expect, it } from "vitest";
import { buildCsp, newNonce, sha256Source, sha256SourceSync } from "./csp";

describe("buildCsp", () => {
  it("allows only the app's own files and the listed script hashes", () => {
    const csp = buildCsp({ scriptHashes: ["sha256-abc+/="], https: true });
    expect(csp).toBe(
      "default-src 'self'; script-src 'self' 'sha256-abc+/='; style-src 'self'; img-src 'self' data:; " +
        "font-src 'self'; connect-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'; " +
        "object-src 'none'; manifest-src 'self'; worker-src 'self'; upgrade-insecure-requests",
    );
    expect(csp).not.toMatch(/unsafe-inline|unsafe-eval|nonce-/);
  });

  it("refuses anything that isn't a hash or an https origin", () => {
    expect(() => buildCsp({ scriptHashes: ["'unsafe-inline'"], https: true })).toThrow();
    expect(() => buildCsp({ scriptHashes: [], connect: ["http://evil.example"], https: true })).toThrow();
    expect(() => buildCsp({ scriptHashes: [], formAction: ["https://id.halite.sh/x"], https: true })).toThrow();
  });

  it("adds eval only for the development server", () => {
    expect(buildCsp({ scriptHashes: [], https: false, development: true })).toContain("'unsafe-eval'");
    expect(buildCsp({ scriptHashes: [], https: false })).not.toContain("upgrade-insecure-requests");
  });

  it("lists extra origins for connections and form posts", () => {
    const csp = buildCsp({ scriptHashes: [], connect: ["https://id.halite.sh"], formAction: ["https://id.halite.sh"], https: true });
    expect(csp).toContain("connect-src 'self' https://id.halite.sh");
    expect(csp).toContain("form-action 'self' https://id.halite.sh");
  });
});

describe("nonces (signed-in pages)", () => {
  it("adds this request's nonce beside the hashes, never strict-dynamic or unsafe-inline", () => {
    const nonce = newNonce();
    const csp = buildCsp({ scriptHashes: ["sha256-abc="], nonce, https: true });
    expect(csp).toContain(`script-src 'self' 'nonce-${nonce}' 'sha256-abc='`);
    expect(csp).not.toMatch(/strict-dynamic|unsafe-inline/);
  });

  it("are fresh, 128-bit and well formed", () => {
    const a = newNonce();
    expect(a).not.toBe(newNonce());
    expect(Buffer.from(a, "base64")).toHaveLength(16);
    expect(() => buildCsp({ scriptHashes: [], nonce: "short", https: true })).toThrow();
    expect(() => buildCsp({ scriptHashes: [], nonce: "x' 'unsafe-inline", https: true })).toThrow();
  });
});

describe("style elements", () => {
  it("allows each listed style element by its hash in style-src", () => {
    const text = "@layer {\n  * {\n    overscroll-behavior: contain;\n  }\n}";
    const csp = buildCsp({ scriptHashes: [], styleElements: [text, text], https: true });
    expect(csp).toContain("style-src 'self' 'sha256-gYiS/BvZvRcK27JIXTuwhZ3hs2+VJ1X+2gUlE+farlg='; ");
    expect(csp).not.toContain("unsafe-inline");
  });
});

describe("style attributes", () => {
  it("are allowed only by the hash of each exact value", () => {
    const csp = buildCsp({ scriptHashes: [], styleAttributes: ["display:none", "display:none"], https: true });
    expect(csp).toContain(`style-src-attr 'unsafe-hashes' '${sha256SourceSync("display:none")}'`);
    expect(csp.match(/sha256-/g)).toHaveLength(1);
    expect(buildCsp({ scriptHashes: [], https: true })).not.toContain("style-src-attr");
  });
});

describe("sha256Source", () => {
  it("matches the browser's hash of the exact script text", async () => {
    // printf 'alert(1)' | openssl dgst -sha256 -binary | base64
    expect(await sha256Source("alert(1)")).toBe("sha256-bhHHL3z2vDgxUt0W3dWQOrprscmda2Y5pLsLg4GF+pI=");
    expect(sha256SourceSync("alert(1)")).toBe("sha256-bhHHL3z2vDgxUt0W3dWQOrprscmda2Y5pLsLg4GF+pI=");
  });
});
