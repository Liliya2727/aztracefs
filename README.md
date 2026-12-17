# aztracefs

Small, `libc`-only tracefs helper for Android/Linux. It wraps the boring parts of
reading kernel tracepoints from userspace: a private tracefs instance, one event
with an in-kernel filter, a non-blocking `trace_pipe` reader and a tolerant line
parser. Needs root.

License: GPL-3.0-only.

## How tracefs works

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

## Example: events

```rust
use aztracefs::{parse_line, Instance};

fn main() -> aztracefs::Result<()> {
    let inst = Instance::create("demo")?;
    let ev = inst.event("binder/binder_transaction")?;
    ev.require_fields(&["code", "flags"])?;
    // try the strict filter first, fall back if the parser rejects `&`
    ev.set_filter_any(&["code == 8 && (flags & 1)", "code == 8"])?;
    let mut pipe = inst.open_pipe()?; // open before enabling
    ev.enable()?;

    let mut lines = Vec::new();
    loop {
        pipe.read_lines(200, &mut lines)?;
        for l in lines.drain(..) {
            if let Some(t) = parse_line(&l) {
                println!("{} tid={} code={:?}", t.ts_ns, t.tid, t.num("code"));
            }
        }
    }
}
```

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

Sample output (illustrative, not a captured run):

```
package=com.example.game surfaceflinger_pid=555
filter=strict
target pids=[8123, 8190]  (Ctrl+C to stop)
fps=60 pid=8123 frametime avg=16.67ms min=15.92 max=17.81 p95=17.20 p99=17.64 jank=0/60
fps=60 pid=8123 frametime avg=16.66ms min=15.88 max=17.95 p95=17.22 p99=17.71 jank=0/60
fps=57 pid=8123 frametime avg=17.54ms min=16.01 max=33.40 p95=17.40 p99=33.10 jank=2/57
stopped, tracefs instance removed
```

## Limits

- Needs root and a kernel with tracefs instances.
- The binder tracepoint field names depend on the kernel; check with
  `Event::require_fields` or `Event::format`.
- Unit tests (`cargo test`) cover the parser only. Instance, filter and pipe were
  checked on a rooted Android device (filter accepted, lines parsed, instance removed
  on exit); other kernels are untested.
