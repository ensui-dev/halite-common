import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import * as icons from "./index";

const components = Object.entries(icons).filter(([name]) => name !== "Icon" && name.endsWith("Icon")) as [
  string,
  (p: icons.IconProps) => React.ReactElement,
][];

describe("icons", () => {
  it("generates a component for every listed name", () => {
    expect(components).toHaveLength(icons.ICON_NAMES.length);
  });

  it("are decorative unless labelled, in both weights", () => {
    for (const [name, C] of components) {
      for (const weight of ["regular", "fill"] as const) {
        const html = renderToStaticMarkup(<C weight={weight} />);
        expect(html, name).toContain('aria-hidden="true"');
        expect(html, name).toContain('viewBox="0 0 256 256"');
        expect(html, name).toMatch(/<path /);
        expect(html, name).not.toContain("style=");
      }
    }
  });

  it("name themselves when given a label", () => {
    const html = renderToStaticMarkup(<icons.CopyIcon label="Copy the command" />);
    expect(html).toContain('role="img"');
    expect(html).toContain('aria-label="Copy the command"');
    expect(html).not.toContain("aria-hidden");
  });

  it("draw the regular and fill weights differently", () => {
    const a = renderToStaticMarkup(<icons.CheckCircleIcon />);
    const b = renderToStaticMarkup(<icons.CheckCircleIcon weight="fill" />);
    expect(a).not.toBe(b);
  });
});
