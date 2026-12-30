# Architecture

```text
apps/cli ──────┐
apps/desktop ──┴─> core ─> monitoring ─> system ─> shared
                    └────> engine ─────────────────┘
```

| Crate | Responsibility |
| --- | --- |
| `shared` | Types that cross the boundary: readings, snapshots, errors, translation keys. Only depends on serde. |
| `system` | Operating system, session and hardware. |
| `monitoring` | Samples with rates, processes, background monitor. |
| `engine` | Everything that modifies the system: optimizations, history, startup entries, cleaning. |
| `core` | `Engine`, the only entry point: paths, configuration, logging, translations, diagnostics, games. |
| `apps/cli` | Presents what `core` returns. |
| `apps/desktop` | Tauri commands and events over `core`. The interface goes in its `ui` folder. |

A crate is added when it separates something. Optimizations, history and startup entries share the same mechanism, so they are one crate.

## Rules

- **Interfaces use `core` only.** They hold no logic, and `core` knows nothing about them.
- **The backend returns translation keys**, not sentences.
- **Missing data is explicit.** `Reading<T>` is a value or a reason.
- **Reading never writes.** Only commands that change something create files.
- **Platform code stays in `windows.rs` and `linux.rs`.** Linux readers take the file system root as a parameter, so their tests run anywhere.

## Monitoring

`Monitor` owns one thread. It can be paused, and then uses no processor time. Rates are computed from the real time between samples, so the first sample has none. There is no async runtime: one thread that waits does not need it.

## Why not take every value from sysinfo

`sysinfo` 0.40.5 provides most readings. These were compared with Windows and replaced:

| Reading | Problem | Replacement |
| --- | --- | --- |
| GPU memory | Returned the memory of the calling process | PDH `GPU Adapter Memory` |
| GPU load | Added all engines, which can exceed 100 % | Busiest engine, PDH `GPU Engine` |
| Processor by process | Near zero under load | Accumulated processor time over elapsed time |
| Page file use | 0 with 765 MiB in use | PDH `Paging File` |

On Linux, GPU data comes from sysfs because `sysinfo` loads NVML on each refresh when there is an NVIDIA card.

Threads of the desktop application never emit events themselves. A separate thread that nobody waits for delivers them, so a slow interface does not delay the measurements. It also avoids a deadlock on closing if Tauri is ever built with its `tracing` feature, which makes emitting wait for the main thread.

## Graphical interface: Tauri 2

| Option | For | Against |
| --- | --- | --- |
| **Tauri 2 + TypeScript** | CSS suits a glass design; Rust core used directly; small binary | WebView2 processes use memory; WebKitGTK behaves differently on Linux |
| Slint | No web view, likely lighter | Blur and glass effects need custom work; smaller design ecosystem |
| Electron | Same engine everywhere | Ships a whole browser |

Tauri 2 is the choice, with two warnings:

- WebView2 needs about 77 MiB for an [empty page](BENCHMARKS.md), which leaves very little of the goal of 100 MB.
- Native window blur [is not available on Linux](https://docs.rs/window-vibrancy/). The design needs an opaque alternative there.

React or Svelte is a decision for the interface contributor: the contract is plain TypeScript. Svelte adds less runtime code.
