# Halite web frontends on Next.js: engineering plan

Status: the owner answered its questions on 2026-12-07 (and amended C.11 the same day, option B:
a strict CSP everywhere, nonces and per-request rendering on signed-in pages):
- the Rust app keeps the session (Option A);
- **each app's frontend lives in that app's own repository, next to its Rust backend.** This
  reverses the earlier `halite-web` monorepo answer and C.10;
- Halite Deploy moves first.

The Vault website lives in its own repository, halite-vault (the owner, 2026-12-07; section 11).

No new web pages are built in Maud. Rust API work continues alongside.

This plan turns D57 (the web frontends move to Next.js) into work. The design side has already
decided how the screens behave; this document settles how they're built, run and moved over.

## 1. Already decided (cited, not reopened)

| Ref | Decision |
| --- | --- |
| D57 | Every Halite web frontend moves to Next.js. The Rust apps become APIs behind them. |
| D61, C.10 (amended) | One Next.js app per suite app, each installing, deploying and working on its own (D44). **The owner, 2026-12-07:** each lives in its app's own repository, not in a monorepo (section 3). |
| C.11 (amended) | A strict CSP everywhere: no `'unsafe-inline'` for scripts. **The owner, 2026-12-07 (option B):** public and static pages (Halite ID's sign-in, setup and consent; public changelogs; the Vault website) use hashes and keep the cached PPR shell. Signed-in pages are rendered per request with a fresh nonce (section 6, "The CSP and rendering"). |
| C.12 | The theme is stored per device (System, Light, Dark), using `color-scheme` and `light-dark()`. There's no server-side setting. |
| PPR | Cache Components (`cacheComponents: true`) in every app. Public and static pages are a cached static shell plus holes; signed-in pages render per request (C.11 amended) but stream the same way, each hole with a skeleton sized to its content. |
| Design | The patterns (foundations/patterns 01 to 20) are the component specs, the tokens are the single source (D21), the icons are Phosphor as inline SVG (D19), and the bar is WCAG 2.2 AA (D20). |
| D113 | The Vault website is TypeScript, kept compatible with the phones by `specs/vault/` in this repository. |

## 2. Versions and security baseline

- **Next.js 16.5.0** (`latest`, released 2026-12-02), **React 19.3.1**, on **Node.js 26** (Active LTS since 2026-10-28, supported until April 2029).
  `next` requires Node 20.9 or later.
- **Exact versions.** The apps pin exact versions with a lockfile. An upgrade is a pull request
  that names the advisories it fixes.
- **No known advisories against `next` 16.5.0.** The GitHub advisory database was checked on
  2026-12-07. CI checks it again on every run (`pnpm audit --prod`, failing on high or critical)
  and weekly on a schedule.
- **Features turned off to cut the attack surface.** Most of 2026's serious Next.js advisories
  hit these:
  - the image optimiser: `images.unoptimized: true`. Icons are inline SVG and there are hardly
    any raster images;
  - `next/og`;
  - Edge runtime routes;
  - rewrites to outside hosts;
  - i18n routing.
- **Authorisation is never decided in Proxy (`proxy.ts`).** The Rust API checks every request,
  so a bypass of Proxy or of a Server Function reaches only an API that refuses (the lesson of
  CVE-2025-29927 and the 2026 proxy-bypass advisories). Proxy only redirects signed-out
  visitors to sign-in.
- **Server Functions are thin.** Each one calls one API endpoint with the caller's credentials
  and returns the API's answer, with no business logic or authorisation of its own. Their
  endpoints being discoverable (GHSA-955p) then gives an attacker nothing.

## 3. Where the code lives

**Each app's frontend sits in its own repository, next to its Rust backend** (the owner,
2026-12-07). The frontend and its API change, review and release together.

```
halite-deploy/            (the repository, today halite-cicd on disk)
  crates/                 the Rust workspace, unchanged
  web/                    Halite Deploy's Next.js app (pnpm), deploy.halite.sh
    app/  components/  lib/api/  next.config.ts  package.json  pnpm-lock.yaml
halite-id/
  crates/
  web/                    Halite ID's pages, id.halite.sh
halite-fleet/             (to be created)
  crates/  web/           fleet.halite.sh
```

Each `web/` has its own lockfile, tests and CI job. It builds with `pnpm --dir web build` and
imports nothing from another app.

**Shared code lives in halite-common**, as the shared Rust crates already do, under a new
`web/` folder that is a pnpm workspace of source packages:

```
halite-common/web/packages/
  tokens/      the generated token CSS (four themes × each app), committed (section 4)
  ui/          components from the patterns, on React Aria Components
  chrome/      the frame, navigation, app switcher, account slot, theme script
  icons/       Phosphor 2.1.1 as React components (Regular and Fill)
  session/     the backend-for-frontend glue (section 5)
  config/      shared next.config pieces, the CSP builder, ESLint, TypeScript and test settings
```

**How apps get it:** the same way the Rust apps get halite-common, a git dependency pinned to
a release tag. There's no package registry, no publishing step and no token.
- An app's `package.json` names `"@halite/ui": "github:ensui-dev/halite-common#v0.7.0&path:web/packages/ui"`.
  pnpm installs a package from a path inside a tagged repository.
- The packages ship TypeScript and CSS source. Each app compiles them with Next.js's
  `transpilePackages`, so there's no build step in halite-common.
- **Upgrading** shared code is a halite-common release (tag), then one dependency bump per app,
  exactly like the Rust crates. Each app moves when it's ready, so one app's upgrade can't
  break another's release.
- **API clients aren't shared.** Each app generates its own from its Rust API's OpenAPI document,
  inside its own repository (section 9).

## 4. The design system in code

- **Tokens:** the design workspace has no remote, so CI can't read it. `web/packages/tokens`
  therefore holds the generated `tokens/build/css/<theme>-<app>.css` files, committed, with the
  design commit they came from recorded in its README. A script regenerates them locally with
  `generate.py`. A change to the tokens is a halite-common pull request showing the CSS
  difference.
- **CSS:** CSS Modules reading the token variables. Type roles are classes, as `type.md`
  defines them. No Tailwind, no CSS-in-JS and no `style` attributes: C.11 needs classes and
  tokens only. Lint rules ban inline `style`, and stylelint bans raw colours and sizes.
- **Components:** our own, built on **React Aria Components** for dialogs, menus, comboboxes,
  tabs and listboxes, where keyboard and screen-reader behaviour usually breaks when written
  by hand. React Aria brings no styles of its own. There's no styled kit (MUI, Chakra,
  shadcn): those bring their own design and inline styles.
- **Component list:** the design side's `web/components.md` (pattern → component → states →
  tokens, about 60 components) is the list, and `packages/ui` follows it one-to-one, with its
  names. Each component has
  a story-free test page in the app's dev build, plus Playwright and axe checks.
- **Fonts:** `next/font/local` with Atkinson Hyperlegible Next and Mono, self-hosted, at most
  two files on first load.

## 5. Sign-in and the backend-for-frontend

D61 says the Next.js server holds the session in an HttpOnly cookie, and no API token reaches
the browser. There are two ways to do that. **The owner chose Option A on 2026-12-07.**

**Option A (chosen): the Rust app keeps the session.** Today each Rust app already signs
people in through Halite ID, with its own session table, CSRF tokens, second-factor checks and
audit log, all reviewed and in production. The Next.js server forwards the browser's session
cookie to its own Rust app on `127.0.0.1` and renders with the answer.
- The browser holds only the `__Host-` session cookie the Rust app set, as now.
- Next.js holds no tokens, keeps no session store, and is stateless.
- Sign-in, sign-out and step-up stay on the Rust side (`/auth/*`). They're routed to the Rust
  app on the same origin.
- Calls from the Next.js server to the API carry the cookie and a shared secret header, which
  proves the call came from the local frontend. The API refuses session-cookie calls without
  that header, so the cookie can't be replayed against the API from elsewhere.

**Option B: Next.js keeps the session.** The Next.js server becomes a confidential OIDC client
of Halite ID, stores the person's tokens (encrypted cookie, or a session store) and calls the
API with Halite ID access tokens (RFC 8707 JWTs, which Deploy's API already accepts).
- It duplicates sign-in, CSRF and second-factor logic in Node.
- Halite ID rotates refresh tokens and revokes the whole sign-in when one is reused. With
  several requests refreshing at once from different Next.js workers, that needs a shared
  session store with locking, or people get signed out at random.

A keeps one audited authority and makes Next.js a renderer. B is what D61's wording describes.
Under A the phone apps keep using Halite ID access tokens and device-key signatures on the same
API, unchanged.

## 6. Rendering, data and live updates

- **Reads:** Server Components call the app's API on `127.0.0.1` through its generated client
  (`web/lib/api`).
  - Anything personal or live sits inside `<Suspense>` holes.
  - Shared, slow-changing data (for example a public changelog) uses `'use cache'`, tagged so a
    change invalidates it.
  - `cacheLife` stays at least `minutes` for anything meant to be in the shell.
- **Writes:** Server Functions, as in section 2:
  - the pending state is on the button;
  - field errors come from the API's `errors: [{field, message}]`;
  - on `reauthentication_required` the inline step-up opens (pattern 2).
- **Live:** the browser connects straight to the Rust app's server-sent events on the same
  origin (`/api/v1/events…`, routed to Rust), authenticated by the session cookie. Where an
  endpoint has no events, the browser polls with ETags every 5 seconds while visible (D42).
  This attaches after hydration, with no "connecting…" phase.
- **Errors:** a failed hole shows pattern 4's copy in its own area, with [Try again].
- **Builds:** see "The CSP and rendering" below. The CSP is built once per
  deployment, from the hashes, by the shared `config` package.

### The CSP and rendering (the owner, 2026-12-07, option B)

A test build (Next.js 16.5.0, Cache Components, `experimental.sri`) showed that the plan's first
idea, one hash-based CSP for every page, can't hold:
- A hole's content streams as an inline script (`self.__next_f.push(…)`) whose text differs for
  each person and request, so no fixed hash allows it. SRI covers script *files* only; Next.js's
  guide lists "Build-time only: Cannot handle dynamically generated scripts".
- Nonces work only when the page renders per request: Next.js's guide says PPR "is incompatible
  with nonce-based CSP since static shell scripts won't have access to the nonce".
- Next.js's own answer for everything else is `script-src 'self' 'unsafe-inline'`, which the
  owner declined.

So each page is one of two kinds:
- **Public or static** (no personal data: sign-in, setup, consent, public changelogs, the Vault
  website): a cached PPR shell, and `script-src 'self'` plus the hashes of its fixed inline
  scripts (the theme script, React's and Next.js's bootstrap scripts, collected from the build).
- **Signed in** (Deploy, Fleet, Halite ID's account and admin pages): the root of the signed-in
  layout awaits `connection()`, so the page renders per request and still streams its holes with
  skeletons. `proxy.ts` makes a fresh nonce per request; the CSP is `script-src 'self'
  'nonce-…'` plus the hashes of the few fixed scripts that are prerendered without it (React's
  timing script). No `'strict-dynamic'`, so script files stay limited to the app's own origin.

Either way there's no `'unsafe-inline'` for scripts. Playwright loads every page in CI and fails
on any CSP violation, so a Next.js upgrade that adds an unlisted inline script is caught.

## 7. The Vault website

The same framework and rendering model as the other apps: Next.js with Cache Components.
- **Every page is static shell.** The website has no server-side holes: codes are decrypted in
  the browser, and sync talks to Halite ID's API from the browser. `export const ensureStatic =
  'shell'` on every route makes the build fail if anything server-generated creeps in.
- **Each release is a fixed set of files,** listed in a manifest signed with the release key.
  The service worker installs an update only if its manifest verifies (vault.md §8). The files
  can be served by the Next.js server or as plain files. The bytes are the same either way.
- **Crypto:** TypeScript against `specs/vault/` and its vectors (D113). Argon2id runs in a Web
  Worker from a WebAssembly Argon2 library.

## 8. Hosting

Each app runs on the same server as its Rust app, so nothing new is exposed.
- **The server:** Next.js `output: 'standalone'` as a systemd service (`halite-deploy-web`,
  `halite-id-web`), listening on `127.0.0.1`. Like the Rust services, it gets
  `NoNewPrivileges`, `ProtectSystem=strict`, a dedicated user and `MemoryMax=512M`.
- **Packaging:** the app's release tarball (`halite-deploy-vX.Y.Z-linux-<arch>.tar.gz`) gains
  the Next.js standalone build and its unit. The existing installer sets up both services, so
  one release and one install still upgrade the whole app, its API and its pages together.
  Node.js comes from the distribution's packages or is bundled; that's settled in step 1.
- **Routing:** Cloudflare Tunnel, already in front of both apps, routes by path.
  - **To Rust:** `/api/*`, `/auth/*`, `/healthz`, webhooks, feeds and anything not yet
    migrated.
  - **To Next.js:** the migrated pages.

  So pages can move one at a time, with Maud serving the rest.
- **Memory:** the control plane has 4 GB and uses about 0.5 GB today. Two Next.js servers at up
  to 512 MB each fit.
- **Static assets:** served with long-lived immutable caching. Nothing is fetched from a third
  party.

## 9. Moving over, in order

Each step ends with the pages in daily use before the next starts.

1. **Foundations:**
   - in halite-common: `web/packages/tokens`, `icons`, `config`, `chrome`, the first `ui`
     components and the session glue (section 5), released as a halite-common tag;
   - in halite-deploy: the `web/` app skeleton, the CSP (nonces on signed-in pages, hashes on
     public ones), the packaging, and CI
     (type check, lint, unit tests, Playwright with axe, the audit, a bundle-size budget).
2. **Halite Deploy, read-only:** the dashboard, projects, a project's page, history, a job and
   its live log, and servers. These are routed to Next.js path by path.
3. **Halite Deploy, actions:**
   - deploy, roll back, promote and approve;
   - the project editor;
   - settings, accounts, tokens and the audit log.

   Then Maud is removed from Halite Deploy, and `halite-ui` is frozen.
4. **Changelog pages (E8):** CD-14, CD-15 and the public CD-16, built directly in Next.js on
   E8-S2's API.
5. **Halite ID:** sign-in, setup and consent (fully static pages with form state), then the
   account and admin pages.
6. **Halite Fleet:** built on Next.js from the start, so it never has Maud pages.
7. **The Vault website,** after its sync API exists in Halite ID.

Every Rust app gains an OpenAPI document (`utoipa`). Its `web/lib/api` is generated from that
document in the same repository. CI fails if the generated types differ from the checked-in
ones, so the frontend and the API can't drift, and one pull request changes both.

## 10. Testing and quality gates

- `tsc --noEmit`, ESLint (with no inline styles and no `dangerouslySetInnerHTML`) and
  stylelint (tokens only).
- Vitest for logic.
- Playwright against a real Rust API and PostgreSQL, using the same test database helpers as
  the Rust tests. axe on every page in all four themes. Keyboard-only runs of every pattern.
- Budgets:
  - CLS under 0.1;
  - two font files on first load;
  - a JavaScript size budget per route, failing CI when exceeded.
- Every heavy build and test run goes through the machine's shared queue (`job --`).

## 11. The owner's answers

Answered on 2026-12-07:
1. **Section 5:** Option A, the Rust app keeps the session.
2. **Where the code lives:** each app's frontend in its own repository, next to its backend.
   This replaces the `halite-web` monorepo answer given earlier the same day.
3. **The order:** Halite Deploy first, as in section 9.
4. **The Vault website lives in halite-vault, its own repository** (D109). It runs entirely in
   the browser, with its own signed releases and spec tests, and it uses Halite ID's vault API
   only for sync.
5. **`ensui-dev/halite-web`,** created for the dropped monorepo, is to be deleted, by the owner.

## 12. What happens to current work

- E8-S2 builds only its storage, its upload API and `halite-changelog publish`. Its pages wait
  for step 4.
- F1-S3's Maud project editor stays until step 3 replaces it.
- No Maud page is added from now on. Fixes to existing Maud pages are still allowed until each
  is replaced.
