# Optimizer

An open source system optimizer for Windows and Linux, written in Rust. It shows what it measures, explains what it changes, and can undo it.

[Versión en español](README.es.md)

> **Early development.** Today it reads and monitors the system. It does not clean or optimize anything yet. See the [roadmap](ROADMAP.md).

"Optimizer" is a working name.

## What works today

- **System information**: operating system, processor, memory, graphics adapters, volumes and power.
- **Live monitoring**: processor by core, memory, page file, GPU load and video memory, disks, network, battery and the busiest processes. NVIDIA temperature and power are optional.
- **Processes**: list, search, sorting and parent/child tree.
- **Capabilities**: which readings this machine supports, checked by taking them.
- **Command line** with text in English, Spanish and Brazilian Portuguese, and `--json` for scripts.
- **Portable mode**: all data stays next to the program.

A reading that is not available is shown with its reason, never as zero.

## Use

```sh
optimizer info
optimizer status
optimizer monitor --interval 2000
optimizer processes --sort memory --limit 10
optimizer processes --tree
optimizer capabilities
optimizer config show
optimizer config set language es
```

Add `--json` to any command. `optimizer help` lists every option.

For **portable mode**, create an empty file called `portable.marker` next to the program. Data then goes to a `data` folder beside it.

## Build

You need [Rust](https://rustup.rs) 1.95 or later.

```sh
cargo build --release
```

The program is `target/release/optimizer`. [Development guide](docs/DEVELOPMENT.md) covers Windows without Visual Studio.

## What it will never do

Disable antivirus, firewall or security updates. "Free" RAM. Clean the registry. Remove services in bulk. Apply tweaks without a technical basis. Collect telemetry.

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Compatibility](docs/COMPATIBILITY.md): what has been tested, and where
- [Benchmarks](docs/BENCHMARKS.md)
- [Security model](docs/SECURITY_MODEL.md)
- [Frontend integration](docs/FRONTEND_INTEGRATION.md)
- [Contributing](CONTRIBUTING.md)

## License

[MIT](LICENSE)
