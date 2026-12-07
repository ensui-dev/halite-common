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
