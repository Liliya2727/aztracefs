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
/// One parsed `trace_pipe` line, borrowing from the input.
///
/// Layout: `<comm>-<tid> [<cpu>] <flags> <sec.frac>: <event>: <key=value ...>`
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TraceLine<'a> {
    /// Task name that emitted the event.
    pub comm: &'a str,
    /// Thread id of the emitting task (`common_pid`).
    pub tid: u32,
    /// CPU the event was recorded on.
    pub cpu: u32,
    /// Timestamp in nanoseconds.
    pub ts_ns: u64,
    /// Event name, e.g. `binder_transaction`.
    pub event: &'a str,
    /// Everything after the event name, usually `key=value` pairs.
    pub body: &'a str,
}

impl<'a> TraceLine<'a> {
    /// `key=value` tokens of the body.
    pub fn fields(&self) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.body
            .split_whitespace()
            .filter_map(|t| t.split_once('='))
    }

    /// Raw value of a `key=value` field.
    pub fn field(&self, key: &str) -> Option<&'a str> {
        self.fields().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    /// Numeric field, decimal or `0x` hex.
    pub fn num(&self, key: &str) -> Option<u64> {
        self.field(key).and_then(parse_num)
    }
}

/// Decimal or `0x` hex.
pub fn parse_num(tok: &str) -> Option<u64> {
    let tok = tok.trim();
    match tok.strip_prefix("0x").or_else(|| tok.strip_prefix("0X")) {
        Some(h) => u64::from_str_radix(h, 16).ok(),
        None => tok.parse().ok(),
    }
}

/// `12345.678890` (seconds.fraction) to nanoseconds.
pub fn parse_ts_ns(tok: &str) -> Option<u64> {
    let (sec, frac) = tok.split_once('.').unwrap_or((tok, ""));
    let sec: u64 = sec.parse().ok()?;
    let mut ns = 0u64;
    let mut digits = 0u32;
    for b in frac.bytes().take(9) {
        if !b.is_ascii_digit() {
            return None;
        }
        ns = ns * 10 + u64::from(b - b'0');
        digits += 1;
    }
    while digits < 9 {
        ns *= 10;
        digits += 1;
    }
    sec.checked_mul(1_000_000_000)?.checked_add(ns)
}

/// Parse a line in the default trace output format.
pub fn parse_line(line: &str) -> Option<TraceLine<'_>> {
    let open = line.find(" [")?;
    let (comm, tid) = line[..open].trim().rsplit_once('-')?;
    let tid: u32 = tid.trim().parse().ok()?;
    let (cpu, rest) = line[open + 2..].split_once(']')?;
    let cpu: u32 = cpu.trim().parse().ok()?;
    let (pre, after) = rest.split_once(": ")?;
    let ts_ns = parse_ts_ns(pre.split_whitespace().last()?)?;
    let (event, body) = after.split_once(':').unwrap_or((after, ""));
    Some(TraceLine {
        comm,
        tid,
        cpu,
        ts_ns,
        event: event.trim(),
        body: body.trim(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "  surfaceflinger-1234  [003] d..1. 12345.678901: binder_transaction: transaction=1 dest_node=2 dest_proc=555 dest_thread=0 reply=0 flags=0x11 code=0x8";

    #[test]
    fn parses_binder_line() {
        let t = parse_line(LINE).unwrap();
        assert_eq!(t.comm, "surfaceflinger");
        assert_eq!(t.tid, 1234);
        assert_eq!(t.cpu, 3);
        assert_eq!(t.ts_ns, 12_345_678_901_000);
        assert_eq!(t.event, "binder_transaction");
        assert_eq!(t.num("dest_proc"), Some(555));
        assert_eq!(t.num("flags"), Some(0x11));
        assert_eq!(t.num("code"), Some(8));
        assert_eq!(t.field("nope"), None);
    }

    #[test]
    fn comm_with_dash() {
        let t = parse_line("RenderThread-x-77 [000] .... 1.5: foo: a=1").unwrap();
        assert_eq!(t.comm, "RenderThread-x");
        assert_eq!(t.tid, 77);
        assert_eq!(t.ts_ns, 1_500_000_000);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_line("# tracer: nop").is_none());
        assert!(parse_line("").is_none());
    }

    #[test]
    fn timestamps() {
        assert_eq!(parse_ts_ns("1.000000001"), Some(1_000_000_001));
        assert_eq!(parse_ts_ns("2"), Some(2_000_000_000));
        assert_eq!(parse_ts_ns("1.x"), None);
    }
}
