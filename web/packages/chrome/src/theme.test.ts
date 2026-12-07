import { describe, expect, it } from "vitest";
import { sha256Source } from "../../config/src/csp";
import { THEME_SCRIPT, THEME_SCRIPT_HASH } from "./theme";

describe("the theme script", () => {
  it("matches the hash the CSP allows", async () => {
    expect(await sha256Source(THEME_SCRIPT)).toBe(THEME_SCRIPT_HASH);
  });

  it("only ever sets light or dark", () => {
    expect(THEME_SCRIPT).toContain('t==="light"||t==="dark"');
    expect(THEME_SCRIPT).not.toMatch(/innerHTML|eval|location|cookie/);
  });
});
