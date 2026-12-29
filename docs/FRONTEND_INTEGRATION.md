# Frontend integration

For whoever builds the graphical interface. The Tauri application does not exist yet; this describes what it can rely on.

## The contract

`contracts/typescript` holds one file per type, generated from Rust. Do not edit them. CI fails if they are out of date.

```ts
import type { Snapshot } from "../contracts/typescript/Snapshot";
```

`CONTRACT_VERSION` in `crates/shared/src/lib.rs` increases when a change breaks existing consumers.

## Working with real data today

No Tauri or mock needed. The CLI prints the same types:

```sh
optimizer info --json                    # SystemInfo
optimizer status --json                  # Snapshot
optimizer monitor --json --count 60      # one Snapshot per line
optimizer processes --json               # ProcessInfo[]
optimizer processes --tree --json        # ProcessNode[]
optimizer capabilities --json            # Capability[]
optimizer config show --json             # Config
```

Output is `{ "contract_version": 1, "data": … }`. Errors go to standard error as `{ "contract_version": 1, "error": ErrorReport }` with exit code 1.

## Rules for the interface

**Readings.** Many values are `Reading<T>`. Never turn a missing one into 0:

```ts
function show(reading: Reading<number>, t: (key: string) => string) {
  return reading.status === "available"
    ? `${reading.value.toFixed(0)} %`
    : t(`reason.${reading.reason}`);
}
```

**Not yet sampled.** `not_yet_sampled` is a loading state. The background monitor already discards its first sample.

**Capabilities.** Hide or disable what `Capability.state` reports as unavailable, and show the reason.

**Text.** Errors carry `message.key` and `message.params`. Translations are flat JSON files in `locales/`, with `{name}` placeholders. Match on `code`, not on text. `detail` is technical and untranslated.

**Units.** Bytes, bytes per second, degrees Celsius, watts, MHz, and percentages from 0 to 100. `ProcessInfo.cpu_percent` is a share of the whole processor, like Task Manager.

**Identifiers.** `GpuSample.adapter_id` matches `GpuInfo.adapter_id`, and `DiskSample.mount_point` matches `VolumeInfo.mount_point`. Adapter identifiers change after a restart; do not store them.

**Untrusted text.** Process, volume and network names come from third parties. Insert them as text, never as HTML.

## Planned Tauri commands

Not implemented. Each will call one method of `Engine`, and none will accept a command line or a path to run.

| Command | `Engine` method | Returns |
| --- | --- | --- |
| `system_info` | `system_info` | `SystemInfo` |
| `processes` | `processes` | `ProcessInfo[]` |
| `capabilities` | `capabilities` | `Capability[]` |
| `get_config` | `config` | `Config` |
| `set_setting(name, value)` | `set_setting` | `Config` |
| `monitor_start`, `monitor_pause`, `monitor_resume` | `start_monitor`, `Monitor` | event `snapshot` with `Snapshot` |

These methods block while they measure, so the application must call them outside the interface thread. Pause the monitor when the window is minimized.
