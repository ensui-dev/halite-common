import type NextLink from "next/link";
import { renderToString } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ErrorPanel, Link, LinkComponentProvider, PageHeader, RouteLink, type LinkComponent, type LinkComponentProps } from "./index";

// Next's router link fits the slot as it is, without halite-common depending on Next at runtime.
const nextFits: typeof NextLink extends LinkComponent ? true : false = true;

function ClientLink({ children, ...props }: LinkComponentProps) {
  return (
    <a data-client="" {...props}>
      {children}
    </a>
  );
}

const withClient = (node: React.ReactNode) => renderToString(<LinkComponentProvider component={ClientLink}>{node}</LinkComponentProvider>);

describe("LinkComponentProvider", () => {
  it("accepts next/link", () => {
    expect(nextFits).toBe(true);
  });

  it("renders plain links when no app sets it", () => {
    const html = renderToString(<Link href="/projects">See all projects</Link>);
    expect(html).toMatch(/^<a href="\/projects"[^>]*>See all projects<\/a>$/);
    expect(html).not.toContain("data-client");
  });

  it("renders Link, RouteLink and PageHeader's back link with the app's component", () => {
    expect(withClient(<Link href="/projects">See all projects</Link>)).toContain('data-client=""');
    expect(withClient(<RouteLink href="/jobs/54">Job 54</RouteLink>)).toContain('data-client=""');
    const header = withClient(<PageHeader title="Job 54" back={{ href: "/history", label: "History" }} />);
    expect(header).toMatch(/<a data-client="" class="[^"]+" href="\/history">/);
  });

  it("keeps plain links for full page loads and other sites", () => {
    expect(withClient(<Link href="/servers" reload>Servers</Link>)).not.toContain("data-client");
    expect(withClient(<RouteLink href="/auth/sign-out" reload>Sign out</RouteLink>)).not.toContain("data-client");
    expect(withClient(<PageHeader title="Server" back={{ href: "/servers", label: "Servers", reload: true }} />)).not.toContain("data-client");
    const external = withClient(<Link href="https://halite.sh/" external>halite.sh</Link>);
    expect(external).not.toContain("data-client");
    expect(external).toContain('target="_blank"');
  });
});

describe("PageHeader", () => {
  it("puts the meta row under the title, before the freshness line", () => {
    const html = renderToString(<PageHeader title="Deploy v2.0.0 to vclubroom-prod" meta={<span>Failed · by lee-m</span>} freshness="Updated just now" />);
    expect(html.indexOf("</h1>")).toBeLessThan(html.indexOf("Failed · by lee-m"));
    expect(html.indexOf("Failed · by lee-m")).toBeLessThan(html.indexOf("Updated just now"));
  });
});

describe("ErrorPanel", () => {
  it("shows the app's own action in place of the built-in Try again", () => {
    const html = renderToString(<ErrorPanel title="Couldn't load the history" onRetry={() => undefined} action={<button>Try again later</button>} />);
    expect(html).toContain("Try again later");
    expect(html).not.toContain(">Try again<");
  });

  it("is calm for can't-reach and offline", () => {
    const danger = renderToString(<ErrorPanel title="Halite Deploy had a problem" />);
    const calm = renderToString(<ErrorPanel title="You're offline" tone="calm" />);
    expect(calm).not.toBe(danger.replace("Halite Deploy had a problem", "You're offline"));
  });
});
