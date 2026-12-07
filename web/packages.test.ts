import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// Apps install these packages from a halite-common git tag, where `workspace:` links can't
// resolve, and an ordinary range would send pnpm to the public registry, where @halite isn't
// ours. So a package reaches another @halite package only as a peer dependency, which the app
// installs from the same tag.
describe("the packages install from git", () => {
  const dir = join(import.meta.dirname, "packages");
  for (const name of readdirSync(dir)) {
    const pkg = JSON.parse(readFileSync(join(dir, name, "package.json"), "utf8")) as Record<string, Record<string, string> | string>;
    it(`${name}: no workspace links or @halite packages in dependencies`, () => {
      const deps = (pkg.dependencies ?? {}) as Record<string, string>;
      expect(Object.entries(deps).filter(([dep, spec]) => dep.startsWith("@halite/") || spec.startsWith("workspace:"))).toEqual([]);
      const peers = (pkg.peerDependencies ?? {}) as Record<string, string>;
      for (const [dep, spec] of Object.entries(peers).filter(([d]) => d.startsWith("@halite/"))) {
        expect(spec, `${dep} is pinned to this release`).toBe(pkg.version);
      }
    });
  }
});
