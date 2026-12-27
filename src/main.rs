//! sigmaos-duf — disk-free table CLI.

#![forbid(unsafe_code)]

use sigmaos_duf_lib as duf;
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
sigmaos-duf — disk-free table (df-style)

Usage: sigmaos-duf [OPTIONS]

Options:
  -h, --help          show this help
  -m FILE, --mounts FILE  read mounts from FILE (default /proc/mounts)
  -f NEEDLE, --filter NEEDLE  only filesystems matching mount/source/type
  -H, --human         human-readable sizes (default)
  -B, --bytes         raw byte counts
  -i, --inodes        also show inode usage
  -T, --fstype        include filesystem type column
  -n, --no-header     omit header row
      --json          JSON output
      --version       print version
";

fn human(n: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if n < 1024 {
        return format!("{n}B");
    }
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i + 1 < UNITS.len() {
        v /= 1024.0;
        i += 1;
    }
    format!("{v:.1}{}", UNITS[i])
}

fn bar(pct: f64, width: usize) -> String {
    let filled = (pct.clamp(0.0, 1.0) * width as f64).round() as usize;
    format!("{}{}", "#".repeat(filled), "-".repeat(width - filled))
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut mounts: Option<PathBuf> = None;
    let mut filter = String::new();
    let mut bytes = false;
    let mut inodes = false;
    let mut fstype_col = false;
    let mut no_header = false;
    let mut json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--version" => {
                println!("sigmaos-duf {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "-m" | "--mounts" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("sigmaos-duf: --mounts requires a file");
                    return ExitCode::from(2);
                }
                mounts = Some(PathBuf::from(&args[i]));
            }
            "-f" | "--filter" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("sigmaos-duf: --filter requires a value");
                    return ExitCode::from(2);
                }
                filter = args[i].clone();
            }
            "-H" | "--human" => bytes = false,
            "-B" | "--bytes" => bytes = true,
            "-i" | "--inodes" => inodes = true,
            "-T" | "--fstype" => fstype_col = true,
            "-n" | "--no-header" => no_header = true,
            "--json" => json = true,
            other => {
                eprintln!("sigmaos-duf: unknown option: {other}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let mut v = match duf::collect(mounts.as_deref()) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("sigmaos-duf: {e}");
            return ExitCode::from(1);
        }
    };
    duf::sort_by_usage(&mut v);
    let shown = duf::filter(&v, &filter);

    if json {
        println!("[");
        for (idx, f) in shown.iter().enumerate() {
            let comma = if idx + 1 == shown.len() { "" } else { "," };
            println!(
                "  {{\"source\":\"{}\",\"mount\":\"{}\",\"fstype\":\"{}\",\"total\":{},\"used\":{},\"avail\":{},\"free\":{},\"itotal\":{},\"iused\":{},\"ifree\":{},\"used_pct\":{:.4},\"iused_pct\":{:.4}}}{}",
                json_escape(&f.source),
                json_escape(&f.mount.to_string_lossy()),
                json_escape(&f.fstype),
                f.total, f.used, f.avail, f.free,
                f.itotal, f.iused, f.ifree,
                f.used_pct(), f.iused_pct(),
                comma
            );
        }
        println!("]");
        return ExitCode::SUCCESS;
    }

    let sz = |n: u64| if bytes { n.to_string() } else { human(n) };

    if !no_header {
        let mut hdr = format!(
            "{:>10} {:>10} {:>10} {:>6}  {:<24}",
            "SIZE", "USED", "AVAIL", "USE%", "MOUNTED ON"
        );
        if fstype_col {
            hdr = format!("{hdr} {:<10}", "TYPE");
        }
        if inodes {
            hdr = format!("{hdr}  {:>12} {:>12}", "IUSED", "IFREE");
        }
        println!("{hdr}");
        println!("{}", "-".repeat(hdr.len()));
    }

    for f in shown {
        let pct = format!("{:.0}%", f.used_pct() * 100.0);
        let mut line = format!(
            "{:>10} {:>10} {:>10} {:>6}  {:<24}",
            sz(f.total),
            sz(f.used),
            sz(f.avail),
            pct,
            f.mount.display()
        );
        if fstype_col {
            line = format!("{line} {:<10}", f.fstype);
        }
        if inodes {
            line = format!("{line}  {:>12} {:>12}", f.iused, f.ifree);
        }
        println!("{line}  [{}] {}", bar(f.used_pct(), 20), f.source);
    }

    ExitCode::SUCCESS
}
