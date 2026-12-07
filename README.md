# halite-common

Shared Rust crates for the Halite suite (Halite Deploy, ID, Projects, Watch, Forge, Docs): the pieces every Halite app uses, so they look, behave and report health the same way.

| Crate | Holds |
|---|---|
| `halite-core` | app identity (name and versions) and the health report every app serves at `/healthz` |
| `halite-ui` | the page shell, shared components, assets and web hardening (headers, Origin checks) |
| `halite-auth` | passwords, TOTP, tokens and sign-in lockouts |
| `halite-audit` | the append-only audit log (PostgreSQL), with folding of repeated events |
| `halite-db` | PostgreSQL for the apps: connecting, health, backups and restore (`pg_dump`), the data directory's lock, a test harness (feature `testing`: a throwaway cluster, one database per test) and the one-time import from SQLite (feature `sqlite-import`) |
| `halite-oidc` | the OpenID Connect client apps use to sign in through Halite ID (code flow with PKCE, ES256 ID tokens) |
| `halite-changelog` | changelogs from a repository's own commit style (Halite Deploy, epic E8): `.halite/changelog.toml` with its presets (Conventional Commits, gitmoji, Keep a Changelog, labels, plain) and custom rules; commits, `CHANGELOG.md` and change files (`.changes/*.md`) read into one model; and the `halite-changelog` command line (`preview`, `check`, `test`, and `publish`, which uploads a release to Halite Deploy) |

More crates (`halite-events`) arrive as the apps need them. Apps depend on a tagged version of this repository.

**Documentation:** [docs-halite](https://github.com/ensui-dev/docs-halite) — [shared crates](https://github.com/ensui-dev/docs-halite/blob/main/common/README.md), [suite vision](https://github.com/ensui-dev/docs-halite/blob/main/suite/vision.md).

## Development

Rust is pinned in `rust-toolchain.toml` (rustup installs it on first use in this folder). Checks CI runs on every pull request:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny --locked check advisories bans licenses sources
```

Licence: [MIT](LICENSE)

## AI usage

Halite is built with AI assistance, and every change is reviewed by a person before it is merged. See [AI_USAGE.md](AI_USAGE.md).
