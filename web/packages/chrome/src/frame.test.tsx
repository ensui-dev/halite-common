import { renderToString } from "react-dom/server";
import { LinkComponentProvider, type LinkComponentProps } from "@halite/ui";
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
      account={<AccountSlot name="lee-m" role="Your role: admin" accountHref="/account" signOutHref="/auth/sign-out" />}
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
    const button = /<button[^>]*>(?:(?!<\/button>).)*lee-m(?:(?!<\/button>).)*<\/button>/s.exec(page("/projects/shop"))?.[0] ?? "";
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

describe("AppFrame's links", () => {
  function ClientLink({ children, ...props }: LinkComponentProps) {
    return (
      <a data-client="" {...props}>
        {children}
      </a>
    );
  }

  it("render with the app's link component, except the ones marked reload", () => {
    const html = renderToString(
      <LinkComponentProvider component={ClientLink}>
        <AppFrame app="deploy" mark={<span>M</span>} account={<AccountSkeleton />} nav={[...nav, { href: "/old", label: "Old page", icon, reload: true }]} current="/projects">
          <p>Content</p>
        </AppFrame>
      </LinkComponentProvider>,
    );
    const links = [...html.matchAll(/<a [^>]*>/g)].map((m) => m[0]);
    const home = /<a([^>]*)><span[^>]*><span>M<\/span>/.exec(html)?.[1];
    expect(links.filter((a) => a.includes('href="/projects"')).every((a) => a.includes("data-client"))).toBe(true);
    expect(links.filter((a) => a.includes('href="/projects"'))).not.toHaveLength(0);
    expect(links.filter((a) => a.includes('href="/old"'))).not.toHaveLength(0);
    expect(links.filter((a) => a.includes('href="/old"')).some((a) => a.includes("data-client"))).toBe(false);
    expect(home).toContain("data-client");
    expect(links.find((a) => a.includes('href="#main"'))).not.toContain("data-client");
  });

  it("are plain links without a provider", () => {
    expect(page("/")).not.toContain("data-client");
  });
});

describe("AccountSlot", () => {
  it("signs out through a page or through an action, never both or neither", () => {
    const action = async () => {};
    expect(renderToString(<AccountSlot name="lee-m" accountHref="/account" onSignOut={action} />)).toContain("lee-m");
    expect(renderToString(<AccountSlot name="lee-m" accountHref="/account" signOutHref="/auth/sign-out" />)).toContain("lee-m");
    // @ts-expect-error: one way to sign out, not two.
    void (<AccountSlot name="lee-m" accountHref="/account" signOutHref="/auth/sign-out" onSignOut={action} />);
    // @ts-expect-error: Sign out has to do something.
    void (<AccountSlot name="lee-m" accountHref="/account" />);
  });
});

describe("AccountSlot when the account didn't load", () => {
  const failed = () => renderToString(<AccountSlot state="failed" accountHref="/account" signOutHref="/auth/sign-out" />);
  const button = (html: string) => /<button[^>]*>(?:(?!<\/button>).)*<\/button>/s.exec(html)?.[0] ?? "";

  it("names the button in full, with the caption inside the name (WCAG 2.5.3)", () => {
    expect(button(failed())).toMatch(/^<button[^>]*aria-label="Account menu. Your account didn&#x27;t load."/);
  });

  it("shows the caption in detail size, muted, and the person glyph in the avatar", () => {
    const b = button(failed());
    expect(b).toMatch(/<span class="[^"]*failedCaption[^"]* detail">Your account didn&#x27;t load<\/span>/);
    expect(b).toMatch(/<span class="[^"]*avatarFailed[^"]*" aria-hidden="true"><svg[^>]*>/);
    expect(b).toContain("M128,24A104,104,0,1,0,232,128"); // Phosphor user-circle, regular
  });

  it("shows no role, no name and no announcement", () => {
    const html = failed();
    expect(html).not.toContain("Your role");
    expect(html).not.toMatch(/role="(status|alert)"|aria-live/);
    expect(button(html)).not.toMatch(/caption/);
  });

  it("needs no name when failed, but still one way to sign out", () => {
    expect(renderToString(<AccountSlot state="failed" accountHref="/account" onSignOut={async () => {}} />)).toContain("Account menu.");
    // @ts-expect-error: a signed-in slot needs the login.
    void (<AccountSlot accountHref="/account" signOutHref="/auth/sign-out" />);
    // @ts-expect-error: a slot that didn't load has no role to show.
    void (<AccountSlot state="failed" role="Your role: admin" accountHref="/account" signOutHref="/auth/sign-out" />);
    // @ts-expect-error: Sign out has to do something, loaded or not.
    void (<AccountSlot state="failed" accountHref="/account" />);
    expect(renderToString(<AccountSlot state="signed-in" name="lee-m" accountHref="/account" signOutHref="/auth/sign-out" />)).toContain("lee-m");
  });
});
