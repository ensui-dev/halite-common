# 0. The Halite suite

Status: vision, agreed 2026-11-28; Halite Watch added the same day (decisions D9–D12 in halite-cicd/docs/05-decisions.md: suite of separate apps, one repo per app + halite-common, sign-in through Halite ID, this order). Each app gets its own requirements/design/security documents when it starts.

## 0.1 Goal

A suite of separate, self-hosted apps, all in Rust on the same stack (axum + Maud + htmx, SQLite or PostgreSQL), that together replace Forgejo, GitHub's project tools and external docs, with:
- **lower resource usage** than what they replace;
- **tight integration** between the apps (one sign-in, links and events across them);
- **better** ticket management, kanban boards and everything else, feature-rich, efficient and fast.

## 0.2 The apps

| App | Replaces | Core |
|---|---|---|
| **Halite CI/CD** | Forgejo Actions / GitHub Actions + deploy scripts | pipelines and runners (CI), deploys with rollback through agents (CD) — the deploy part is what docs 01–05 plan |
| **Halite Forge** | Forgejo | Git hosting (SSH/HTTPS), code browsing, pull requests and reviews, releases, package/container registry |
| **Halite Projects** | Forgejo issues, GitHub Projects | tickets, kanban boards, planning (epics, stories, milestones), linked work across repos |
| **Halite Docs** | wikis, external docs sites | documentation and knowledge base, linked to code, tickets and releases |
| **Halite Watch** | uptime monitors, Prometheus/Grafana, log stacks, status pages | monitoring across the suite and the projects it deploys: health checks and uptime, metrics, log collection and search, status dashboards, alerts |
| **Halite ID** (foundation) | each app's own accounts | single sign-on for the suite (OpenID Connect provider), users, groups, two-factor authentication, sessions |

Every app is its own binary, database and deployment, and is useful on its own.

## 0.3 Shared foundation (Rust crates used by every app)

They live in their own repository, **halite-common**, released with version tags; each app depends on a tagged version (decision D10). Local layout: `~/halite/<repo>`.

- **halite-ui**: the Maud component library, CSS design tokens, layout, `suspense()` streaming, htmx setup and hardening, so every app looks and behaves the same.
- **halite-auth**: OpenID Connect client for Halite ID, sessions, CSRF, roles, API tokens.
- **halite-audit**: the insert-only audit log.
- **halite-events**: the event format apps publish and consume (signed webhooks first; a message bus only if needed).
- **halite-core**: config, logging, health checks, database helpers, error pages. Every app exposes the same `/healthz` and `/metrics` endpoints and writes structured JSON logs, so Halite Watch can monitor any of them without per-app work.

## 0.4 How the apps integrate

- **One sign-in** through Halite ID; each app checks permissions itself.
- **Events** (signed): Forge emits push, tag and pull-request events → CI/CD runs pipelines and deploys; CI/CD emits pipeline and deploy results → Forge shows checks, Projects moves tickets ("deployed in v1.2.0"); Projects and Docs link to commits, PRs and releases.
- **Monitoring** through Halite Watch: it checks every app's health endpoint, collects metrics and logs, and shows statuses suite-wide; deploys from CI/CD appear as markers on its timelines, and its alerts can open tickets in Projects. On application servers, the existing `halite-agent` can also report host and container metrics and ship logs, so servers don't need a second agent (to be decided when Watch is designed).
- **Public APIs** for everything the dashboards can do.
- **Works with outsiders too**: each app also integrates with GitHub/Forgejo through the same events and APIs. That's what allows migrating one piece at a time, and keeps each app usable without the others.

## 0.5 Order of work

| Phase | What | Why this order |
|---|---|---|
| now | **Run Forgejo** and rescue the old repos | they've been on idle disks for 6+ months; nothing below should delay that |
| 1 | **Halite CI/CD: deploys** (docs 01–05), extracting halite-ui/auth/audit/core as they're built | smallest useful piece; immediate value for Virtual Clubroom |
| 2 | **Halite ID** | needed before a second app, so sign-in isn't built twice |
| 3 | **Halite Projects** | the biggest current dissatisfaction; needs no Git hosting (links to Forgejo/GitHub at first) |
| 4 | **Halite CI/CD: pipelines and runners** | builds on phase 1; triggered by Forgejo/GitHub webhooks until Forge exists |
| 5 | **Halite Forge** | the largest app; by now UI, auth, events, CI and projects exist to plug into |
| 6 | **Halite Docs** | links everything together |
| ? | **Halite Watch** | added 2026-11-28; position to be confirmed (proposal: right after Halite Projects, so the suite and Virtual Clubroom are monitored early, before the bigger Forge work) |

Each phase ends with the app in daily use, replacing its outside counterpart, before the next starts in earnest.

## 0.6 Being realistic

- Each app is a large project on its own; Forge alone replaces something built over a decade. The plan works because every phase delivers a usable app, and outside tools keep covering the rest until replaced.
- Security weight grows with each app (Forge holds all code; ID holds all identities), so each gets its own threat model and review before production use.
- Resource targets are set per app from measurements of what it replaces (e.g. Forgejo's actual memory use) once it's running.
