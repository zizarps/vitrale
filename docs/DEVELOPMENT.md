# Development

## Requirements

- Rust 1.95 or later, from [rustup](https://rustup.rs).
- **Windows**: either the Visual Studio Build Tools with the C++ workload (`x86_64-pc-windows-msvc`, used by CI), or the GNU toolchain described below.
- **Linux**: a C linker, for example `build-essential` or `base-devel`.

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
| Test | `cargo test --workspace` |
| Lint | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| Regenerate TypeScript | `cargo contracts` |
| Audit dependencies | `cargo deny check` |
| Portable package | `cargo build --release && bash scripts/package-portable.sh` |
| Measure the program itself | `powershell -ExecutionPolicy Bypass -File scripts/measure.ps1` |

Lint the Linux code from Windows, without a linker:

```sh
rustup target add x86_64-unknown-linux-gnu
cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
```

## Data directory

Set `OPTIMIZER_DATA_DIR` to an absolute path to keep your own configuration out of your tests. Otherwise the order is `portable.marker` next to the program, and then `%LOCALAPPDATA%\Optimizer` or `$XDG_CONFIG_HOME/optimizer`.

## Tests

- Unit tests are next to the code. Linux parsers use fixture directories.
- `crates/monitoring/tests/live.rs` samples the machine that runs it.
- `apps/cli/tests/cli.rs` runs the real program with a temporary data directory.

`unwrap` and `expect` are denied outside tests. Every `unsafe` block needs a `SAFETY` comment.
