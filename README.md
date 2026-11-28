# halite-common

Shared Rust crates for the Halite suite (Halite CI/CD, ID, Projects, Watch, Forge, Docs): the pieces every Halite app uses, so they look, behave and report health the same way.

| Crate | Holds |
|---|---|
| `halite-core` | app identity (name and versions) and the health report every app serves at `/healthz` |
| `halite-ui` | the Maud page layout and, later, the shared component library |

`halite-auth` (passwords, TOTP, tokens, lockout) moved here from halite-cicd for Halite ID. More crates (`halite-audit`, `halite-events`) arrive as the apps need them. Apps depend on a tagged version of this repository.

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
