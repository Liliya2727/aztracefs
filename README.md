# aztracefs

Small, `libc`-only tracefs helper for Android/Linux.

- `Instance`: private `instances/<name>`, cleaned up on drop
- `Event`: enable/disable, in-kernel filter, format field checks
- `PipeReader`: non-blocking `trace_pipe` line reader
- `parse_line`: tolerant `key=value` parser (no hardcoded struct offsets)

Needs root. See the crate docs in `src/lib.rs` for an example.

License: GPL-3.0-only.
