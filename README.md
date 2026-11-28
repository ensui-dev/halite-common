# halite-common

Shared foundation for the [Halite suite](docs/suite.md): Rust crates every Halite app uses, and the suite-level documents.

Planned crates (created in halite-cicd's story E1-S1, filled in as the apps need them):
- **halite-core**: config, logging, health checks, database helpers, error pages
- **halite-ui**: Maud components, CSS design tokens, layout, `suspense()` streaming, htmx setup
- **halite-auth**: accounts, sessions, CSRF, roles, API tokens; OpenID Connect client for Halite ID
- **halite-audit**: insert-only audit log
- **halite-events**: signed event format shared between apps

Apps depend on a tagged version of this repository.

## Development

Rust is pinned in `rust-toolchain.toml` (rustup installs it on first use in this folder). Checks CI runs on every pull request:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny --locked check advisories bans licenses sources
```

Licence: [MIT](LICENSE)
