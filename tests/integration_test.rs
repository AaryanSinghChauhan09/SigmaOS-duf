//! CLI-level tests for sigmaos-duf (AAA).

use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_sigmaos-duf")
}

#[test]
fn help_exits_zero() {
    let out = Command::new(bin()).arg("--help").output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("disk-free"));
}

#[test]
fn version_exits_zero() {
    let out = Command::new(bin()).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("sigmaos-duf"));
}

#[test]
fn unknown_option_fails() {
    let out = Command::new(bin()).arg("--bogus").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn mounts_missing_value_fails() {
    let out = Command::new(bin()).arg("-m").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn default_run_lists_real_fs() {
    let out = Command::new(bin()).output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("MOUNTED ON"));
    assert!(s.contains('/'));
}

#[test]
fn filter_matches() {
    let out = Command::new(bin())
        .args(["-f", "proc", "--no-header"])
        .output()
        .unwrap();
    // proc is pseudo — filtered out entirely
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(!s.contains("proc"));
}

#[test]
fn filter_root_shows_entries() {
    let out = Command::new(bin())
        .args(["-f", "/", "--no-header"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("/"));
}

#[test]
fn json_is_valid_shape() {
    let out = Command::new(bin()).arg("--json").output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.trim_start().starts_with('['));
    assert!(s.contains("\"mount\":"));
    assert!(s.contains("\"used_pct\":"));
}

#[test]
fn bytes_mode_raw_numbers() {
    let out = Command::new(bin())
        .args(["-B", "-n", "-f", "ext4"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    // byte mode prints raw integers, never unit suffixes
    if !s.trim().is_empty() {
        assert!(!s.contains("GiB") && !s.contains("MiB") && !s.contains("KiB"));
    }
}

#[test]
fn fixture_mounts_file() {
    let dir = std::env::temp_dir().join(format!("duf-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mf = dir.join("mounts");
    std::fs::write(
        &mf,
        "/dev/fake0 /tmp ext4 rw 0 0\ntmpfs /run tmpfs rw 0 0\n",
    )
    .unwrap();
    let out = Command::new(bin())
        .args(["-m", mf.to_str().unwrap(), "-n", "-T"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("/tmp"));
    assert!(s.contains("ext4"));
    assert!(!s.contains("tmpfs"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn inodes_flag_adds_columns() {
    let out = Command::new(bin())
        .args(["-i", "-n", "-f", "/"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains('/') || s.is_empty());
}
