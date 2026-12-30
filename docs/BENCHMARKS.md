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

Every WebView2 process included, one sample per second. Memory is the private working set, like Task Manager.

| | Empty page | Interface with glass | Without transparency |
| --- | --- | --- | --- |
| Memory | 88 MiB | 116 MiB | 104 MiB |
| Processor, overview open | 0.25 % | 0.52 % | not measured |
| Processor, other sections | | 0.00 % | 0.12 % |

The columns with the interface were measured while a game was running, with one launch each, so the use of processor is only indicative. The one without transparency comes from a development build, where glass used 112 MiB.

The graphics process takes 45 MiB with glass and 35 MiB without it.

Window visible: 124 to 477 ms with the empty page (5 starts). Not measured with the interface.

## Goals

| Goal | State |
| --- | --- |
| Under 1 % of processor when idle | Met, also with the interface |
| Under 100 MB of memory, all processes | **Not met**: 122 MB with glass, 109 MB without transparency. WebView2 alone takes most of it |
| Start in under 2 s | Met with an empty page |
| 60 FPS interface | Not measured |
