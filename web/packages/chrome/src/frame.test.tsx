import { renderToString } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { STYLE_ATTRIBUTES } from "../../ui/src/style-attributes";
import { AccountSkeleton, AccountSlot, AdminNav, AppFrame, AppSwitcher, type NavItem } from "./index";

const icon = { regular: <i>r</i>, fill: <i>f</i> };
const nav: NavItem[] = [
  { href: "/", label: "Overview", icon },
  { href: "/projects", label: "Projects", icon },
  { href: "/servers", label: "Servers", icon },
];

function page(current: string) {
  return renderToString(
    <AppFrame
      app="deploy"
      mark={<span>M</span>}
      switcher={<AppSwitcher current="deploy" apps={[{ app: "id", href: "https://id.halite.sh/" }, { app: "deploy", href: "/" }]} />}
      account={<AccountSlot name="mario-f" role="Your role: admin" accountHref="/account" signOutHref="/auth/sign-out" />}
      nav={nav}
      admin={<AdminNav items={[{ href: "/admin/audit", label: "Audit log", icon }]} current={current} />}
      current={current}
    >
      <p>Content</p>
    </AppFrame>,
  );
}

describe("AppFrame", () => {
  it("starts with a skip link and has the header, navigation and main landmarks", () => {
    const html = page("/projects/shop");
    expect(html.indexOf("Skip to content")).toBeLessThan(html.indexOf("<header"));
    expect(html).toContain('href="#main"');
    expect(html).toMatch(/<nav[^>]*aria-label="Halite Deploy"/);
    expect(html).toMatch(/<main id="main"/);
  });

  it("names the account button by what it shows, for voice control (WCAG 2.5.3)", () => {
    const button = /<button[^>]*>(?:(?!<\/button>).)*mario-f(?:(?!<\/button>).)*<\/button>/s.exec(page("/projects/shop"))?.[0] ?? "";
    expect(button).toContain("Your role: admin");
    expect(button).not.toContain("aria-label");
  });

  it("marks where you are with the filled icon, including below a section", () => {
    const html = page("/projects/shop");
    expect(html).toMatch(/aria-current="page" href="\/projects"|href="\/projects" aria-current="page"/);
    expect(html.match(/aria-current="page"/g)).toHaveLength(1);
    expect(html).toContain("<i>f</i>");
  });

  it("doesn't mark Overview for every page", () => {
    expect(page("/servers")).not.toMatch(/href="\/" aria-current/);
  });

  it("carries no style attributes beyond React Aria's listed ones", () => {
    for (const m of page("/").matchAll(/style="([^"]*)"/g)) expect(STYLE_ATTRIBUTES).toContain(m[1]);
  });

  it("works without navigation (Vault)", () => {
    const html = renderToString(
      <AppFrame app="vault" mark={<span>M</span>} account={<AccountSkeleton />}>
        <p>Codes</p>
      </AppFrame>,
    );
    expect(html).not.toContain("<nav");
    expect(html).toContain("Halite Vault");
  });
});

describe("AppSwitcher", () => {
  it("is hidden when only one app is installed (D4)", () => {
    expect(renderToString(<AppSwitcher current="deploy" apps={[{ app: "deploy", href: "/" }]} />)).toBe("");
  });
});
