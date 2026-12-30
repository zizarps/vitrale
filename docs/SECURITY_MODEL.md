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
| Data leaving the machine | No telemetry. The only connection is the installed desktop application asking GitHub for new versions, which can be turned off. GitHub sees the IP address, as with any visit |
| Tampered update | Each update is signed. The application contains the public key, checks the signature before running anything, and requires the signature to name the announced version |
| Dependencies | `cargo deny` checks advisories, licenses and sources in CI. Actions are pinned by commit |

The log is off by default. When enabled, it stays on the machine and is limited to two files of about 2 MiB, checked at start-up.

## Known limits

- Programs have no Windows certificate. The checksums detect damage, not a compromised build.
- Whoever obtains the private key of the updates and can publish a release controls every installed copy. The key is only in the secrets of the repository and in the copy of its owner.
- A portable folder that others can write to is not protected: they could replace the program itself.

## Changes to the system

- **Closed list.** An interface names an optimization, a startup entry or a kind of file. There is no way to pass a command, a registry path or a directory.
- **Current user only.** Nothing asks for administrator rights, and changing anything while elevated is refused. With elevation the settings could belong to another account.
- **Backup first**, flushed to disk before the first write.
- **Records are checked.** A record in `history` that names a setting outside the closed list is rejected.
- **One change at a time**, with a lock the system releases after a crash.

On Linux, `powerprofilesctl`, `gsettings` and the package manager are run with fixed arguments and without a shell. They are found through `PATH`, like any command of the user.

## Deleting files

Deleted files cannot be recovered, so the command line only shows them unless `--yes` is given.

- Only fixed directories below the local data or cache directory of the user.
- Each direct child is removed whole or not at all. It stays if anything inside is recent, is a link or junction, or cannot be read.
- The item is renamed first, which fails on Windows if a program has it open.
- Deletion uses `remove_dir_all` of the Rust standard library, which does not follow links that appear meanwhile.
- Running elevated is refused, so another program of the user gains nothing by redirecting a deletion. That was the mechanism of the BleachBit escalation.

## Desktop application

- The interface can only call the listed commands and receive events. It has no access to files, the shell or the network.
- The content security policy only allows files of the application.
