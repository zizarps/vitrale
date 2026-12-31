# Vitrale

An open source system optimizer for Windows and Linux, written in Rust. It shows what it measures, explains what it changes, and can undo it.

[Español](README.es.md) · [Português](README.pt-BR.md) · [简体中文](README.zh-CN.md)

> **Early development.** The command line and the desktop application work on Windows 11. Linux is untested on real machines. See the [roadmap](ROADMAP.md).

## Install

- **Windows 10 or 11**: download [Vitrale-setup.exe](https://github.com/zizarps/vitrale/releases/latest/download/Vitrale-setup.exe) and open it. It does not need administrator rights.
- **Linux**: download the `.AppImage`, `.deb` or `.rpm` from the [latest release](https://github.com/zizarps/vitrale/releases/latest).
- **Command line only**: the `portable` files of the same page need no installation.

The program has no Windows certificate yet, so Windows may show a warning. Choose **More info** and then **Run anyway**.

The Windows installer and the AppImage update themselves. You can turn that off in the settings.

## What works today

- **System information**: operating system, processor, memory, graphics adapters, volumes and power.
- **Live monitoring**: processor by core, memory, page file, GPU load and video memory, disks, network, battery and the busiest processes. NVIDIA temperature and power are optional.
- **Processes**: list, search, sorting and parent/child tree.
- **Optimizations** for games, performance, battery and privacy. Each one shows the exact values, saves the previous ones and restores them.
- **Games**: optimizations that are active only while a game runs.
- **Cleaning** of old temporary files, crash dumps and caches.
- **Startup programs** and installed applications.
- **Diagnostics** based on measurements.
- **Capabilities**: which readings this machine supports, checked by taking them.
- **Command line** with text in English, Spanish and Brazilian Portuguese, and `--json` for scripts.
- **Portable mode**: all data stays next to the program.

A reading that is not available is shown with its reason, never as zero.

## Use

```sh
vitrale info
vitrale status
vitrale monitor --interval 2000
vitrale processes --sort memory --limit 10
vitrale processes --tree
vitrale capabilities
vitrale diagnose
vitrale config show
vitrale config set language es
```

Commands that change something show a preview until you add `--yes`:

```sh
vitrale optimizations
vitrale apply --profile privacy
vitrale apply --profile privacy --yes
vitrale history
vitrale restore --all
vitrale clean
vitrale startup list
vitrale games add game.exe
vitrale games watch
```

Cleaning is the only action that cannot be undone. Starting or stopping a startup program, restoring and editing games take effect at once.

Add `--json` to any command. `vitrale help` lists every option.

For **portable mode**, create an empty file called `portable.marker` next to the program. Data then goes to a `data` folder beside it.

## Build

You need [Rust](https://rustup.rs) 1.95 or later.

```sh
cargo build --release
```

The program is `target/release/vitrale`. [Development guide](docs/DEVELOPMENT.md) covers Windows without Visual Studio.

## What it will never do

Disable antivirus, firewall or security updates. "Free" RAM. Clean the registry. Remove services in bulk. Apply tweaks without a technical basis. Collect telemetry.

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Compatibility](docs/COMPATIBILITY.md): what has been tested, and where
- [Benchmarks](docs/BENCHMARKS.md)
- [Optimizations](docs/OPTIMIZATIONS.md): what each one does and costs
- [Security model](docs/SECURITY_MODEL.md)
- [Frontend integration](docs/FRONTEND_INTEGRATION.md)
- [Contributing](CONTRIBUTING.md)

## License

The source code is licensed under [MIT](LICENSE).

Third-party assets keep their own licenses and are not covered by MIT:

- Icons: [Solar Icon Set](https://github.com/480-Design/Solar-Icon-Set) by 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)
- Fonts: Inter and Sora, [SIL Open Font License 1.1](https://openfontlicense.org)
