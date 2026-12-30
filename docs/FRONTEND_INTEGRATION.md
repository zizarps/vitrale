# Frontend integration

For whoever builds the graphical interface.

## The contract

`contracts/typescript` holds one file per type, generated from Rust. Do not edit them. CI fails if they are out of date.

```ts
import type { Snapshot } from "../contracts/typescript/Snapshot";
```

`CONTRACT_VERSION` in `crates/shared/src/lib.rs` increases when a change breaks existing consumers.

## Working with real data today

The CLI prints the same types:

```sh
vitrale info --json                    # SystemInfo
vitrale status --json                  # Snapshot
vitrale monitor --json --count 60      # one Snapshot per line
vitrale processes --json               # ProcessInfo[]
vitrale processes --tree --json        # ProcessNode[]
vitrale capabilities --json            # Capability[]
vitrale config show --json             # Config
vitrale optimizations --json           # Optimization[]
vitrale history --json                 # ChangeRecord[]
vitrale clean --json                   # CleanupReport[]
vitrale diagnose --json                # Finding[]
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

**Identifiers.** `GpuSample.adapter_id` and `MonitorInfo.adapter_id` match `GpuInfo.adapter_id`, and `DiskSample.mount_point` matches `VolumeInfo.mount_point`. Adapter identifiers change after a restart; do not store them.

**Untrusted text.** Process, volume and network names come from third parties. Insert them as text, never as HTML.

**Destructive actions.** `clean` deletes permanently. Show `scan_cleanup` and ask first. `apply` and `set_startup` can be undone, but show `changes` before.

## Application

`apps/desktop` is a Tauri 2 application. Its interface is in `ui`, and `npm run build` writes it to `dist`. See the [development guide](DEVELOPMENT.md).

| File | Content |
| --- | --- |
| `src/api.ts` | Typed commands and events |
| `src/text.ts` | Translations and formats |
| `src/dom.ts` | Elements, cards, buttons and errors |
| `src/surface.ts` | Which elements are glass, and when to draw it |
| `src/glass.ts`, `src/shaders.ts` | The shader |
| `src/pages/` | One file per section |

The content security policy blocks inline scripts and remote files. Include fonts and images in the application.

## Design

- Titles: Sora SemiBold 24. Texts: Inter 14. Secondary texts: white at 65 %.
- Icons: Solar, Linear when inactive and Bold when active. List new ones in `build.mjs`.
- Space between elements: 24 px. Title bar: 40 px. Side bar: 72 px.
- Mark an element as glass with `data-glass`: `bar`, `card` or `panel`.

| Glass | Radius | Depth | Frost | Shadow |
| --- | --- | --- | --- | --- |
| `bar` | 36 | 70 | 4 | no |
| `card` | 40, smoothing 60 % | 40 | 10 | Y 8, blur 32, black 20 % |
| `panel` | like `card` | 40 | 10 | like `card` |

All have a white fill of 8 %, refraction 100, dispersion 15 and a border of 1 px. Figma does not publish its formula, so the shader matches it by eye.

`panel` is not in Figma. It halves the light of the background, because texts at 65 % could not be read over its bright bands.

`Glass.setImage` replaces the drawn background with an image.

## Commands

Call them with `invoke`. A failure rejects with an `ErrorReport`.

| Command | Arguments | Returns |
| --- | --- | --- |
| `system_info` | | `SystemInfo` |
| `processes` | | `ProcessInfo[]` |
| `capabilities` | | `Capability[]` |
| `diagnose` | | `Finding[]` |
| `optimizations` | | `Optimization[]` |
| `profiles` | | `Profile[]` |
| `apply` | `id` | `ChangeRecord \| null` |
| `history` | | `ChangeRecord[]` |
| `restore` | `record`, `force` | `ChangeRecord` |
| `startup_entries` | | `StartupEntry[]` |
| `set_startup` | `id`, `enabled` | `ChangeRecord \| null` |
| `scan_cleanup` | `kinds` | `CleanupReport[]` |
| `clean` | `kinds` | `CleanupReport[]` |
| `installed_apps` | | `InstalledApp[]` |
| `games` | | `GameProfile[]` |
| `set_game` | `game` | |
| `remove_game` | `process` | |
| `games_watch_start`, `games_watch_stop` | | |
| `get_config` | | `Config` |
| `set_setting` | `name`, `value` | `Config` |
| `update_ready` | | Version, or `null` |
| `update_restart` | | |
| `translations` | | `Record<string, string>` |
| `monitor_start`, `monitor_pause`, `monitor_resume` | | |

`null` from `apply` or `set_startup` means that nothing had to change. `kinds: []` means every kind for `scan_cleanup`, and only the default ones for `clean`.

| Event | Payload |
| --- | --- |
| `snapshot` | `Snapshot` |
| `game` | `GameEvent` |
| `game_watch_failed` | `ErrorReport` |
| `update_ready` | Version |

Call `monitor_start` again after changing the monitoring settings, and pause it while the window is hidden. Closing the application stops the game watcher and restores the values.

Texts of an item use its identifier: `optimization.<id>.name`, `optimization.<id>.description`, `cleanup.<id>.name`, `cleanup.<id>.description` and `profile.<id>`.
