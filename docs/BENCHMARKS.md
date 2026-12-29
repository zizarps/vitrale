# Benchmarks

Reproduce with `cargo build --release` and `scripts/measure.ps1`, with nothing else compiling. It takes about a minute.

## 2026-12-29, command line, version 0.1.0

Core i7-13620H (16 threads), 32 GB, NVMe SSD, Windows 11 build 26300, 473 processes, NVIDIA sensors off, `x86_64-pc-windows-gnu`.

| Measurement | Result |
| --- | --- |
| Program size | 1.8 MiB |
| `config show`, start to end | 42 ms median, 73 ms maximum (15 runs) |
| `info`, start to end | 93 ms median, 115 ms maximum (10 runs) |
| `monitor` every 1 s | 0.33 % of the processor, 19 MiB of working set |
| `monitor` every 5 s | 0.07 % of the processor, 19 MiB of working set |

One run of 20 seconds per interval, on a laptop in normal use, so expect some variation. One sample costs about 53 ms of processor time. Which part of the sample costs most has not been profiled.

## Goals

| Goal | State |
| --- | --- |
| Under 1 % of processor when idle | Met by the core. The interface does not exist |
| Under 100 MB of memory, all processes | 19 MiB for the core. Unknown with WebView2 |
| Start in under 2 s | Met by the command line. Unknown with an interface |
| 60 FPS interface | Not measurable yet |
