# Security model

## In place

| Risk | Measure |
| --- | --- |
| Excess privileges | Runs as the current user and never asks for elevation |
| Damage while reading | Reading commands write nothing; a test checks it |
| Corrupt configuration | Written to a temporary file, flushed and renamed. A damaged file is reported and kept |
| Downgrade | A file from a newer version is refused, not rewritten |
| Bad values | Ranges are checked both on `config set` and on load. Unknown settings are errors |
| Planted DLL next to the portable program | `nvml.dll` is loaded from its absolute System32 path |
| Terminal escape sequences in process names | Control characters are replaced |
| Data leaving the machine | There is no network code and no telemetry |
| Dependencies | `cargo deny` checks advisories, licenses and sources in CI. Actions are pinned by commit |

The log is off by default. When enabled, it stays on the machine and is limited to two files of about 2 MiB, checked at start-up.

## Known limits

- Programs are not signed. The checksums detect damage, not a compromised build.
- A portable folder that others can write to is not protected: they could replace the program itself.

## Required before anything modifies the system

- **Closed list of actions.** An interface or an imported profile can only name a known action, never a command, a registry path or a file.
- **Elevation for one operation**, not for the whole program. The elevated part validates everything again.
- **Backup first**, on disk, so an interrupted change can be restored at the next start.
- **One change at a time** between processes.
- **Safe deletion.** Work from open handles, do not follow symbolic links, junctions or other reparse points, and check the final path against the allowed folder. Do not clean user-writable folders with elevated rights: that is how the BleachBit escalation worked.
