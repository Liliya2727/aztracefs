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
//! Smallest useful program: print every `binder_transaction` that is a
//! one-way code-8 call, using a kernel-side filter.
//!
//! Usage (root): `cargo run --example basic`

use aztracefs::{parse_line, Instance};

fn main() -> aztracefs::Result<()> {
    let inst = Instance::create("aztracefsBasic")?;
    let ev = inst.event("binder/binder_transaction")?;
    ev.require_fields(&["code", "flags"])?;
    // Strict filter first, plain one if this kernel rejects `&`.
    ev.set_filter_any(&["code == 8 && (flags & 1)", "code == 8"])?;
    let mut pipe = inst.open_pipe()?; // open before enabling
    ev.enable()?;

    let mut lines = Vec::new();
    // Stop after ~5 seconds so the example cleans up after itself.
    for _ in 0..25 {
        pipe.read_lines(200, &mut lines)?;
        for l in lines.drain(..) {
            if let Some(t) = parse_line(&l) {
                println!(
                    "{:>14} ns  {}-{}  to={:?} code={:?}",
                    t.ts_ns,
                    t.comm,
                    t.tid,
                    t.num("dest_proc").or_else(|| t.num("to_proc")),
                    t.num("code")
                );
            }
        }
    }
    Ok(())
}
