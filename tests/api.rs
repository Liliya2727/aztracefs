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
//! Public-API tests that need neither root nor a device.

use aztracefs::{check_support, parse_line, parse_num, parse_ts_ns, Error};

const LINE: &str = "  surfaceflinger-1234  [003] d..1. 12345.678901: binder_transaction: transaction=1 dest_node=2 dest_proc=555 dest_thread=0 reply=0 flags=0x11 code=0x8";

#[test]
fn parses_a_binder_line() {
    let t = parse_line(LINE).expect("line parses");
    assert_eq!((t.comm, t.tid, t.cpu), ("surfaceflinger", 1234, 3));
    assert_eq!(t.ts_ns, 12_345_678_901_000);
    assert_eq!(t.event, "binder_transaction");
    assert_eq!(t.num("dest_proc"), Some(555));
    assert_eq!(t.num("flags"), Some(0x11));
    assert_eq!(t.num("code"), Some(8));
}

#[test]
fn fields_iterate_in_order() {
    let t = parse_line(LINE).unwrap();
    let keys: Vec<_> = t.fields().map(|(k, _)| k).collect();
    assert_eq!(keys.first(), Some(&"transaction"));
    assert_eq!(keys.last(), Some(&"code"));
}

#[test]
fn rejects_non_trace_lines() {
    for l in [
        "",
        "# tracer: nop",
        "# entries-in-buffer/entries-written: 0/0   #P:8",
        "no brackets here",
    ] {
        assert!(parse_line(l).is_none(), "{l:?}");
    }
}

#[test]
fn number_helpers() {
    assert_eq!(parse_num("0x10"), Some(16));
    assert_eq!(parse_num(" 42 "), Some(42));
    assert_eq!(parse_num("zz"), None);
    assert_eq!(parse_ts_ns("0.000000001"), Some(1));
    assert_eq!(parse_ts_ns("1.5"), Some(1_500_000_000));
}

#[test]
fn error_messages_are_readable() {
    assert_eq!(Error::NotMounted.to_string(), "tracefs is not mounted");
    assert!(Error::FieldMissing("code".into())
        .to_string()
        .contains("code"));
}

#[test]
fn check_support_never_panics() {
    // Without root this reports a reason instead of failing.
    let r = check_support();
    if !r.is_supported() {
        assert!(r.error.is_some() || !r.can_create_instance);
    }
}
