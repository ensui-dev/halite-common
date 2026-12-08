"use client";

import { createContext, useContext, type AnchorHTMLAttributes, type ComponentType, type MouseEventHandler, type ReactNode } from "react";

/**
 * What a link component receives: `href` and the anchor attributes Halite's links use. Kept to
 * these so `next/link` fits as it is (its event props don't take `undefined`).
 */
export type LinkComponentProps = Pick<
  AnchorHTMLAttributes<HTMLAnchorElement>,
  "className" | "id" | "title" | "rel" | "target" | "aria-current" | "aria-label" | "aria-describedby"
> & {
  href: string;
  children?: ReactNode;
  onClick?: MouseEventHandler<HTMLAnchorElement>;
};

/** A component that renders an in-app link: a plain `<a>` by default, or the app's router link (Next's `next/link`). */
export type LinkComponent = ComponentType<LinkComponentProps>;

function PlainLink(props: LinkComponentProps) {
  return <a {...props} />;
}

const LinkComponentContext = createContext<LinkComponent>(PlainLink);

/**
 * Sets the component every Halite in-app link renders with: `Link`, `PageHeader`'s back link,
 * `RouteLink`, and `@halite/chrome`'s `SideNav` and top-bar home link. Without it they're plain
 * `<a>`s. An app sets it once, around its root layout's children, from a client component of its
 * own (a component can't be passed from a server component):
 *
 * ```tsx
 * "use client";
 * import NextLink from "next/link";
 * import { LinkComponentProvider } from "@halite/ui";
 * export function Links({ children }: { children: React.ReactNode }) {
 *   return <LinkComponentProvider component={NextLink}>{children}</LinkComponentProvider>;
 * }
 * ```
 */
export function LinkComponentProvider({ component, children }: { component: LinkComponent; children: ReactNode }) {
  return <LinkComponentContext.Provider value={component}>{children}</LinkComponentContext.Provider>;
}

/** The link component the app set, or the plain `<a>`. */
export function useLinkComponent(): LinkComponent {
  return useContext(LinkComponentContext);
}

/**
 * An unstyled in-app link through the app's link component. `reload` makes it a plain `<a>`, a
 * full page load: for pages the app's router doesn't serve (server-rendered pages not migrated
 * yet, sign-out routes).
 */
export function RouteLink({ reload = false, ...props }: LinkComponentProps & { reload?: boolean }) {
  const Component = useLinkComponent();
  return reload ? <a {...props} /> : <Component {...props} />;
}
