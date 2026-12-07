import { describe, expect, it } from "vitest";
import { initials } from "./initials";

describe("initials", () => {
  it("takes the first and last words of a name", () => {
    expect(initials("Mario Ferreira", "mario-f")).toBe("MF");
    expect(initials("Ana Maria da Silva", "ana")).toBe("AS");
    expect(initials("  Dee  ", "dee")).toBe("D");
  });

  it("takes one character from a login, without splitting it", () => {
    expect(initials(undefined, "mario-f")).toBe("M");
    expect(initials("", "ops-bot")).toBe("O");
    expect(initials(undefined, "dee.x_y")).toBe("D");
  });

  it("keeps whole characters", () => {
    expect(initials("Élodie Ñúñez", "e")).toBe("ÉÑ");
    // "E" plus a combining acute accent is one character.
    expect(initials("Émile Zola", "e")).toBe("ÉZ");
    expect(initials("김 민준", "k")).toBe("김민");
    expect(initials(undefined, "👩‍💻dev")).toBe("👩‍💻");
  });
});
