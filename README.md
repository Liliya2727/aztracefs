# aztracefs

[![Crates.io](https://img.shields.io/crates/v/aztracefs?style=flat-square&logo=rust)](https://crates.io/crates/aztracefs)
[![docs.rs](https://img.shields.io/docsrs/aztracefs?style=flat-square&logo=docsdotrs)](https://docs.rs/aztracefs)
[![CI](https://img.shields.io/github/actions/workflow/status/Liliya2727/aztracefs/ci.yml?style=flat-square&label=CI)](https://github.com/Liliya2727/aztracefs/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-GPL--3.0-blue?style=flat-square)](LICENSE)

Read kernel tracepoints from userspace on Android/Linux without BPF. aztracefs
creates a private tracefs instance, sets an in-kernel filter on one event, reads
`trace_pipe` without blocking and parses each record. It depends on `libc` only,
so it builds for 32-bit and 64-bit Android.

```rust
use aztracefs::{check_support_for, parse_line, Instance};

let report = check_support_for(&["binder/binder_transaction"]);
if !report.is_supported() {
    eprintln!("tracefs unavailable: {:?}", report.error);
    return Ok(());
}

let inst = Instance::create("demo")?;
let ev = inst.event("binder/binder_transaction")?;
ev.set_filter("code == 8")?;
let mut pipe = inst.open_pipe()?;
ev.enable()?;

let mut lines = Vec::new();
pipe.read_lines(200, &mut lines)?;
for l in lines.drain(..) {
    if let Some(t) = parse_line(&l) {
        println!("{} ns tid={} code={:?}", t.ts_ns, t.tid, t.num("code"));
    }
}
```

## Features

* `Instance` owns `instances/<name>`: it removes a leftover from a crashed run
  on create and disables events and removes the directory on drop.
* `Event` checks required fields against `format`, sets filters (disabling the
  event first, as the kernel requires) and has `set_filter_any` for filters that
  some kernels reject.
* `PipeReader` polls `trace_pipe` with a timeout and returns whole lines.
* `parse_line` reads `key=value` pairs, so no struct offsets are hardcoded.
* `check_support()` and `check_support_for(events)` report whether instances can
  be created and which events are missing, without erroring out.
* Typed `Error` (`NotMounted`, `NoInstances`, `EventMissing`, `FieldMissing`,
  `Io`) so callers can choose a fallback.

## Cargo features

| Feature | Effect |
|---|---|
| *(default)* | none: no logging, `libc` is the only dependency |
| `log` | diagnostics through the `log` facade, target `aztracefs` |
| `serde` | `Serialize` for `TraceLine` and `SupportReport` |

```toml
aztracefs = { version = "0.1", features = ["log"] }
```

## Requirements

* Root, and a kernel with tracefs instances (`/sys/kernel/tracing/instances`).
* The event you use must exist in the kernel. Field names vary by version
  (for example `to_proc` vs `dest_proc`), so check with `Event::require_fields`.

## How it works

tracefs (`/sys/kernel/tracing`, or `/sys/kernel/debug/tracing` on older kernels)
exposes the kernel tracepoints as plain files:

| File | Purpose |
|---|---|
| `instances/<name>/` | A private trace buffer. `mkdir` creates it, `rmdir` removes it. Filters and the pipe do not interfere with atrace/perfetto. |
| `events/<group>/<event>/format` | Field list of the tracepoint. |
| `events/<group>/<event>/filter` | In-kernel filter, e.g. `to_proc == 555 && code == 8`. Only matching records reach the pipe. |
| `events/<group>/<event>/enable` | `1` / `0`. |
| `trace_pipe` | Blocking stream of records, consumed as they are read. |

A record looks like this (the `binder_transaction` tracepoint):

```
surfaceflinger-1234  [003] d..1. 12345.678901: binder_transaction: transaction=1 dest_node=2 dest_proc=555 dest_thread=0 reply=0 flags=0x11 code=0x8
```

## What the crate does

```
Instance::create(name)      mkdir instances/<name> (cleans a leftover from a crash)
  |- set_buffer_kb / clear
  |- event("group/name")    -> Event
  |     |- require_fields   check `format` has the fields you need
  |     |- set_filter / set_filter_any   (disables the event first, as the kernel requires)
  |     `- enable / disable
  `- open_pipe()            -> PipeReader::read_lines(timeout_ms, &mut Vec<String>)
drop(Instance)              events/enable = 0, rmdir
parse_line(&str)            -> TraceLine { comm, tid, cpu, ts_ns, event, body }
                               .field("k") / .num("k")  (decimal or 0x hex)
```

Design notes:

- Only `libc` is used, so it builds for 32-bit and 64-bit Android (no BPF).
- The parser reads `key=value` pairs, so no struct offsets are hardcoded. Newer
  kernels print `dest_proc`, older ones `to_proc`; just ask for the key you want.
- Cleanup is RAII: dropping the `Instance` always disables the events and removes
  the directory.
- Errors are typed (`NotMounted`, `NoInstances`, `EventMissing`, `FieldMissing`,
  `Io`) so callers can choose a fallback.
- The crate does not spawn threads or log. `read_lines` blocks for at most the
  timeout you pass.

## Example: FPS and frametime from the binder tracepoint

[`examples/fps.rs`](examples/fps.rs) is a full FPS meter. Every frame a game hands
to SurfaceFlinger is a one-way binder transaction with code 8, so the kernel
filter `to_proc == <surfaceflinger pid> && code == 8 && (flags & 1)` leaves one
record per frame. Userspace then:

1. maps the sender tid to its tgid via `/proc/<pid>/task` and keeps the target package,
2. drops records closer than 1 ms to the previous one (same frame, double dispatch),
3. counts frames per second (FPS) from the busiest process,
4. uses the gap between consecutive frames as the frametime and reports
   avg / min / max / p95 / p99 plus jank (frames slower than 1.5x the average).

Frametime here is the gap between frames handed to SurfaceFlinger, not GPU render time.

```
cargo build --release --example fps --target aarch64-linux-android
su -c "./fps <package>"      # no package: uses the focused app from dumpsys
```

Captured output (rooted Android device, target `com.termux` redrawing a ticking
terminal, so the numbers are bursty; a game at a steady 60 Hz gives a flat
frametime):

```
package=com.termux surfaceflinger_pid=1658
filter=strict
target pids=[19065]  (Ctrl+C to stop)
fps=50 pid=19065 frametime avg=23.98ms min=1.35 max=420.77 p95=104.83 p99=420.77 jank=4/51
fps=51 pid=19065 frametime avg=20.24ms min=5.44 max=116.45 p95=84.34 p99=116.45 jank=9/51
fps=58 pid=19065 frametime avg=17.63ms min=5.95 max=115.82 p95=66.69 p99=83.36 jank=8/58
fps=64 pid=19065 frametime avg=15.88ms min=5.81 max=100.08 p95=83.22 p99=92.66 jank=8/68
stopped, tracefs instance removed
```

## Measurement scope

Frametime in the FPS example is the gap between frames handed to SurfaceFlinger
(one-way binder code 8). It is not GPU render time, and it does not say when a
frame appeared on screen. Use Perfetto FrameTimeline for presentation and missed
deadlines.

## Examples

| Example | What it does |
|---|---|
| `basic` | prints filtered `binder_transaction` records for 5 seconds |
| `fps` | FPS plus frametime (avg, min, max, p95, p99, jank) per second |
| `jank` | prints each frame slower than a threshold |
| `check_support` | prints the `SupportReport` for this device |

```
cargo build --release --examples --target aarch64-linux-android
su -c "./fps <package>"
```

## Limits

* Needs root.
* Unit and API tests (`cargo test`) cover the parser and the pure API. Instance,
  filter and pipe were checked on a rooted Android device (filter accepted, lines
  parsed, instance removed on exit); other kernels are untested.
* CI type-checks `aarch64-linux-android` and `armv7-linux-androideabi`; it does
  not run on a device.

## License

GPL-3.0-only. See [LICENSE](LICENSE).
