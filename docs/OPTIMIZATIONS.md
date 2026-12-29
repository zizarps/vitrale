# Optimizations

**None is implemented yet.** This page sets what each one must provide. The engine is phase 3.

## Requirements

Every optimization declares its identifier, translated name and description, category, supported systems and versions, risk, permissions, dependencies, conflicts, need to restart, and technical references. It must be able to:

1. **Detect** the current state.
2. **Preview** the exact change, which is also the dry run.
3. **Back up** the previous state to disk before touching anything.
4. **Apply** it. Doing it twice changes nothing the second time.
5. **Verify** it by reading the state again.
6. **Restore** the saved state, including "the value did not exist".

If something cannot be undone, the user is told before it runs. Performance claims need a reproducible measurement.

## Never accepted

Disabling antivirus, firewall or security updates; removing services in bulk; registry cleaners; memory "boosters"; deleting system files; placebo tweaks; injecting code into games or touching anticheat software.

## Notes from existing tools

- **WinUtil** undoes tweaks from a menu or falls back to System Restore. Here, the previous value of each setting is stored, and restore points are only an extra.
- **GameMode** applies a default governor on exit in some versions, instead of the original one. Restoring must use the value that was found.
- **BleachBit** had a privilege escalation through directory junctions ([CVE-2026-55567](https://osv.dev/vulnerability/CVE-2026-55567)). See the [security model](SECURITY_MODEL.md).
- **Stacer** is widely packaged but [abandoned](https://github.com/oguzhaninan/Stacer).
