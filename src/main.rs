// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! sigmaos-kernel — SigmaOS kernel interface (userspace).
//!
//! Read-only inspection of the running kernel: release/version, boot
//! command line, loaded modules, sysctl parameters, and feature
//! probes (namespaces, cgroups, eBPF, io_uring, LSM). This is the
//! userspace side of the kernel contract — it does not build or boot
//! a kernel.
//!
//!   sigmaos-kernel info                 Release, version, machine
//!   sigmaos-kernel cmdline              Boot command line
//!   sigmaos-kernel modules              Loaded kernel modules
//!   sigmaos-kernel params [pattern]     /proc/sys/kernel parameters
//!   sigmaos-kernel features             Feature probe report
//!   sigmaos-kernel sysctl <name>        Read a single sysctl

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
sigmaos-kernel — SigmaOS kernel interface (userspace, read-only)

USAGE:
    sigmaos-kernel info                 Kernel release & version
    sigmaos-kernel cmdline              Boot command line (/proc/cmdline)
    sigmaos-kernel modules              Loaded modules (/proc/modules)
    sigmaos-kernel params [substr]      List /proc/sys/kernel params (optional filter)
    sigmaos-kernel sysctl <name>        Read one sysctl (e.g. hostname, random/uuid)
    sigmaos-kernel features             Probe kernel features
    sigmaos-kernel --help | --version
    Add --json to info, cmdline, modules, or features for JSON output.

All data is read live from /proc and /sys; nothing is written.";

/// Root for proc/sysfs — injectable for tests.
fn proc_root() -> PathBuf {
    std::env::var_os("SIGMAOS_PROC_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/proc"))
}

fn read_trim(path: &Path) -> Result<String, String> {
    fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

// ============================ parsing ============================

/// Parse `uname -r`-style release + `/proc/version` into fields.
#[derive(Debug, PartialEq)]
struct KernelInfo {
    release: String,
    version: String,
}

fn parse_proc_version(text: &str) -> KernelInfo {
    // "Linux version 6.8.0-... (builder@host) (gcc ...) #1 SMP ..."
    let mut parts = text.split_whitespace();
    let _linux = parts.next(); // "Linux"
    let _ver_kw = parts.next(); // "version"
    let release = parts.next().unwrap_or("unknown").to_string();
    // machine comes from uname, not /proc/version — left empty here.
    KernelInfo {
        release,
        version: text.lines().next().unwrap_or("").to_string(),
    }
}

/// Parse `/proc/modules`: `name size refcount deps state addr`
#[derive(Debug, PartialEq)]
struct Module {
    name: String,
    size: u64,
    refcount: u32,
    deps: String,
    state: String,
}

fn parse_modules(text: &str) -> Vec<Module> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 5 {
                return None;
            }
            Some(Module {
                name: f[0].to_string(),
                size: f[1].parse().ok()?,
                refcount: f[2].parse().ok()?,
                deps: f[3].to_string(),
                state: f[4].to_string(),
            })
        })
        .collect()
}

/// List regular files under a sysctl directory (recursive).
fn list_sysctl(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let name = format!("{prefix}/{}", e.file_name().to_string_lossy());
        if p.is_dir() {
            list_sysctl(&p, &name, out);
        } else if p.is_file() {
            out.push((name, p));
        }
    }
}

// ============================ features ============================

/// Probe a kernel feature by checking for a proc/sysfs path.
fn probe(path: &Path) -> bool {
    path.exists()
}

fn json_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn cmd_features(json: bool) -> Result<(), String> {
    let proc = proc_root();
    let sys = PathBuf::from("/sys");
    let checks: Vec<(&str, PathBuf)> = vec![
        ("namespaces", proc.join("self/ns")),
        ("cgroup v2", sys.join("fs/cgroup/cgroup.controllers")),
        ("eBPF", sys.join("fs/bpf")),
        ("io_uring", proc.join("sys/kernel/io_uring_disabled")),
        (
            "user namespaces",
            proc.join("sys/kernel/unprivileged_userns_clone"),
        ),
        ("kallsyms", proc.join("kallsyms")),
        ("modules support", proc.join("modules")),
        ("ftrace", sys.join("kernel/tracing")),
        ("seccomp", proc.join("sys/kernel/seccomp")),
        ("LSM", sys.join("kernel/security/lsm")),
        ("hugepages", proc.join("sys/vm/nr_hugepages")),
        ("zswap", sys.join("kernel/debug/zswap")),
    ];
    if json {
        let items: Vec<String> = checks
            .iter()
            .map(|(name, path)| {
                format!(
                    "{{\"feature\":\"{}\",\"supported\":{}}}",
                    json_esc(name),
                    probe(path)
                )
            })
            .collect();
        println!("{{\"features\":[{}]}}", items.join(","));
    } else {
        for (name, path) in &checks {
            println!("{} {}", if probe(path) { "yes" } else { "no " }, name);
        }
    }
    Ok(())
}

// ============================ commands ============================

fn cmd_info(json: bool) -> Result<(), String> {
    let proc = proc_root();
    let version = read_trim(&proc.join("version"))?;
    let info = parse_proc_version(&version);
    let release = fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| info.release.clone());
    let machine = fs::read_to_string("/proc/sys/kernel/ostype")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());
    let cmdline = read_trim(&proc.join("cmdline"))
        .map(|c| c.replace('\0', " "))
        .unwrap_or_default();
    if json {
        println!(
            "{{\"release\":\"{}\",\"version\":\"{}\",\"ostype\":\"{}\",\"cmdline\":\"{}\"}}",
            json_esc(&release),
            json_esc(&info.version),
            json_esc(&machine),
            json_esc(&cmdline)
        );
    } else {
        println!("release:  {release}");
        println!("version:  {}", info.version);
        println!("ostype:   {machine}");
        if !cmdline.is_empty() {
            println!("cmdline:  {cmdline}");
        }
    }
    Ok(())
}

fn cmd_cmdline(json: bool) -> Result<(), String> {
    let raw = read_trim(&proc_root().join("cmdline"))?.replace('\0', " ");
    if json {
        println!("{{\"cmdline\":\"{}\"}}", json_esc(&raw));
    } else {
        println!("{raw}");
    }
    Ok(())
}

fn cmd_modules(json: bool) -> Result<(), String> {
    let text = read_trim(&proc_root().join("modules"))?;
    let mods = parse_modules(&text);
    if json {
        let items: Vec<String> = mods
            .iter()
            .map(|m| {
                format!(
                    "{{\"name\":\"{}\",\"size\":{},\"refcount\":{},\"state\":\"{}\"}}",
                    json_esc(&m.name),
                    m.size,
                    m.refcount,
                    json_esc(&m.state)
                )
            })
            .collect();
        println!(
            "{{\"count\":{},\"modules\":[{}]}}",
            mods.len(),
            items.join(",")
        );
        return Ok(());
    }
    if mods.is_empty() {
        println!("no modules loaded");
        return Ok(());
    }
    println!("{:<28} {:>10} {:>4}  DEPS/STATE", "NAME", "SIZE", "REF");
    for m in &mods {
        println!(
            "{:<28} {:>10} {:>4}  {} {}",
            m.name, m.size, m.refcount, m.deps, m.state
        );
    }
    Ok(())
}

fn cmd_params(filter: Option<&str>) -> Result<(), String> {
    let dir = proc_root().join("sys/kernel");
    let mut entries = Vec::new();
    list_sysctl(&dir, "kernel", &mut entries);
    entries.sort();
    let mut n = 0;
    for (name, path) in &entries {
        if let Some(f) = filter {
            if !name.contains(f) {
                continue;
            }
        }
        if let Ok(val) = read_trim(path) {
            println!("{name} = {val}");
            n += 1;
        }
    }
    if n == 0 {
        println!(
            "no parameters{}",
            filter
                .map(|f| format!(" matching '{f}'"))
                .unwrap_or_default()
        );
    }
    Ok(())
}

fn cmd_sysctl(name: &str) -> Result<(), String> {
    // name like "hostname" or "random/uuid" relative to /proc/sys/kernel.
    let rel = name.trim_start_matches('/');
    if rel.contains("..") {
        return Err("invalid sysctl name".into());
    }
    let path = proc_root().join("sys/kernel").join(rel);
    let val = read_trim(&path)?;
    println!("{val}");
    Ok(())
}

// ============================ main ============================

fn run_with(args: &[String]) -> Result<(), String> {
    let json = args.iter().any(|a| a == "--json");
    let pos: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--json")
        .collect();
    match pos.first().copied() {
        Some("info") => cmd_info(json),
        Some("cmdline") => cmd_cmdline(json),
        Some("modules") => cmd_modules(json),
        Some("params") => cmd_params(pos.get(1).copied()),
        Some("sysctl") => {
            let name = pos.get(1).ok_or("sysctl requires a parameter name")?;
            cmd_sysctl(name)
        }
        Some("features") => cmd_features(json),
        Some("--help") | Some("-h") | Some("help") => {
            println!("{USAGE}");
            Ok(())
        }
        Some("--version") | Some("-V") => {
            println!("sigmaos-kernel 0.2.0");
            Ok(())
        }
        Some(other) => Err(format!("unknown command '{other}'\n\n{USAGE}")),
        None => {
            println!("{USAGE}");
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run_with(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(io::stderr(), "sigmaos-kernel: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_proc_version_extracts_release() {
        let t = "Linux version 6.8.0-45-generic (buildd@lcy02-amd64-101) (gcc (Ubuntu 13.2.0-6ubuntu2~24.04) 13.2.0, GNU ld (GNU Binutils for Ubuntu) 2.42) #45-Ubuntu SMP PREEMPT_DYNAMIC Fri Aug 30 12:00:00 UTC 2024";
        let i = parse_proc_version(t);
        assert_eq!(i.release, "6.8.0-45-generic");
        assert!(i.version.contains("Linux version 6.8.0-45-generic"));
    }

    #[test]
    fn parse_modules_extracts_fields() {
        let t = "snd_hda_intel 45056 2 - Live 0xffffffffc0000000\nsnd 118784 3 snd_hda_intel, Live 0xffffffffc0000000\n";
        let m = parse_modules(t);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].name, "snd_hda_intel");
        assert_eq!(m[0].size, 45056);
        assert_eq!(m[0].state, "Live");
        assert_eq!(m[1].deps, "snd_hda_intel,");
    }

    #[test]
    fn parse_modules_skips_bad_lines() {
        assert!(parse_modules("garbage\n").is_empty());
        assert!(parse_modules("").is_empty());
    }

    #[test]
    fn sysctl_rejects_traversal() {
        assert!(cmd_sysctl("../version").is_err());
        assert!(cmd_sysctl("../../etc/passwd").is_err());
    }

    #[test]
    fn proc_root_env_override() {
        std::env::set_var("SIGMAOS_PROC_ROOT", "/tmp/fakeproc");
        assert_eq!(proc_root(), PathBuf::from("/tmp/fakeproc"));
        std::env::remove_var("SIGMAOS_PROC_ROOT");
    }

    #[test]
    fn features_runs_without_panic() {
        assert!(cmd_features(false).is_ok());
        assert!(cmd_features(true).is_ok());
    }

    #[test]
    fn usage_lists_commands() {
        for c in ["info", "cmdline", "modules", "params", "sysctl", "features"] {
            assert!(USAGE.contains(c), "missing {c}");
        }
    }
}
