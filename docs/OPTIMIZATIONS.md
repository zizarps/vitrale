# Optimizations

Every optimization is a preference of the current user that the system already lets the user change. None needs administrator rights, and none promises a number of frames per second: measure your own case.

`optimizer optimizations` shows the exact values on your machine.

## Windows

| Identifier | Change | Cost |
| --- | --- | --- |
| `game_mode_on` | Turns on Game Mode | The effect depends on the game |
| `game_recording_off` | Turns off game recording | Game Bar cannot capture video |
| `high_performance_power` | High performance power plan | Power, heat and noise |
| `power_saver` | Power saver plan | Slower |
| `transparency_off` | Opaque windows and taskbar | Appearance |
| `advertising_id_off` | No advertising identifier | None known |
| `app_launch_tracking_off` | Windows does not record opened applications | Start does not list the most used |
| `tailored_experiences_off` | Diagnostic data is not used for suggestions | None known |

Many laptops hide the classic power plans. The two plans are then reported as not available, and no plan is created.

## Linux

| Identifier | Change | Needs |
| --- | --- | --- |
| `high_performance_power` | `performance` profile | power-profiles-daemon |
| `power_saver` | `power-saver` profile | power-profiles-daemon |
| `gnome_animations_off` | No GNOME animations | GNOME |
| `gnome_usage_stats_off` | No usage statistics | GNOME |

Restoring a GNOME setting writes its previous value explicitly, even if it was the default.

## Profiles

`gaming`, `performance`, `battery` and `privacy` are sets of the optimizations above. What a machine lacks is reported and skipped.

## How a change works

1. **Detect** the current values.
2. **Preview** them. Without `--yes` nothing else happens.
3. **Save** the previous values in `history`, flushed to disk.
4. **Write** and read back each value. If one fails, the earlier ones are undone.
5. **Restore** the exact previous value, including "it did not exist".

If something else modified the value later, restoring stops and says so. `--force` overrides it. A change interrupted by a power cut stays listed as interrupted and can be restored.

## Adding one

It needs a page of the system vendor or project that supports the setting, a cost stated in its description, and an entry in `crates/engine/src/catalog.rs` with its texts in `locales/`. The setting must be readable and restorable.

## Evidence

Microsoft documents `Start_TrackProgs` for the current user. For the other Windows values, the linked pages describe the feature, and the value is the one the Settings application writes; it was observed on Windows 11 build 26300, not found in the documentation. The same applies to the `StartupApproved` key used by Task Manager.

## Never accepted

Disabling antivirus, firewall or security updates; removing services in bulk; registry cleaners; memory "boosters"; deleting system files; placebo tweaks; injecting code into games or touching anticheat software.

Undocumented "suggested content" values were left out for lack of a reference.
