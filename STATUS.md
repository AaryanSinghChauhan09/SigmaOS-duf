# STATUS — SigmaOS-duf

## Status: Beta (implemented)

`df`-style disk-free table. Parses `/proc/mounts`, filters pseudo
filesystems, reports per-mount space + inode usage via `statvfs(2)`,
sorted by usage %, with human/byte/JSON output modes.

## Verified

- 18 tests green (7 unit + 11 CLI), clippy `-D warnings` + fmt clean.
- Live-verified on real system: `/` 467.9 GiB (66%), `/boot/efi`
  511 MiB vfat, ecryptfs home mount reported with real stats.
- `--json` emits valid array of per-fs objects.

## Honest limits

- No `--output` field selection, no mount/unmount actions.
- No filesystem-type-specific columns (df's `-T` covered by `-T` flag).
- Reserved-block accounting shown via Avail (bavail) but no separate
  reserved column.
- ecryptfs/fuse mounts that pass through to an underlying fs show
  identical stats to that fs (kernel behavior, not a bug).

## Next

- Publish to GitHub (backlog pending rate limit).
