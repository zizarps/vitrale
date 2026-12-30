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

- WebView2 needs about 77 MiB for an empty page. With the interface, the application [exceeds the goal](BENCHMARKS.md) of 100 MB.
- Native window blur [is not available on Linux](https://docs.rs/window-vibrancy/). The glass bends a background of its own instead of the desktop.

The interface is plain TypeScript without a framework: seven pages of lists do not need one.

### Glass

A WebGL 2 shader in `ui/src` draws the background and the glass on one canvas under the page. Texts and controls are ordinary HTML, so screen readers and the keyboard work.

The background does not move, so its blurred copies are made once per window size. Glass is drawn again only when an element changes its size, the page scrolls or the section changes. New measurements draw nothing.

[rust-glass](https://github.com/MasterKPG/rust-glass) (MIT or Apache-2.0) was considered. It cannot draw inside a web view: it replaces the window, the layout and every control, so Tauri and the interface in TypeScript would go. It is at version 0.5 and announces breaking changes. Its demo used 227 MiB on the same computer, so it would not solve the use of memory either. No code was taken from it.
