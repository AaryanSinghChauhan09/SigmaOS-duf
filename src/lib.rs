//! duf — disk-free table engine for SigmaOS.
//!
//! `df`-style filesystem usage report: enumerates mounts from
//! `/proc/mounts` (or a fixture file), filters pseudo filesystems,
//! calls `statvfs(2)` via libc for block/inode accounting, and renders
//! a sorted table with human-readable sizes.
//!
//! Inspired by `duf(1)` / `df(1)`; clean-room Rust.

#![warn(missing_docs)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// One mounted filesystem's usage.
#[derive(Debug, Clone)]
pub struct FsUsage {
    /// Device or source spec (e.g. `/dev/nvme0n1p2`, `tmpfs`).
    pub source: String,
    /// Mount point.
    pub mount: PathBuf,
    /// Filesystem type.
    pub fstype: String,
    /// Total size in bytes.
    pub total: u64,
    /// Used bytes (total - available-to-unprivileged).
    pub used: u64,
    /// Free bytes available to unprivileged users.
    pub avail: u64,
    /// Free bytes including reserved blocks.
    pub free: u64,
    /// Inode totals.
    pub itotal: u64,
    /// Inodes used.
    pub iused: u64,
    /// Inodes free.
    pub ifree: u64,
}

impl FsUsage {
    /// Used fraction 0.0–1.0 (size basis).
    pub fn used_pct(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.used as f64 / self.total as f64
        }
    }

    /// Inode used fraction.
    pub fn iused_pct(&self) -> f64 {
        if self.itotal == 0 {
            0.0
        } else {
            self.iused as f64 / self.itotal as f64
        }
    }
}

/// duf errors.
#[derive(Debug, thiserror::Error)]
pub enum DufError {
    /// I/O failure.
    #[error("io: {0}")]
    Io(#[from] io::Error),
}

/// Filesystem types never worth reporting (pseudo/virtual).
const SKIP_FSTYPES: &[&str] = &[
    "proc",
    "sysfs",
    "devpts",
    "tmpfs",
    "devtmpfs",
    "cgroup",
    "cgroup2",
    "pstore",
    "bpf",
    "tracefs",
    "debugfs",
    "configfs",
    "fusectl",
    "mqueue",
    "hugetlbfs",
    "securityfs",
    "selinuxfs",
    "efivarfs",
    "autofs",
    "binfmt_misc",
    "nsfs",
    "ramfs",
    "overlay",
    "squashfs",
    "fuse.gvfsd-fuse",
    "fuse.portal",
];

/// Mounts whose *source* marks them pseudo even if fstype differs.
fn is_pseudo(source: &str, fstype: &str) -> bool {
    SKIP_FSTYPES.contains(&fstype)
        || source == "tmpfs"
        || source.starts_with("udev")
        || source.starts_with("proc")
        || source.starts_with("sysfs")
        || source.starts_with("devpts")
        || source.starts_with("cgroup")
        || source.starts_with("overlay")
        || source.starts_with("shm")
        || source.starts_with("none")
        || source.starts_with("sunrpc")
}

/// Parse `/proc/mounts`-format lines into (source, mount, fstype).
/// Handles octal escapes (`\040` space etc.) per fs(5).
fn parse_mounts(text: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 3 {
            continue;
        }
        let unescape = |s: &str| -> String {
            let mut r = String::with_capacity(s.len());
            let mut chars = s.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    match chars.next() {
                        Some('0') => {
                            let oct: String = chars.by_ref().take(2).collect();
                            if let Ok(v) = u8::from_str_radix(&format!("0{oct}"), 8) {
                                r.push(v as char);
                            }
                        }
                        Some(other) => r.push(other),
                        None => r.push('\\'),
                    }
                } else {
                    r.push(c);
                }
            }
            r
        };
        out.push((
            unescape(fields[0]),
            unescape(fields[1]),
            fields[2].to_string(),
        ));
    }
    out
}

/// statvfs wrapper. `path` must exist.
fn statvfs(path: &Path) -> io::Result<(u64, u64, u64, u64, u64, u64)> {
    let cpath = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"))?;
    // SAFETY: statvfs writes into a fully-initialized struct; cpath is a
    // valid NUL-terminated path for the call duration.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(cpath.as_ptr(), &mut st) };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    let frsize = st.f_frsize.max(1) as u64;
    let total = st.f_blocks as u64 * frsize;
    let free = st.f_bfree as u64 * frsize;
    let avail = st.f_bavail as u64 * frsize;
    let itotal = st.f_files as u64;
    let ifree = st.f_favail as u64;
    let iused = itotal.saturating_sub(ifree);
    Ok((
        total,
        total.saturating_sub(free),
        avail,
        free,
        itotal,
        iused,
    ))
}

/// Collect usage for every non-pseudo mount under `mounts_file`
/// (default `/proc/mounts`). Entries whose mount point can't be statvfs'd
/// are skipped.
pub fn collect(mounts_file: Option<&Path>) -> Result<Vec<FsUsage>, DufError> {
    let path = mounts_file
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/proc/mounts"));
    let text = fs::read_to_string(&path)?;
    let mut out = Vec::new();
    for (source, mount, fstype) in parse_mounts(&text) {
        if is_pseudo(&source, &fstype) {
            continue;
        }
        let mpath = PathBuf::from(&mount);
        let Ok((total, used_reserved, avail, free, itotal, iused)) = statvfs(&mpath) else {
            continue;
        };
        // df semantics: Used = total - free(bfree); Avail = bavail.
        // Report "used" against unprivileged avail for honesty:
        // used = total - avail would understate reserved usage; keep
        // df convention: used = total - bfree, avail = bavail.
        let _ = used_reserved;
        out.push(FsUsage {
            source,
            mount: mpath,
            fstype,
            total,
            used: total.saturating_sub(free),
            avail,
            free,
            itotal,
            iused,
            ifree: itotal.saturating_sub(iused),
        });
    }
    Ok(out)
}

/// Sort usages: highest used% first (df -h style), then by mount path.
pub fn sort_by_usage(v: &mut [FsUsage]) {
    v.sort_by(|a, b| {
        b.used_pct()
            .partial_cmp(&a.used_pct())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.mount.cmp(&b.mount))
    });
}

/// Filter to filesystems whose mount path or source contains `needle`
/// (case-insensitive). Empty needle = all.
pub fn filter<'a>(v: &'a [FsUsage], needle: &str) -> Vec<&'a FsUsage> {
    let n = needle.to_lowercase();
    v.iter()
        .filter(|f| {
            n.is_empty()
                || f.mount.to_string_lossy().to_lowercase().contains(&n)
                || f.source.to_lowercase().contains(&n)
                || f.fstype.to_lowercase().contains(&n)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mounts_basic() {
        let text = "/dev/sda1 / ext4 rw,relatime 0 0\ntmpfs /run tmpfs rw 0 0\n";
        let v = parse_mounts(text);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].0, "/dev/sda1");
        assert_eq!(v[0].1, "/");
        assert_eq!(v[0].2, "ext4");
        assert_eq!(v[1].2, "tmpfs");
    }

    #[test]
    fn parse_mounts_escapes() {
        let text = "/dev/sda1 /mnt/my\\040dir ext4 rw 0 0\n";
        let v = parse_mounts(text);
        assert_eq!(v[0].1, "/mnt/my dir");
    }

    #[test]
    fn pseudo_filtered() {
        assert!(is_pseudo("tmpfs", "tmpfs"));
        assert!(is_pseudo("proc", "proc"));
        assert!(is_pseudo("overlay", "overlay"));
        assert!(is_pseudo("udev", "devtmpfs"));
        assert!(!is_pseudo("/dev/sda1", "ext4"));
        assert!(!is_pseudo("192.168.1.1:/share", "nfs"));
    }

    #[test]
    fn statvfs_root() {
        let (total, used, avail, _free, itotal, iused) = statvfs(Path::new("/")).unwrap();
        assert!(total > 0);
        assert!(used <= total);
        assert!(avail <= total);
        assert!(itotal > 0);
        assert!(iused <= itotal);
    }

    #[test]
    fn collect_real() {
        let v = collect(None).unwrap();
        assert!(!v.is_empty());
        assert!(v.iter().any(|f| f.fstype == "ext4"
            || f.fstype == "xfs"
            || f.fstype == "btrfs"
            || f.fstype == "vfat"
            || f.fstype == "ntfs3"
            || f.fstype == "exfat"));
    }

    #[test]
    fn collect_fixture() {
        let dir = std::env::temp_dir().join(format!("duf-fix-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mf = dir.join("mounts");
        fs::write(
            &mf,
            "/dev/fake1 /tmp ext4 rw 0 0\ntmpfs /run tmpfs rw 0 0\nproc /proc proc rw 0 0\n",
        )
        .unwrap();
        let v = collect(Some(&mf)).unwrap();
        // tmpfs/proc filtered; /tmp ext4 kept if statvfs works
        assert!(v.iter().all(|f| f.fstype != "tmpfs" && f.fstype != "proc"));
        assert!(v.iter().any(|f| f.mount == Path::new("/tmp")));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn sort_and_filter() {
        let mut v = vec![
            FsUsage {
                source: "a".into(),
                mount: "/a".into(),
                fstype: "ext4".into(),
                total: 100,
                used: 10,
                avail: 90,
                free: 95,
                itotal: 10,
                iused: 1,
                ifree: 9,
            },
            FsUsage {
                source: "b".into(),
                mount: "/b".into(),
                fstype: "xfs".into(),
                total: 100,
                used: 80,
                avail: 20,
                free: 25,
                itotal: 10,
                iused: 9,
                ifree: 1,
            },
        ];
        sort_by_usage(&mut v);
        assert_eq!(v[0].mount, Path::new("/b"));
        let f = filter(&v, "xfs");
        assert_eq!(f.len(), 1);
        let f2 = filter(&v, "/a");
        assert_eq!(f2.len(), 1);
    }
}
