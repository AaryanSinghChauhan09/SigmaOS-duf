# SigmaOS-duf

df-style disk-free table: mount enumeration, statvfs space/inode accounting, human/JSON output

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-duf`, `disk-free-table`, `filesystem-usage`
- **Depends on:** none declared
- **Test evidence:** `18 tests green; live-verified on real mounts`
- **Next milestone:** Published; ongoing maintenance

## Overview

`df`-style disk-free table for SigmaOS — enumerates mounted
filesystems, reports size/used/available with human-readable units,
usage bars, and optional inode accounting.

Inspired by `duf(1)` / `df(1)`; clean-room Rust.

## Usage

```sh
sigmaos-duf                 # all real filesystems, human sizes
sigmaos-duf -i              # include inode columns
sigmaos-duf -T              # include filesystem type
sigmaos-duf -B              # raw byte counts
sigmaos-duf -f ext4         # filter by mount/source/type substring
sigmaos-duf -m FILE         # read mounts from FILE (default /proc/mounts)
sigmaos-duf --json          # machine-readable output
sigmaos-duf -n              # omit header row
```

Output is sorted by usage percentage (highest first). Each row shows
total/used/available, a `USE%` column, a 20-cell `#`/`-` usage bar,
the mount point, and the backing source.

## How it works

- Mounts are parsed from `/proc/mounts` (or `-m FILE`) including fs(5)
  octal escapes (`\040` for space).
- Pseudo/virtual filesystems (proc, sysfs, tmpfs, cgroup*, overlay,
  devpts, fuse portals, …) are filtered by fstype *and* source prefix.
- Per-mount statistics come from `statvfs(2)` via `libc`:
  `f_blocks`/`f_bfree`/`f_bavail` for space and
  `f_files`/`f_favail` for inodes.
- Used = `total - f_bfree` (df convention); Avail = `f_bavail`
  (unprivileged-available, excluding reserved blocks).
- Mount points that fail `statvfs` are skipped silently (stale
  mount entries).

## Differences from `df`

- Single binary, no external helpers.
- Pseudo-filesystem filtering is built in (df shows them with `-a`).
- `--json` emits one object per filesystem with exact byte counts and
  `used_pct`/`iused_pct` fractions.
- No `--output` field selection, no POSIXLY_CORRECT quirks — SigmaOS
  scope.

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## License

GPL-3.0-or-later

## See Also

- `man df(1)`, `man statvfs(2)`

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-duf)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
