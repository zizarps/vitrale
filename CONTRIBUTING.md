# Contributing

Set up your environment with the [development guide](docs/DEVELOPMENT.md) and read the [architecture](docs/ARCHITECTURE.md) before a large change. Open an issue first if you want to add an optimization or a dependency.

## Before opening a pull request

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo contracts   # only if you changed a type of the contract
```

- Use [Conventional Commits](https://www.conventionalcommits.org), for example `fix(monitoring): read page file use`.
- Say what you tested, and on which system. "Compiles" and "tested on Fedora 43" are different claims.
- Compare new readings with a tool of the operating system. Tests alone have missed wrong values here before.
- Never return a made-up or default value for something that could not be measured. Use `Reading::Unavailable`.
- Tests must not change the system they run on.
- Do not copy code whose license is not compatible with MIT. Several known optimizers are GPL.

## Optimizations

They are accepted when they have a technical reference, a measurable effect, and can detect, verify and restore the previous state. See [docs/OPTIMIZATIONS.md](docs/OPTIMIZATIONS.md).

## Translations

Each language is one file in `locales/`. Keep the keys and the `{placeholders}`; a test compares them. A new language also needs an entry in `crates/core/src/i18n.rs` and `Language` in `crates/core/src/config.rs`.

## Interface

The visual design comes from a Figma file. Its values are in [the integration guide](docs/FRONTEND_INTEGRATION.md#design). Discuss changes to them first.

Only add fonts, icons and images whose license allows it, and list them in `scripts/third-party-licenses.mjs`.
