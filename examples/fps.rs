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
//! Standalone TraceFS fps probe. Prints fps to the terminal once per second.
//!
//! Usage (root): `cargo run --example fps -- [package]`
//! Without a package, the focused app is read from `dumpsys window`.

use std::collections::HashMap;
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use aztracefs::{parse_line, Instance};

const INSTANCE: &str = "azenithTracefsProbe";
const EVENT: &str = "binder/binder_transaction";
/// Per-frame SurfaceComposer transaction code (BLAST pipelines).
const FRAME_CODE: u64 = 8;
const MIN_GAP_NS: u64 = 1_000_000;
const RESCAN: Duration = Duration::from_secs(2);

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

/// avg/min/max/p95/p99 in ms plus jank (frames slower than 1.5x the average).
fn frametime(v: &mut [u64]) -> String {
    if v.is_empty() {
        return "frametime n/a".into();
    }
    v.sort_unstable();
    let avg = v.iter().sum::<u64>() as f64 / v.len() as f64;
    let pct = |p: f64| v[(((v.len() - 1) as f64) * p).round() as usize] as f64 / 1000.0;
    let jank = v.iter().filter(|&&x| x as f64 > avg * 1.5).count();
    format!(
        "frametime avg={:.2}ms min={:.2} max={:.2} p95={:.2} p99={:.2} jank={jank}/{}",
        avg / 1000.0,
        v[0] as f64 / 1000.0,
        v[v.len() - 1] as f64 / 1000.0,
        pct(0.95),
        pct(0.99),
        v.len()
    )
}

fn run() -> Result<(), String> {
    let pkg = match std::env::args().nth(1) {
        Some(p) => p,
        None => focused_package().ok_or("no package given and focused app not found")?,
    };
    let sf = surfaceflinger_pid().ok_or("surfaceflinger not found")?;
    println!("package={pkg} surfaceflinger_pid={sf}");

    let inst = Instance::create(INSTANCE).map_err(|e| e.to_string())?;
    let ev = inst.event(EVENT).map_err(|e| e.to_string())?;
    ev.require_fields(&["code", "flags"])
        .map_err(|e| e.to_string())?;
    ev.disable().map_err(|e| e.to_string())?;
    let _ = inst.set_buffer_kb(64);
    inst.clear();

    // In-kernel filter: one-way code-8 transactions addressed to SurfaceFlinger.
    let strict = format!("to_proc == {sf} && code == {FRAME_CODE} && (flags & 1)");
    let loose = format!("to_proc == {sf} && code == {FRAME_CODE}");
    let which = ev
        .set_filter_any(&[&strict, &loose])
        .map_err(|e| e.to_string())?;
    println!("filter={}", if which == 0 { "strict" } else { "loose" });
    let mut pipe = inst.open_pipe().map_err(|e| e.to_string())?;
    ev.enable().map_err(|e| e.to_string())?;

    // SAFETY: handler only stores to an atomic.
    unsafe {
        libc::signal(libc::SIGINT, on_signal as *const () as usize);
        libc::signal(libc::SIGTERM, on_signal as *const () as usize);
    }

    let mut pids = package_pids(&pkg);
    let mut tids = tid_map(&pids);
    println!("target pids={pids:?}  (Ctrl+C to stop)");

    let mut lines = Vec::new();
    let mut last_ns: HashMap<i32, u64> = HashMap::new();
    let mut counts: HashMap<i32, u32> = HashMap::new();
    let mut ivals: HashMap<i32, Vec<u64>> = HashMap::new();
    let (mut window, mut rescan) = (Instant::now(), Instant::now());

    while !STOP.load(Ordering::Acquire) {
        pipe.read_lines(200, &mut lines)
            .map_err(|e| e.to_string())?;
        for line in lines.drain(..) {
            let Some(t) = parse_line(&line) else { continue };
            if t.event != "binder_transaction" || t.num("code") != Some(FRAME_CODE) {
                continue;
            }
            if t.num("flags").unwrap_or(0) & 1 == 0 {
                continue;
            }
            let Some(tgid) = tgid_of(&mut tids, t.tid) else {
                continue;
            };
            if !pids.contains(&tgid) {
                continue;
            }
            let prev = last_ns.get(&tgid).copied();
            if prev.is_some_and(|p| t.ts_ns.saturating_sub(p) < MIN_GAP_NS) {
                continue;
            }
            // Frametime = gap between two consecutive frames of this process.
            if let Some(p) = prev.filter(|&p| t.ts_ns > p) {
                ivals.entry(tgid).or_default().push((t.ts_ns - p) / 1_000);
            }
            last_ns.insert(tgid, t.ts_ns);
            *counts.entry(tgid).or_insert(0) += 1;
        }

        if rescan.elapsed() >= RESCAN {
            rescan = Instant::now();
            pids = package_pids(&pkg);
            tids = tid_map(&pids);
        }

        let el = window.elapsed();
        if el >= Duration::from_secs(1) {
            match counts
                .iter()
                .max_by_key(|(_, c)| **c)
                .map(|(p, c)| (*p, *c))
            {
                Some((pid, c)) => {
                    let fps = (c as f32 / el.as_secs_f32()).round() as i64;
                    let ft = ivals.get_mut(&pid).map(|v| frametime(v));
                    println!(
                        "fps={fps} pid={pid} {}",
                        ft.unwrap_or_else(|| "frametime n/a".into())
                    );
                }
                None => println!("fps=0 (no frames)"),
            }
            counts.clear();
            ivals.clear();
            window = Instant::now();
        }
    }
    println!("stopped, tracefs instance removed");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
