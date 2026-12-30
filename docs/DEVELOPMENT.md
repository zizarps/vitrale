# Development

## Requirements

- Rust 1.95 or later, from [rustup](https://rustup.rs).
- **Windows**: either the Visual Studio Build Tools with the C++ workload (`x86_64-pc-windows-msvc`, used by CI), or the GNU toolchain described below.
- **Linux**: a C linker, for example `build-essential` or `base-devel`. The desktop application also needs the [Tauri libraries](https://v2.tauri.app/start/prerequisites/#linux).

### Windows without Visual Studio

```powershell
rustup default stable-x86_64-pc-windows-gnu
winget install BrechtSanders.WinLibs.POSIX.MSVCRT
```

Open a new terminal afterwards. WinLibs provides `dlltool` and the assembler it needs; without them the build fails with `error calling dlltool`. Do not replace it with `llvm-dlltool`: the programs link but crash at start-up.

## Commands

| Task | Command |
| --- | --- |
| Run | `cargo run -- status` |
| Build the interface (needs [Node.js](https://nodejs.org) 24) | `npm ci --ignore-scripts && npm run build` in `apps/desktop` |
| Run the desktop application, after building the interface | `cargo run --package vitrale-desktop` |
| Work on the interface | `npm run dev` in `apps/desktop`, and `cargo run --package vitrale-desktop --no-default-features` in another terminal. Reload with F5 |
| Test | `cargo test --workspace` |
| Lint | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| Regenerate TypeScript | `cargo contracts` |
| Audit dependencies | `cargo deny check` |
| Portable package | `cargo build --release && bash scripts/package-portable.sh` |
| Measure the program itself | `powershell -ExecutionPolicy Bypass -File scripts/measure.ps1`, and `measure-desktop.ps1` |

Installers need [Node.js](https://nodejs.org):

```sh
node scripts/third-party-licenses.mjs vitrale-desktop dist/THIRD-PARTY-LICENSES.txt
cd apps/desktop
npx @tauri-apps/cli@2.13.1 build --config tauri.package.json
```

The program keeps the paths of its dependencies, which include your user name. Before you share a package built on your own computer, set `RUSTFLAGS` to `--remap-path-prefix=<home>/.cargo=cargo`, with the real path and the separators of your system. The packages built by GitHub do not need it.

The GNU toolchain cannot build the desktop application in a path with spaces, because of `windres`. Set `CARGO_TARGET_DIR` to a path without them.

Lint the Linux code from Windows, without a linker:

```sh
rustup target add x86_64-unknown-linux-gnu
cargo clippy --workspace --exclude vitrale-desktop --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
```

## Data directory

Set `VITRALE_DATA_DIR` to an absolute path to keep your own configuration out of your tests. Otherwise the order is `portable.marker` next to the program, and then `%LOCALAPPDATA%\Vitrale` or `$XDG_CONFIG_HOME/vitrale`.

## Tests

- Unit tests are next to the code. Linux parsers use fixture directories.
- `crates/monitoring/tests/live.rs` samples the machine that runs it.
- `crates/engine` changes settings in memory. Its only real writes are a temporary registry key and temporary directories.
- `apps/cli/tests/cli.rs` runs the real program with a temporary data directory.

`unwrap` and `expect` are denied outside tests. Every `unsafe` block needs a `SAFETY` comment.
