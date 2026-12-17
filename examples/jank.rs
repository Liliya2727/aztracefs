// Copyright (C) 2026 Zexshia
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.
//
//! Print every janky frame of an app as it happens.
//!
//! A frame is janky when the gap since the previous frame exceeds the
//! threshold (default 1.5x the 60 Hz period = 25 ms).
//!
//! Usage (root): `cargo run --example jank -- [package] [threshold_ms]`

use std::collections::HashMap;
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use aztracefs::{parse_line, Instance};

const FRAME_CODE: u64 = 8;
const MIN_GAP_NS: u64 = 1_000_000;

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, Ordering::Release);
}

fn comm_pids(matches: impl Fn(&str, &str) -> bool) -> Vec<i32> {
    let mut out = Vec::new();
    let Ok(dir) = fs::read_dir("/proc") else {
        return out;
    };
    for e in dir.flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() else {
            continue;
        };
        let comm = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        let cmd = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        let cmd = String::from_utf8_lossy(&cmd);
        let cmd = cmd.split('\0').next().unwrap_or("");
        if matches(comm.trim(), cmd) {
            out.push(pid);
        }
    }
    out
}

fn surfaceflinger_pid() -> Option<i32> {
    comm_pids(|comm, _| comm == "surfaceflinger")
        .first()
        .copied()
}

/// Every process of the package, including `package:suffix` ones.
fn package_pids(pkg: &str) -> Vec<i32> {
    let prefix = format!("{pkg}:");
    comm_pids(|_, cmd| cmd == pkg || cmd.starts_with(&prefix))
}

fn focused_package() -> Option<String> {
    let out = Command::new("dumpsys")
        .args(["window", "displays"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text
        .lines()
        .find(|l| l.contains("mCurrentFocus=") && l.contains('/'))?;
    let before = line.split('/').next()?;
    Some(before.rsplit([' ', '{']).next()?.to_string())
}

/// tid -> tgid for all threads of the target processes.
fn tid_map(pids: &[i32]) -> HashMap<u32, i32> {
    let mut map = HashMap::new();
    for &tgid in pids {
        if let Ok(dir) = fs::read_dir(format!("/proc/{tgid}/task")) {
            for e in dir.flatten() {
                if let Ok(tid) = e.file_name().to_string_lossy().parse::<u32>() {
                    map.insert(tid, tgid);
                }
            }
        }
    }
    map
}

fn tgid_of(map: &mut HashMap<u32, i32>, tid: u32) -> Option<i32> {
    if let Some(&t) = map.get(&tid) {
        return Some(t);
    }
    let status = fs::read_to_string(format!("/proc/{tid}/status")).ok()?;
    let tgid = status
        .lines()
        .find_map(|l| l.strip_prefix("Tgid:"))?
        .trim()
        .parse()
        .ok()?;
    map.insert(tid, tgid);
    Some(tgid)
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let pkg = match args.next() {
        Some(p) => p,
        None => focused_package().ok_or("no package given and focused app not found")?,
    };
    let threshold_us = args
        .next()
        .and_then(|a| a.parse::<f64>().ok())
        .unwrap_or(25.0)
        * 1000.0;
    let sf = surfaceflinger_pid().ok_or("surfaceflinger not found")?;

    let inst = Instance::create("aztracefsJank").map_err(|e| e.to_string())?;
    let ev = inst
        .event("binder/binder_transaction")
        .map_err(|e| e.to_string())?;
    let strict = format!("to_proc == {sf} && code == {FRAME_CODE} && (flags & 1)");
    let loose = format!("to_proc == {sf} && code == {FRAME_CODE}");
    ev.set_filter_any(&[&strict, &loose])
        .map_err(|e| e.to_string())?;
    let mut pipe = inst.open_pipe().map_err(|e| e.to_string())?;
    ev.enable().map_err(|e| e.to_string())?;

    // SAFETY: handler only stores to an atomic.
    unsafe {
        libc::signal(libc::SIGINT, on_signal as *const () as usize);
        libc::signal(libc::SIGTERM, on_signal as *const () as usize);
    }
    println!(
        "watching {pkg}, jank > {:.1} ms (Ctrl+C to stop)",
        threshold_us / 1000.0
    );

    let mut pids = package_pids(&pkg);
    let mut tids = tid_map(&pids);
    let mut last_ns: HashMap<i32, u64> = HashMap::new();
    let (mut rescan, mut total, mut janky) = (Instant::now(), 0u64, 0u64);
    let mut lines = Vec::new();

    while !STOP.load(Ordering::Acquire) {
        pipe.read_lines(200, &mut lines)
            .map_err(|e| e.to_string())?;
        for line in lines.drain(..) {
            let Some(t) = parse_line(&line) else { continue };
            if t.num("code") != Some(FRAME_CODE) || t.num("flags").unwrap_or(0) & 1 == 0 {
                continue;
            }
            let Some(tgid) = tgid_of(&mut tids, t.tid) else {
                continue;
            };
            if !pids.contains(&tgid) {
                continue;
            }
            let prev = last_ns.insert(tgid, t.ts_ns);
            let Some(prev) = prev.filter(|&p| t.ts_ns > p + MIN_GAP_NS) else {
                continue;
            };
            let gap_us = (t.ts_ns - prev) as f64 / 1000.0;
            total += 1;
            if gap_us > threshold_us {
                janky += 1;
                println!(
                    "jank pid={tgid} frametime={:.2}ms at {} ns",
                    gap_us / 1000.0,
                    t.ts_ns
                );
            }
        }
        if rescan.elapsed() >= Duration::from_secs(2) {
            rescan = Instant::now();
            pids = package_pids(&pkg);
            tids = tid_map(&pids);
        }
    }
    println!("done: {janky} janky of {total} frames");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
