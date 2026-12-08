# @halite/ui

Halite's web components. The list, names, states and tokens follow the design's
`web/components.md` one-to-one; the behaviour of each comes from its pattern
(`foundations/patterns/01–20`). Interactive widgets are built on React Aria Components, with our
markup and CSS Modules on top; there's no styled kit.

So far (step 1 of the Next.js plan): `Button`, `Link`, `PageHeader`, `Section`, `Skeleton`,
`Status` and `StatusGlyph`, `Banner`, `ErrorPanel`, `EmptyState`, `FullPageState`. The rest of the
list arrives with the pages that need it.

```tsx
import "@halite/ui/base.css"; // once, in the root layout, after the app's token stylesheet
import { Button, Status } from "@halite/ui";

<Button variant="primary" pending={saving} pendingLabel="Saving…">Save</Button>
<Status kind="succeeded" word="Succeeded" detail="Took 42 s. vclubroom-prod is running v1.5.0." />
```

**Links without page loads:** `Link`, `PageHeader`'s back link and `RouteLink` (and
`@halite/chrome`'s navigation and home link) render with the component an app sets once with
`LinkComponentProvider`, Next's `next/link` for a Next.js app; without it they're plain `<a>`s.
halite-common doesn't depend on Next. The provider takes a component, which a server component
can't pass, so the app wraps it in a small client component of its own:

```tsx
"use client";
import NextLink from "next/link";
import { LinkComponentProvider } from "@halite/ui";

export function Links({ children }: { children: React.ReactNode }) {
  return <LinkComponentProvider component={NextLink}>{children}</LinkComponentProvider>;
}
```

A link to a page the app's router doesn't serve (an old server-rendered page, a sign-out route)
takes `reload`: a plain `<a>`, a full page load. `Link`'s `external` is also a plain `<a>`, opening
another site in a new tab.

Rules every component keeps:
- No `style` attributes and no raw colours or sizes: CSS Modules reading `--halite-…` tokens (lint
  rules check it).
- Words come from the app. The only fixed strings are the ones `web/components.md` names ("Try
  again").
- A component that shows server data has a `Skeleton` at its exact size.

**CSP:** React Aria renders a few fixed `style` attributes on the server (visually hidden inputs).
Pass `STYLE_ATTRIBUTES` to `buildCsp({ styleAttributes })` from `@halite/config`, so the policy
allows exactly those values by hash. A test fails if React Aria starts rendering one that isn't
listed.
