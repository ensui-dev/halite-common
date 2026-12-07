import { readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { STYLE_ELEMENTS } from "./style-attributes";

// React Aria (installed through react-aria-components) adds <style> elements in the browser.
// Read every one it can add from its installed code, so an upgrade that adds or changes one
// fails here rather than being blocked by the CSP in production.
function styleTexts(): string[] {
  const require = createRequire(createRequire(import.meta.url).resolve("react-aria-components"));
  const root = join(dirname(require.resolve("react-aria/package.json")), "dist", "private");
  const files = (readdirSync(root, { recursive: true }) as string[]).filter((f) => f.endsWith(".mjs"));
  const texts: string[] = [];
  for (const file of files) {
    const code = readFileSync(join(root, file), "utf8");
    if (!/createElement\(['"]style['"]\)/.test(code)) continue;
    const constants = new Map([...code.matchAll(/const (\$[\w$]+) = '([^']*)';/g)].map((m) => [m[1]!, m[2]!]));
    const found = [...code.matchAll(/\.textContent = `([^`]*)`\.trim\(\)/g)];
    expect(found.length, `${file} adds a style element this test can't read`).toBeGreaterThan(0);
    for (const m of found) {
      texts.push(m[1]!.replace(/\$\{(\$[\w$]+)\}/g, (_, name: string) => constants.get(name) ?? `\${${name}}`).trim());
    }
  }
  return texts;
}

describe("STYLE_ELEMENTS", () => {
  it("lists exactly the style elements React Aria can add", () => {
    expect([...new Set(styleTexts())].sort()).toEqual([...STYLE_ELEMENTS].sort());
  });
});
