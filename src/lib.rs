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
//! Minimal tracefs access for Android/Linux, built on `libc` only.
//!
//! ```no_run
//! use aztracefs::{parse_line, Instance};
//!
//! # fn main() -> aztracefs::Result<()> {
//! let inst = Instance::create("demo")?;
//! let ev = inst.event("binder/binder_transaction")?;
//! ev.require_fields(&["code", "flags"])?;
//! ev.set_filter("code == 8")?;
//! let mut pipe = inst.open_pipe()?;
//! ev.enable()?;
//! let mut lines = Vec::new();
//! pipe.read_lines(200, &mut lines)?;
//! for l in &lines {
//!     if let Some(t) = parse_line(l) {
//!         println!("{} {:?}", t.ts_ns, t.num("code"));
//!     }
//! }
//! # Ok(()) }
//! ```
//!
//! Everything lives in a private tracefs instance, so filters and the pipe
//! never interfere with atrace/perfetto. Dropping [`Instance`] disables its
//! events and removes the directory.

#![warn(missing_docs)]

mod error;
mod event;
mod instance;
mod logging;
mod parse;
mod pipe;
mod root;
mod support;

pub use error::{Error, Result};
pub use event::Event;
pub use instance::Instance;
pub use parse::{parse_line, parse_num, parse_ts_ns, TraceLine};
pub use pipe::PipeReader;
pub use root::find_root;
pub use support::{check_support, check_support_for, SupportReport};
