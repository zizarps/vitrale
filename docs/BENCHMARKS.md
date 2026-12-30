# Benchmarks

Reproduce with `cargo build --release` and the two scripts below, with nothing else compiling. Each one takes about a minute.

Machine: Core i7-13620H (16 threads), 32 GB, NVMe SSD, Windows 11 build 26300, about 480 processes, NVIDIA sensors off, `x86_64-pc-windows-gnu`. Measured on 2026-12-29 with version 0.1.0.

## Command line: `scripts/measure.ps1`

| Measurement | Result |
| --- | --- |
| Program size | 2.2 MiB |
| `config show`, start to end | 23 ms median (15 runs; one took 463 ms) |
| `info`, start to end | 52 ms median, 57 ms maximum (10 runs) |
| `monitor` every 1 s | 0.27 % of the processor, 19 MiB of working set |
| `monitor` every 5 s | 0.03 % of the processor, 19 MiB of working set |

12 seconds per interval, on a laptop in normal use. An earlier run gave 0.33 % and 0.07 %, so expect that much variation.

## Desktop application: `scripts/measure-desktop.ps1`

With the unstyled page that checks the bridge, one sample per second, and every WebView2 process included.

| Measurement | Result |
| --- | --- |
| Program size | 6.7 MiB |
| Window visible | 124 to 477 ms (5 starts) |
| Memory, window visible | 88 MiB in 7 processes, 11 MiB of them ours |
| Memory, minimized | 90 MiB |
| Processor, window visible | 0.25 % |
| Processor, minimized | 0.18 % |

Memory is the private working set, like Task Manager. The time is until the window is visible, not until its content is.

## Goals

| Goal | State |
| --- | --- |
| Under 1 % of processor when idle | Met |
| Under 100 MB of memory, all processes | Met with an empty page (92 MB). **The final interface has about 8 MB left**, so it will probably exceed it |
| Start in under 2 s | Met with an empty page |
| 60 FPS interface | Not measurable yet |

Blur effects, large images and a component library all add memory. Measure while the interface grows.
